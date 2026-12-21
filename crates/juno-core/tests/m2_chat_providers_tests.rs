use juno_core::chat::{
    CreateConversationInput, ExecutionMode, SendMessageInput, detect_execution_mode,
    slash_commands_catalog,
};
use juno_core::credentials::{InMemorySecretStore, SecretStore};
use juno_core::memory::{CreateMemoryInput, UpdateMemoryInput};
use juno_core::projects::CreateProjectInput;
use juno_core::providers::{
    AddManualModelInput, CreateProviderInput, ProviderHealth, ProviderKind,
};
use juno_core::router::RouteRequest;
use juno_core::{CoreConfig, JunoCore};
use std::sync::Arc;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn boot_core() -> (TempDir, JunoCore, Arc<InMemorySecretStore>) {
    let dir = TempDir::new().expect("tempdir");
    let store = Arc::new(InMemorySecretStore::new());
    let core = JunoCore::boot(CoreConfig::new(dir.path()), store.clone()).expect("boot");
    (dir, core, store)
}

async fn spawn_mock_openai_server() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let base_url = format!("http://{addr}/v1");

    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");

                if first_line.starts_with("GET /v1/models") {
                    let body = r#"{"data":[{"id":"mock-gpt-4o","name":"Mock GPT-4o","context_length":128000}]}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                } else if first_line.starts_with("POST /v1/chat/completions") {
                    let sse = concat!(
                        "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n",
                        "data: {\"choices\":[{\"delta\":{\"content\":\"from Juno!\"}}]}\n\n",
                        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":5,\"cost\":0.00012}}\n\n",
                        "data: [DONE]\n\n"
                    );
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n{sse}"
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                } else {
                    let _ = socket
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                        .await;
                }
            });
        }
    });
    (base_url, handle)
}

