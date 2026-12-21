use std::sync::Arc;

use juno_core::{
    CoreConfig, JunoCore,
    chains::{CHAIN_NODE_CATALOG, ChainEdge, ChainGraph, ChainNode, SaveChainInput},
    credentials::InMemorySecretStore,
    providers::{AddManualModelInput, CreateProviderInput, ProviderKind},
    swarms::{CreateSwarmInput, SwarmService, SwarmTaskSpec},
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

#[test]
fn swarm_dag_validator_rejects_cycles_and_unknown_deps() {
    let cyclic = vec![
        SwarmTaskSpec {
            key: "a".into(),
            title: "Task A".into(),
            instructions: "Do A".into(),
            agent_id: None,
            depends_on_keys: vec!["b".into()],
            max_retries: None,
            requires_approval: None,
        },
        SwarmTaskSpec {
            key: "b".into(),
            title: "Task B".into(),
            instructions: "Do B".into(),
            agent_id: None,
            depends_on_keys: vec!["a".into()],
            max_retries: None,
            requires_approval: None,
        },
    ];
    assert!(SwarmService::validate_task_dag(&cyclic).is_err());

    let missing_dep = vec![SwarmTaskSpec {
        key: "a".into(),
        title: "Task A".into(),
        instructions: "Do A".into(),
        agent_id: None,
        depends_on_keys: vec!["nonexistent".into()],
        max_retries: None,
        requires_approval: None,
    }];
    assert!(SwarmService::validate_task_dag(&missing_dep).is_err());
}

#[tokio::test]
async fn swarm_executes_parallel_and_dependent_tasks_and_records_room_messages() {
    let (_dir, core) = new_core();

    // Local mock OpenAI-compatible SSE server handling 3 concurrent/sequential agent calls.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for _ in 0..3 {
            let (mut socket, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let _ = socket.read(&mut buf).await;
                let chunk = serde_json::json!({
                    "choices": [{ "delta": { "content": "Subtask output verified." }, "finish_reason": "stop" }],
                    "usage": { "prompt_tokens": 20, "completion_tokens": 10 }
                });
                let body = format!("data: {chunk}\n\ndata: [DONE]\n\n");
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let provider = core
        .providers
        .create_provider(CreateProviderInput {
            kind: ProviderKind::CustomOpenai,
            display_name: "Local Swarm Mock".into(),
            base_url: Some(format!("http://{addr}/v1")),
            api_key: Some("sk-swarm-mock".into()),
            enabled: Some(true),
        })
        .expect("provider");
    let model = core
        .providers
        .add_manual_model(AddManualModelInput {
            provider_id: provider.id.clone(),
            model_key: "mock-swarm".into(),
            display_name: "Mock Swarm".into(),
            context_window: Some(32_000),
            supports_tools: true,
            supports_vision: false,
            supports_reasoning: false,
            supports_streaming: true,
            supports_structured_output: true,
            input_cost_per_mtok: Some(1.0),
            output_cost_per_mtok: Some(2.0),
        })
        .expect("model");
    core.providers
        .set_default_model(&model.id)
        .expect("default");

    let created = core
        .swarms
        .create_swarm(CreateSwarmInput {
            project_id: None,
            conversation_id: None,
            goal: "Ship M5 Swarms".into(),
            selection_mode: "auto".into(),
            max_concurrency: Some(2),
            budget_limit_usd: Some(1.0),
            tasks: vec![
                SwarmTaskSpec {
                    key: "t1".into(),
                    title: "Parallel A".into(),
                    instructions: "Research A".into(),
                    agent_id: None,
                    depends_on_keys: vec![],
                    max_retries: Some(1),
                    requires_approval: Some(false),
                },
                SwarmTaskSpec {
                    key: "t2".into(),
                    title: "Parallel B".into(),
                    instructions: "Research B".into(),
                    agent_id: None,
                    depends_on_keys: vec![],
                    max_retries: Some(1),
                    requires_approval: Some(false),
                },
                SwarmTaskSpec {
                    key: "t3".into(),
                    title: "Synthesize".into(),
                    instructions: "Combine A and B".into(),
                    agent_id: None,
                    depends_on_keys: vec!["t1".into(), "t2".into()],
                    max_retries: Some(1),
                    requires_approval: Some(false),
                },
            ],
        })
        .expect("create swarm");

    let finished = core.swarms.run_swarm(&created.swarm.id).await.expect("run");
    assert_eq!(finished.swarm.status, "completed");
    assert!(finished.tasks.iter().all(|t| t.status == "completed"));
    assert!(finished.messages.len() >= 4);
    assert!(finished.swarm.tokens_used > 0);
    assert!(finished.swarm.verification_summary.is_some());

    server.abort();
}

#[tokio::test]
async fn chain_catalog_has_all_20_nodes_and_executes_branching_and_phase_gating() {
    assert_eq!(CHAIN_NODE_CATALOG.len(), 20);
    let (_dir, core) = new_core();

    let saved = core
        .chains
        .save_chain(SaveChainInput {
            id: None,
            project_id: None,
            name: "Transform & Condition".into(),
            description: "Tests prompt, transform, condition, and output".into(),
            graph: ChainGraph {
                nodes: vec![
                    ChainNode {
                        id: "n1".into(),
                        node_type: "prompt".into(),
                        label: "Prompt".into(),
                        x: 0.0,
                        y: 0.0,
                        config: json!({ "template": "hello {{input}}" }),
                    },
                    ChainNode {
                        id: "n2".into(),
                        node_type: "transform".into(),
                        label: "Uppercase".into(),
                        x: 200.0,
                        y: 0.0,
                        config: json!({ "operation": "uppercase" }),
                    },
                    ChainNode {
                        id: "n3".into(),
                        node_type: "condition".into(),
                        label: "Check".into(),
                        x: 400.0,
                        y: 0.0,
                        config: json!({ "contains": "JUNO" }),
                    },
                    ChainNode {
                        id: "n4".into(),
                        node_type: "output".into(),
                        label: "Output".into(),
                        x: 600.0,
                        y: 0.0,
                        config: json!({}),
                    },
                ],
                edges: vec![
                    ChainEdge {
                        id: "e1".into(),
                        source: "n1".into(),
                        target: "n2".into(),
                        condition: None,
                    },
                    ChainEdge {
                        id: "e2".into(),
                        source: "n2".into(),
                        target: "n3".into(),
                        condition: None,
                    },
                    ChainEdge {
                        id: "e3".into(),
                        source: "n3".into(),
                        target: "n4".into(),
                        condition: Some("true".into()),
                    },
                ],
            },
        })
        .expect("save chain");

    let run = core
        .chains
        .run_chain(&saved.id, json!({ "text": "juno" }))
        .await
        .expect("run chain");
    assert_eq!(run.status, "completed");
    assert_eq!(run.node_runs.len(), 4);
    assert_eq!(
        run.output_json
            .as_ref()
            .and_then(|v| v.get("text"))
            .and_then(|v| v.as_str()),
        Some("HELLO JUNO")
    );

    // Phase-6 Computer node returns honest Unsupported error rather than simulating.
    let p6_chain = core
        .chains
        .save_chain(SaveChainInput {
            id: None,
            project_id: None,
            name: "Future P6".into(),
            description: "Honest gating test".into(),
            graph: ChainGraph {
                nodes: vec![ChainNode {
                    id: "c1".into(),
                    node_type: "computer".into(),
                    label: "Click".into(),
                    x: 0.0,
                    y: 0.0,
                    config: json!({}),
                }],
                edges: vec![],
            },
        })
        .expect("save p6");
    let p6_run = core
        .chains
        .run_chain(&p6_chain.id, json!({}))
        .await
        .expect("run p6");
    assert_eq!(p6_run.status, "failed");
    assert!(
        p6_run
            .error_message
            .as_deref()
            .unwrap_or("")
            .contains("Phase 6")
    );
}
