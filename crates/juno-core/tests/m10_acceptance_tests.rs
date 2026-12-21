use juno_core::credentials::{InMemorySecretStore, SecretStore};
use juno_core::local_api::{
    LOCAL_API_TOKEN_SECRET_KEY, LocalApiConfig, ensure_local_api_token, start_local_api,
};
use juno_core::projects::CreateProjectInput;
use juno_core::{CoreConfig, JunoCore};
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn http_get(addr: SocketAddr, path: &str, token: Option<&str>) -> String {
    let mut stream = TcpStream::connect(addr).await.expect("connect local api");
    let auth_header = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{auth_header}\r\n");
    stream.write_all(req.as_bytes()).await.expect("write req");
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.expect("read resp");
    String::from_utf8_lossy(&buf).into_owned()
}

#[tokio::test]
async fn m10_local_api_enforces_loopback_and_bearer_auth() {
    let dir = TempDir::new().expect("tempdir");
    let secrets: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let core = Arc::new(JunoCore::boot(CoreConfig::new(dir.path()), secrets).expect("boot"));

    // 1. Refuse non-loopback bind (0.0.0.0)
    let non_loopback = start_local_api(
        core.clone(),
        LocalApiConfig {
            bind_addr: SocketAddr::from(([0, 0, 0, 0], 0)),
        },
    )
    .await;
    assert!(
        non_loopback.is_err(),
        "non-loopback bind must be strictly rejected"
    );

    // 2. Start strictly on 127.0.0.1:0
    let handle = start_local_api(core.clone(), LocalApiConfig::default())
        .await
        .expect("start local api");
    let token = ensure_local_api_token(&core).expect("token");

    // /health works without auth
    let health = http_get(handle.addr, "/health", None).await;
    assert!(health.starts_with("HTTP/1.1 200 OK"));
    assert!(health.contains("juno-local-api"));

    // /v1/overview rejects missing/wrong token
    let unauth = http_get(handle.addr, "/v1/overview", None).await;
    assert!(unauth.starts_with("HTTP/1.1 401 Unauthorized"));

    let wrong = http_get(handle.addr, "/v1/overview", Some("wrong_token")).await;
    assert!(wrong.starts_with("HTTP/1.1 401 Unauthorized"));

    // /v1/overview and /v1/audit/verify succeed with Keychain/SecretStore Bearer token
    let overview = http_get(handle.addr, "/v1/overview", Some(&token)).await;
    assert!(overview.starts_with("HTTP/1.1 200 OK"));
    assert!(overview.contains("\"schema_version\":11"));

    let audit = http_get(handle.addr, "/v1/audit/verify", Some(&token)).await;
    assert!(audit.starts_with("HTTP/1.1 200 OK"));
    assert!(audit.contains("\"valid\":true"));

    handle.shutdown().await;
}

#[test]
fn m10_export_omits_secrets_and_wipe_requires_exact_confirmation() {
    let dir = TempDir::new().expect("tempdir");
    let secrets: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let core = JunoCore::boot(CoreConfig::new(dir.path()), secrets.clone()).expect("boot");

    // Store a real secret in SecretStore — must never appear in user data export
    let secret_val = "sk-proj-SUPER_SECRET_NEVER_EXPORT_999999999";
    secrets
        .set(
            LOCAL_API_TOKEN_SECRET_KEY,
            &secrecy::SecretString::from(secret_val.to_owned()),
        )
        .expect("set secret");

    // Seed built-in agents + user data
    core.agents
        .seed_templates_if_empty()
        .expect("seed built-in agents");
    core.projects
        .create(CreateProjectInput {
            name: "Launch Project".to_owned(),
            description: Some("M10 test".to_owned()),
            color: Some("#22c55e".to_owned()),
            icon: None,
            workspace_path: None,
            custom_instructions: None,
            default_model_id: None,
            budget_limit_usd: None,
        })
        .expect("create project");
    core.productivity
        .create_task("Ship v0.1.0", "Final release", "high", None, None)
        .expect("create task");
    core.productivity
        .create_note(
            "Release Notes",
            "All 10 milestones verified.",
            vec!["release".to_owned()],
        )
        .expect("create note");

    // Export all user data
    let exported = core.export_all_user_data_json().expect("export");
    assert!(!exported.contains(secret_val));
    assert!(exported.contains("Launch Project"));
    assert!(exported.contains("Ship v0.1.0"));
    assert!(exported.contains("Release Notes"));
    assert!(exported.contains("\"contains_secrets\": false"));

    // Wipe rejects wrong confirmation phrase
    let bad = core.wipe_all_user_data("delete everything");
    assert!(bad.is_err());
    assert_eq!(core.projects.list(true).expect("projects").len(), 1);

    // Wipe succeeds with exact phrase and preserves built-in agent templates
    let deleted = core
        .wipe_all_user_data("WIPE JUNO DATA")
        .expect("wipe succeeds");
    assert!(deleted >= 3);
    assert!(core.projects.list(true).expect("projects").is_empty());
    assert!(core.productivity.list_tasks().expect("tasks").is_empty());
    assert!(core.productivity.list_notes().expect("notes").is_empty());
    assert!(
        core.agents.list(false).expect("agents").len() >= 7,
        "built-in templates must survive user data wipe"
    );

    // Audit chain remains valid after wipe
    let check = core.audit.verify_chain().expect("verify audit");
    assert!(check.valid);
}