#[tokio::test]
async fn provider_discovery_streaming_analytics_and_secret_hygiene() {
    let (_dir, core, store) = boot_core();
    let (base_url, server) = spawn_mock_openai_server().await;

    let api_key = "sk-test-secret-value-1234567890-abcd";
    let provider = core
        .providers
        .create_provider(CreateProviderInput {
            kind: ProviderKind::CustomOpenai,
            display_name: "Local Mock OpenAI".to_owned(),
            base_url: Some(base_url),
            api_key: Some(api_key.to_owned()),
            enabled: Some(true),
        })
        .expect("create provider");

    assert!(provider.has_secret);
    assert_eq!(provider.secret_last4.as_deref(), Some("abcd"));

    // Verify secret is in SecretStore, NOT in SQLite providers table!
    let secret_ref = provider.secret_ref.clone().expect("secret_ref");
    assert!(store.get_internal(&secret_ref).expect("get").is_some());
    let stored_row: String = core
        .db
        .lock()
        .expect("lock")
        .query_row(
            "SELECT display_name || COALESCE(base_url,'') || COALESCE(secret_ref,'') FROM providers WHERE id = ?1",
            [&provider.id],
            |r| r.get(0),
        )
        .expect("query");
    assert!(!stored_row.contains(api_key));

    // Local-only mode must allow loopback mock server discovery!
    let test_res = core
        .providers
        .test_and_discover(&provider.id)
        .await
        .expect("discover");
    assert_eq!(test_res.health_status, ProviderHealth::Healthy);
    assert_eq!(test_res.discovered_models, 1);

    let models = core
        .providers
        .list_models(Some(&provider.id))
        .expect("list models");
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].model_key, "mock-gpt-4o");
    assert!(models[0].supports_vision);

    // Local-only mode MUST block non-loopback cloud providers.
    let cloud = core
        .providers
        .create_provider(CreateProviderInput {
            kind: ProviderKind::Openai,
            display_name: "Blocked Cloud".to_owned(),
            base_url: None,
            api_key: Some("sk-cloud-key-9876543210-wxyz".to_owned()),
            enabled: Some(true),
        })
        .expect("create cloud provider");
    let blocked = core
        .providers
        .test_and_discover(&cloud.id)
        .await
        .expect("blocked check");
    assert_eq!(blocked.health_status, ProviderHealth::Offline);
    assert!(
        blocked
            .error
            .unwrap_or_default()
            .contains("Local-only mode")
    );

    // Real SSE streaming reply + analytics persistence.
    let conv = core
        .chat
        .create_conversation(CreateConversationInput {
            title: None,
            folder_id: None,
            project_id: None,
            provider_id: Some(provider.id.clone()),
            model_id: Some(models[0].id.clone()),
            routing_mode: Some("manual".to_owned()),
            reasoning_mode: None,
            custom_instructions: Some("Be concise.".to_owned()),
        })
        .expect("create conv");

    let mut deltas = String::new();
    let reply = core
        .chat
        .stream_reply(
            SendMessageInput {
                conversation_id: conv.id.clone(),
                content: "Say hello".to_owned(),
                parent_message_id: None,
                model_id: Some(models[0].id.clone()),
                attachment_ids: Vec::new(),
                execution_mode_override: None,
                voice_session_id: None,
                agent_key: None,
                system_prompt_override: None,
            },
            false,
            |chunk| deltas.push_str(&chunk.delta),
        )
        .await
        .expect("stream reply");

    assert_eq!(deltas, "Hello from Juno!");
    assert_eq!(reply.content, "Hello from Juno!");
    assert_eq!(reply.status, "completed");
    assert_eq!(reply.input_tokens, 12);
    assert_eq!(reply.output_tokens, 5);
    assert_eq!(reply.cost_kind, "confirmed");

    // Verify usage_events recorded accurately.
    let summary = core.analytics.summary(None).expect("summary");
    assert_eq!(summary.total_events, 1);
    assert_eq!(summary.input_tokens, 12);
    assert_eq!(summary.output_tokens, 5);
    assert!((summary.confirmed_cost_usd - 0.00012).abs() < 1e-9);

    // Verify message is searchable via global FTS5 search.
    let hits = core.search.search("Juno", 10).expect("search");
    assert!(hits.iter().any(|h| h.entity_type == "message"));

    // Verify export Markdown & JSON + branching.
    let md = core
        .chat
        .export_conversation_markdown(&conv.id)
        .expect("export md");
    assert!(md.contains("Hello from Juno!"));
    let branch = core
        .chat
        .branch_conversation(&conv.id, &reply.id, Some("Forked"))
        .expect("branch");
    assert_eq!(branch.title, "Forked");
    assert_eq!(
        core.chat
            .list_messages(&branch.id)
            .expect("branch msgs")
            .len(),
        2
    );

    server.abort();
}

#[test]
fn router_selects_by_capability_budget_and_fallback() {
    let (_dir, core, _store) = boot_core();
    let local = core
        .providers
        .create_provider(CreateProviderInput {
            kind: ProviderKind::Ollama,
            display_name: "Ollama".to_owned(),
            base_url: None,
            api_key: None,
            enabled: Some(true),
        })
        .expect("ollama");

    let text_model = core
        .providers
        .add_manual_model(AddManualModelInput {
            provider_id: local.id.clone(),
            model_key: "llama3".to_owned(),
            display_name: "Llama 3".to_owned(),
            context_window: Some(8192),
            supports_tools: true,
            supports_vision: false,
            supports_reasoning: false,
            supports_streaming: true,
            supports_structured_output: true,
            input_cost_per_mtok: Some(0.0),
            output_cost_per_mtok: Some(0.0),
        })
        .expect("text model");

    let vision_model = core
        .providers
        .add_manual_model(AddManualModelInput {
            provider_id: local.id.clone(),
            model_key: "llava".to_owned(),
            display_name: "LLaVA Vision".to_owned(),
            context_window: Some(4096),
            supports_tools: false,
            supports_vision: true,
            supports_reasoning: false,
            supports_streaming: true,
            supports_structured_output: false,
            input_cost_per_mtok: None,
            output_cost_per_mtok: None,
        })
        .expect("vision model");

    let vision_pick = core
        .router
        .select(&RouteRequest {
            require_vision: true,
            ..Default::default()
        })
        .expect("route vision");
    assert_eq!(vision_pick.model_id, vision_model.id);

    let fallback = core
        .router
        .next_fallback(&RouteRequest::default(), &text_model.id)
        .expect("fallback");
    assert_eq!(fallback.model_id, vision_model.id);
    assert!(fallback.is_fallback);
}

