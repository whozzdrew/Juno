use std::sync::Arc;

use juno_core::{
    CoreConfig, JunoCore,
    agents::{AgentPresenceState, AgentToolGrant, AvatarInput, AvatarKind, UpdateAgentInput},
    credentials::InMemorySecretStore,
    providers::{AddManualModelInput, CreateProviderInput, ProviderKind},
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

#[test]
fn seeds_seven_editable_templates_and_supports_versioning_clone_export_import() {
    let (_dir, core) = new_core();

    let agents = core.agents.list(false).expect("list agents");
    let names: Vec<&str> = agents.iter().map(|a| a.name.as_str()).collect();
    for expected in [
        "Atlas", "Nova", "Pixel", "Coder", "Sage", "Sentinel", "Echo",
    ] {
        assert!(
            names.contains(&expected),
            "Missing starter template {expected} in {names:?}"
        );
    }

    let atlas = agents.iter().find(|a| a.slug == "atlas").unwrap();
    assert_eq!(atlas.current_version, 1);
    assert_eq!(atlas.presence_state, AgentPresenceState::Idle);

    // Edit Atlas -> creates v2 snapshot.
    let updated = core
        .agents
        .update(
            &atlas.id,
            UpdateAgentInput {
                name: "Atlas Prime".into(),
                description: atlas.description.clone(),
                personality: "Decisive and concise".into(),
                role: atlas.role.clone(),
                specialization: atlas.specialization.clone(),
                system_prompt: "Updated prompt".into(),
                provider_id: None,
                model_id: None,
                memory_enabled: true,
                memory_scopes: atlas.memory_scopes.clone(),
                max_steps: 10,
                max_tokens_per_run: 20_000,
                budget_limit_usd: Some(1.0),
                avatar: Some(AvatarInput {
                    kind: AvatarKind::Library,
                    library_key: Some("compass".into()),
                    primary_color: "#0f172a".into(),
                    accent_color: "#38bdf8".into(),
                    image_base64: None,
                    mime_type: None,
                    generation_prompt: None,
                }),
                tool_grants: atlas.tool_grants.clone(),
                change_note: Some("Raised step cap".into()),
            },
        )
        .expect("update atlas");
    assert_eq!(updated.current_version, 2);
    assert_eq!(updated.name, "Atlas Prime");

    let versions = core.agents.list_versions(&atlas.id).expect("versions");
    assert_eq!(versions.len(), 2);

    // Roll back to v1 -> creates v3 with v1 name.
    let rolled = core
        .agents
        .rollback_version(&atlas.id, 1)
        .expect("rollback");
    assert_eq!(rolled.current_version, 3);
    assert_eq!(rolled.name, "Atlas");

    // Clone & sanitized export/import.
    let cloned = core
        .agents
        .clone_agent(&atlas.id, Some("Atlas Clone".into()))
        .expect("clone");
    assert_eq!(cloned.name, "Atlas Clone");
    assert_ne!(cloned.id, atlas.id);

    let bundle = core.agents.export_bundle(&atlas.id).expect("export");
    assert_eq!(bundle.format_version, 1);
    let imported = core.agents.import_bundle(bundle).expect("import");
    assert_ne!(imported.id, atlas.id);
    assert_ne!(imported.slug, atlas.slug);
}

#[tokio::test]
async fn agent_runtime_executes_tool_call_and_records_run_and_presence() {
    let (_dir, core) = new_core();

    // Local mock OpenAI-compatible SSE server: first turn calls `get_current_time`, second turn answers.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for turn in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 16384];
            let _ = socket.read(&mut buf).await;
            let content = if turn == 0 {
                r#"{"tool":"get_current_time","args":{}}"#
            } else {
                "Verified current UTC time via tool."
            };
            let chunk = serde_json::json!({
                "choices": [{ "delta": { "content": content }, "finish_reason": "stop" }],
                "usage": { "prompt_tokens": 25, "completion_tokens": 12 }
            });
            let body = format!("data: {chunk}\n\ndata: [DONE]\n\n");
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        }
    });

    let provider = core
        .providers
        .create_provider(CreateProviderInput {
            kind: ProviderKind::CustomOpenai,
            display_name: "Local Agent Mock".into(),
            base_url: Some(format!("http://{addr}/v1")),
            api_key: Some("sk-agent-mock-123".into()),
            enabled: Some(true),
        })
        .expect("create provider");

    let model = core
        .providers
        .add_manual_model(AddManualModelInput {
            provider_id: provider.id.clone(),
            model_key: "mock-agent-model".into(),
            display_name: "Mock Agent Model".into(),
            context_window: Some(32_000),
            supports_tools: true,
            supports_vision: false,
            supports_reasoning: false,
            supports_streaming: true,
            supports_structured_output: true,
            input_cost_per_mtok: Some(1.0),
            output_cost_per_mtok: Some(2.0),
        })
        .expect("add model");
    core.providers
        .set_default_model(&model.id)
        .expect("set default");

    let agents = core.agents.list(false).expect("list");
    let atlas = agents.iter().find(|a| a.slug == "atlas").unwrap();
    // Ensure get_current_time is granted.
    assert!(
        atlas
            .tool_grants
            .iter()
            .any(|g: &AgentToolGrant| g.tool_key == "get_current_time" && g.enabled)
    );

    let run = core
        .agents
        .run_agent(&atlas.id, "What time is it right now?", None, None, None)
        .await
        .expect("run agent");

    assert_eq!(run.status, "completed");
    assert_eq!(run.steps_used, 2);
    assert_eq!(
        run.final_output.as_deref(),
        Some("Verified current UTC time via tool.")
    );
    assert!(run.trace.iter().any(|s| s.kind == "tool_call"));

    let reloaded = core.agents.get(&atlas.id).expect("get").unwrap();
    assert_eq!(reloaded.presence_state, AgentPresenceState::Completed);

    let runs = core
        .agents
        .list_runs(Some(&atlas.id), 10)
        .expect("list runs");
    assert_eq!(runs.len(), 1);

    server.abort();
}
