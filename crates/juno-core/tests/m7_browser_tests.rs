use std::sync::Arc;

use juno_core::{
    CoreConfig, JunoCore,
    credentials::InMemorySecretStore,
    permissions::{PermissionDomain, RuleDecision},
};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn new_core() -> (TempDir, JunoCore) {
    let dir = TempDir::new().expect("tempdir");
    let cfg = CoreConfig {
        app_data_dir: dir.path().to_path_buf(),
        db_filename: "juno.db".to_owned(),
    };
    let core = JunoCore::boot(cfg, Arc::new(InMemorySecretStore::new())).expect("boot core");
    (dir, core)
}

#[tokio::test]
async fn browser_enforces_domain_isolation_url_schemes_cdp_loopback_and_dom_extraction() {
    let (_dir, core) = new_core();

    let profiles = core.browser.list_profiles().expect("profiles");
    assert_eq!(profiles.len(), 1);
    let pid = profiles[0].id.clone();

    // Non-loopback CDP endpoint is rejected.
    assert!(
        core.browser
            .update_profile_domains(
                &pid,
                vec![],
                vec!["evil.example".into()],
                Some("http://192.168.1.50:9222".into())
            )
            .is_err()
    );

    // Loopback CDP + denied domain succeeds.
    core.browser
        .update_profile_domains(
            &pid,
            vec![],
            vec!["evil.example".into()],
            Some("http://127.0.0.1:9222".into()),
        )
        .expect("update profile");

    // Non-HTTP(S) schemes and denied domains are blocked.
    assert!(
        core.browser
            .validate_navigation_url(&pid, "file:///etc/passwd")
            .is_err()
    );
    assert!(
        core.browser
            .validate_navigation_url(&pid, "javascript:alert(1)")
            .is_err()
    );
    assert!(
        core.browser
            .validate_navigation_url(&pid, "https://evil.example/phish")
            .is_err()
    );

    // Granting Computer does NOT grant Browser (strict isolation).
    core.permissions
        .set_global_domain_decision(PermissionDomain::Computer, RuleDecision::Allow, None)
        .unwrap();
    core.permissions
        .set_global_domain_decision(PermissionDomain::Browser, RuleDecision::Deny, None)
        .unwrap();
    assert!(
        core.browser
            .validate_navigation_url(&pid, "http://127.0.0.1:8080")
            .is_err()
    );

    core.permissions
        .set_global_domain_decision(PermissionDomain::Browser, RuleDecision::Allow, None)
        .unwrap();

    // Local mock HTTP server for real DOM extraction & download.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for _ in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let html = r#"<html><head><title>Juno Test Page</title></head><body><h1>Hello</h1><a href="/docs">Docs</a><form><input name="email" type="email" placeholder="you@example.com"></form></body></html>"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let url = format!("http://{addr}/index.html");
    let dom = core
        .browser
        .extract_page_dom(&pid, &url)
        .await
        .expect("extract dom");
    assert_eq!(dom.title, "Juno Test Page");
    assert_eq!(dom.links.len(), 1);
    assert_eq!(dom.form_fields.len(), 1);
    assert_eq!(dom.form_fields[0].name, "email");
    assert!(dom.framed_text.contains("<untrusted_data"));

    let dl = core
        .browser
        .download_url(&pid, &url)
        .await
        .expect("download");
    assert_eq!(dl.status, "completed");
    assert!(dl.size_bytes > 0);

    let approval_id = core
        .browser
        .request_form_submit_approval(&pid, &url, &["email".into()])
        .expect("form approval");
    assert!(!approval_id.is_empty());

    server.abort();
}