#[test]
fn memory_projects_attachments_intent_and_slash_commands() {
    let (_dir, core, _store) = boot_core();

    let project = core
        .projects
        .create(CreateProjectInput {
            name: "Alpha".to_owned(),
            description: Some("Core app".to_owned()),
            color: None,
            icon: None,
            workspace_path: None,
            custom_instructions: Some("Use Rust.".to_owned()),
            default_model_id: None,
            budget_limit_usd: Some(25.0),
        })
        .expect("project");

    let mem = core
        .memory
        .create(CreateMemoryInput {
            scope: "project".to_owned(),
            project_id: Some(project.id.clone()),
            agent_id: None,
            conversation_id: None,
            kind: "decision".to_owned(),
            title: "Database choice".to_owned(),
            content: "Use bundled SQLite WAL with FTS5 indexing".to_owned(),
            source_type: None,
            source_id: None,
        })
        .expect("memory");

    let retrieved = core
        .memory
        .retrieve_for_context("SQLite indexing", Some(&project.id), None, 5)
        .expect("retrieve");
    assert_eq!(retrieved.len(), 1);
    assert_eq!(retrieved[0].id, mem.id);

    // Disabled memory must not be retrieved for context.
    core.memory
        .update(UpdateMemoryInput {
            id: mem.id.clone(),
            title: None,
            content: None,
            kind: None,
            scope: None,
            enabled: Some(false),
        })
        .expect("disable");
    assert!(
        core.memory
            .retrieve_for_context("SQLite indexing", Some(&project.id), None, 5)
            .expect("retrieve empty")
            .is_empty()
    );

    // Attachments extract text safely.
    let conv = core
        .chat
        .create_conversation(CreateConversationInput {
            title: Some("Attachment test".to_owned()),
            folder_id: None,
            project_id: Some(project.id),
            provider_id: None,
            model_id: None,
            routing_mode: None,
            reasoning_mode: None,
            custom_instructions: None,
        })
        .expect("conv");
    let att = core
        .chat
        .add_attachment(&conv.id, "notes.md", "text/markdown", b"# Hello attachment")
        .expect("attachment");
    assert_eq!(att.extracted_text.as_deref(), Some("# Hello attachment"));

    // Intent classification & slash commands inventory.
    assert_eq!(
        detect_execution_mode("Ask three agents to research hosting"),
        ExecutionMode::Swarm
    );
    assert_eq!(
        detect_execution_mode("Create a presentation from notes"),
        ExecutionMode::DocumentGeneration
    );
    assert_eq!(detect_execution_mode("Hello Juno"), ExecutionMode::Normal);

    let cmds = slash_commands_catalog();
    assert_eq!(cmds.len(), 12);
    assert!(
        cmds.iter()
            .find(|c| c.command == "/models")
            .unwrap()
            .active_now
    );
    assert!(
        cmds.iter()
            .find(|c| c.command == "/swarm")
            .unwrap()
            .active_now
    );
    assert!(
        cmds.iter()
            .find(|c| c.command == "/computer")
            .unwrap()
            .active_now
    );
    assert!(
        cmds.iter()
            .find(|c| c.command == "/browser")
            .unwrap()
            .active_now
    );
    assert!(
        cmds.iter()
            .find(|c| c.command == "/code")
            .unwrap()
            .active_now
    );
    assert!(
        cmds.iter()
            .find(|c| c.command == "/research")
            .unwrap()
            .active_now
    );
    assert!(cmds.iter().all(|c| c.active_now));
}
