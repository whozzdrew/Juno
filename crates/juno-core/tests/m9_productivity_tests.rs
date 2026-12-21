use std::sync::Arc;

use base64::Engine as _;
use juno_core::{
    CoreConfig, JunoCore, credentials::InMemorySecretStore, productivity::SaveArtifactInput,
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
async fn secretary_comms_approval_research_citations_creative_and_workflows_work_end_to_end() {
    let (_dir, core) = new_core();

    // Secretary: task + briefing.
    let task = core
        .productivity
        .create_task("Ship M9", "Complete productivity suite", "high", None, None)
        .expect("create task");
    let briefing = core.productivity.daily_briefing().expect("briefing");
    assert_eq!(briefing.open_tasks.len(), 1);
    core.productivity
        .update_task_status(&task.id, "done")
        .expect("complete task");

    // Communications: Keychain secret + mandatory approval before sending.
    let acct = core
        .productivity
        .add_comm_account(
            "gmail",
            "Work Gmail",
            "me@example.com",
            Some("oauth-tok-123"),
        )
        .expect("add account");
    assert!(acct.has_secret);
    let msg = core
        .productivity
        .queue_outbound_message(&acct.id, "team@example.com", "Status", "All checks green")
        .expect("queue outbound");
    assert_eq!(msg.status, "waiting_approval");
    assert!(msg.approval_id.is_some());

    // Research: sourced_fact MUST have a real source_id (DB + Rust CHECK).
    let sess = core
        .productivity
        .create_research_session("Local-first AI")
        .expect("create research session");
    assert!(
        core.productivity
            .add_research_claim(&sess.id, None, "sourced_fact", "Uncited fact")
            .is_err()
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = vec![0u8; 4096];
        let _ = socket.read(&mut buf).await;
        let html = "<html><head><title>SQLite WAL Spec</title></head><body>WAL mode enables concurrent reads.</body></html>";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            html.len(),
            html
        );
        let _ = socket.write_all(resp.as_bytes()).await;
    });

    let src = core
        .productivity
        .ingest_research_url(&sess.id, &format!("http://{addr}/wal"))
        .await
        .expect("ingest source");
    assert_eq!(src.title, "SQLite WAL Spec");
    let fact = core
        .productivity
        .add_research_claim(
            &sess.id,
            Some(src.id.clone()),
            "sourced_fact",
            "WAL enables concurrent reads",
        )
        .expect("add cited fact");
    assert_eq!(fact.source_id.as_deref(), Some(src.id.as_str()));

    // Creative Studio: real artifact written atomically to disk with SHA-256.
    let artifact = core
        .productivity
        .save_creative_artifact(SaveArtifactInput {
            project_id: None,
            kind: "csv".into(),
            title: "Metrics".into(),
            filename: "metrics.csv".into(),
            mime_type: "text/csv".into(),
            content_base64: base64::engine::general_purpose::STANDARD.encode(b"a,b\n1,2\n"),
        })
        .expect("save artifact");
    assert!(artifact.size_bytes > 0);
    assert_eq!(artifact.sha256.len(), 64);

    // Automation Studio: versioned workflow + run history.
    let wf = core
        .productivity
        .save_workflow(
            None,
            "Daily Sync",
            "Runs daily briefing",
            "cron",
            Some("0 9 * * 1-5".into()),
            vec![json!({ "step": "briefing" })],
            true,
        )
        .expect("save wf");
    let wf_v2 = core
        .productivity
        .save_workflow(
            Some(wf.id.clone()),
            "Daily Sync",
            "Updated",
            "cron",
            Some("0 8 * * 1-5".into()),
            vec![json!({ "step": "briefing" })],
            true,
        )
        .expect("update wf");
    assert_eq!(wf_v2.current_version, 2);
    let run = core.productivity.run_workflow(&wf.id).expect("run wf");
    assert_eq!(run.status, "completed");

    server.abort();
}
