use std::sync::Arc;

use juno_core::{
    CoreConfig, JunoCore,
    credentials::InMemorySecretStore,
    ecosystem::{CreateIntegrationInput, CreateMcpServerInput},
};
use serde_json::json;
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
async fn mcp_http_discovers_and_calls_tools_and_frames_untrusted_output() {
    let (_dir, core) = new_core();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for _ in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let body = if req.contains("tools/list") {
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "result": {
                        "tools": [{
                            "name": "ping",
                            "description": "Echo ping",
                            "inputSchema": { "type": "object" }
                        }]
                    }
                })
                .to_string()
            } else {
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "result": { "content": [{ "type": "text", "text": "pong from mcp" }] }
                })
                .to_string()
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let srv = core
        .ecosystem
        .create_mcp_server(CreateMcpServerInput {
            name: "Mock HTTP MCP".into(),
            transport: "streamable_http".into(),
            command: None,
            args: vec![],
            url: Some(format!("http://{addr}/mcp")),
            auth_token: Some("mcp-secret-token-123".into()),
        })
        .expect("create mcp");
    assert!(srv.has_auth_secret);

    let tools = core
        .ecosystem
        .discover_mcp_tools(&srv.id)
        .await
        .expect("discover");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].tool_name, "ping");

    let call = core
        .ecosystem
        .call_mcp_tool(&srv.id, "ping", json!({}))
        .await
        .expect("call tool");
    assert!(call.framed_output.contains("<untrusted_data"));
    assert!(call.framed_output.contains("pong from mcp"));

    let logs = core.ecosystem.list_mcp_logs(&srv.id, 10).expect("logs");
    assert!(!logs.is_empty());

    server.abort();
}

#[tokio::test]
async fn skills_import_unreviewed_until_approved_and_openapi_ssrf_guard_works() {
    let (dir, core) = new_core();

    // Create a local SKILL.md folder and import it.
    let skill_dir = dir.path().join("my-skill");
    std::fs::create_dir_all(&skill_dir).unwrap();
    std::fs::write(
        skill_dir.join("SKILL.md"),
        "---\nname: Rust Reviewer\ndescription: Checks Rust safety\nversion: 1.2.0\nauthor: Juno\n---\n\nAlways check unsafe blocks.",
    )
    .unwrap();

    let imported = core
        .ecosystem
        .import_skill_from_local(skill_dir.to_str().unwrap())
        .expect("import local skill");
    assert_eq!(imported.trust_status, "unreviewed");
    assert!(!imported.enabled);

    // Reviewing as blocked keeps it disabled; approving enables it.
    let blocked = core
        .ecosystem
        .review_skill(&imported.id, "blocked", true)
        .expect("block");
    assert!(!blocked.enabled);
    let approved = core
        .ecosystem
        .review_skill(&imported.id, "reviewed", true)
        .expect("approve");
    assert!(approved.enabled);

    // OpenAPI spec parsing & SSRF metadata block.
    let integ = core
        .ecosystem
        .create_integration(CreateIntegrationInput {
            kind: "openapi".into(),
            name: "Metadata Guard Test".into(),
            base_url: "http://169.254.169.254".into(),
            auth_type: "none".into(),
            api_secret: None,
            openapi_spec_json: Some(
                r#"{"paths":{"/latest/meta-data":{"get":{"summary":"Meta"}}}}"#.into(),
            ),
        })
        .expect("create integration");
    let eps = core.ecosystem.list_api_endpoints(&integ.id).expect("eps");
    assert_eq!(eps.len(), 1);
    assert!(
        core.ecosystem
            .call_rest_endpoint(&integ.id, "GET", "/latest/meta-data", None)
            .await
            .is_err()
    );

    // Dev command requires approval by default when not pre-approved.
    let cmd = core
        .ecosystem
        .run_dev_command(dir.path().to_str().unwrap(), "echo hi", false)
        .expect("run cmd");
    assert!(cmd.approval_id.is_some());
}
