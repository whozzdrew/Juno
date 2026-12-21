pub mod types;

pub use types::*;

use crate::agents::AgentService;
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::memory::{CreateMemoryInput, MemoryService};
use crate::permissions::{
    ApprovalCategory, ApprovalQueue, CreateApprovalRequest, PermissionDomain,
};
use crate::providers::{CompletionRequest, LlmMessage, ProviderManager};
use crate::router::{ModelRouter, RouteRequest};
use crate::run_control::RunControlRegistry;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

#[derive(Clone)]
pub struct ChainService {
    db: Database,
    providers: ProviderManager,
    router: ModelRouter,
    agents: AgentService,
    memory: MemoryService,
    approvals: ApprovalQueue,
    controls: Arc<RunControlRegistry>,
    events: Arc<dyn EventBus>,
}

impl ChainService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        providers: ProviderManager,
        router: ModelRouter,
        agents: AgentService,
        memory: MemoryService,
        approvals: ApprovalQueue,
        controls: Arc<RunControlRegistry>,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            providers,
            router,
            agents,
            memory,
            approvals,
            controls,
            events,
        }
    }

    pub fn validate_graph(graph: &ChainGraph) -> AppResult<Vec<String>> {
        if graph.nodes.is_empty() {
            return Err(AppError::validation(
                "Chain graph must contain at least one node.",
            ));
        }
        let mut ids = HashSet::new();
        for n in &graph.nodes {
            if n.id.trim().is_empty() {
                return Err(AppError::validation("Chain node id cannot be empty"));
            }
            if !ids.insert(n.id.clone()) {
                return Err(AppError::validation(format!(
                    "Duplicate chain node id '{}'",
                    n.id
                )));
            }
            if !CHAIN_NODE_CATALOG
                .iter()
                .any(|m| m.node_type == n.node_type)
            {
                return Err(AppError::validation(format!(
                    "Unknown chain node type '{}'",
                    n.node_type
                )));
            }
        }

        let mut indegree: HashMap<String, usize> = ids.iter().map(|id| (id.clone(), 0)).collect();
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();
        for e in &graph.edges {
            if !ids.contains(&e.source) || !ids.contains(&e.target) {
                return Err(AppError::validation(format!(
                    "Edge '{}' references unknown node ({} -> {})",
                    e.id, e.source, e.target
                )));
            }
            if e.source == e.target {
                return Err(AppError::validation(format!(
                    "Self-loop edge on node '{}'",
                    e.source
                )));
            }
            adj.entry(e.source.clone())
                .or_default()
                .push(e.target.clone());
            *indegree.entry(e.target.clone()).or_insert(0) += 1;
        }

        let mut q: VecDeque<String> = graph
            .nodes
            .iter()
            .filter(|n| indegree.get(&n.id).copied().unwrap_or(0) == 0)
            .map(|n| n.id.clone())
            .collect();
        let mut order = Vec::with_capacity(graph.nodes.len());
        while let Some(id) = q.pop_front() {
            order.push(id.clone());
            if let Some(nexts) = adj.get(&id) {
                for nxt in nexts {
                    if let Some(deg) = indegree.get_mut(nxt) {
                        *deg -= 1;
                        if *deg == 0 {
                            q.push_back(nxt.clone());
                        }
                    }
                }
            }
        }
        if order.len() != graph.nodes.len() {
            return Err(AppError::validation("Chain graph contains a cycle."));
        }
        Ok(order)
    }

    pub fn save_chain(&self, input: SaveChainInput) -> AppResult<ChainRecord> {
        if input.name.trim().is_empty() {
            return Err(AppError::validation("Chain name cannot be empty"));
        }
        Self::validate_graph(&input.graph)?;
        let graph_json = serde_json::to_string(&input.graph)?;
        let now = Utc::now().to_rfc3339();

        if let Some(id) = input.id {
            let conn = self.db.lock()?;
            let current_ver: i64 = conn
                .query_row(
                    "SELECT version FROM chains WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| AppError::not_found(format!("Chain '{id}' not found")))?;
            let next_ver = current_ver + 1;
            conn.execute(
                "UPDATE chains SET project_id = ?1, name = ?2, description = ?3, graph_json = ?4, version = ?5, updated_at = ?6 WHERE id = ?7",
                params![
                    input.project_id,
                    input.name.trim(),
                    input.description.trim(),
                    graph_json,
                    next_ver,
                    now,
                    id,
                ],
            )?;
            drop(conn);
            return self
                .get_chain(&id)?
                .ok_or_else(|| AppError::internal("Failed to reload updated chain"));
        }

        let id = Uuid::now_v7().to_string();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO chains (id, project_id, name, description, graph_json, version, is_template, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, 0, ?6, ?6)",
            params![
                id,
                input.project_id,
                input.name.trim(),
                input.description.trim(),
                graph_json,
                now,
            ],
        )?;
        drop(conn);
        self.get_chain(&id)?
            .ok_or_else(|| AppError::internal("Failed to reload created chain"))
    }

    pub fn list_chains(&self) -> AppResult<Vec<ChainRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, name, description, graph_json, version, is_template, created_at, updated_at
             FROM chains ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], map_chain_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_chain(&self, id: &str) -> AppResult<Option<ChainRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, project_id, name, description, graph_json, version, is_template, created_at, updated_at
             FROM chains WHERE id = ?1",
            params![id],
            map_chain_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn delete_chain(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM chains WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Generates a validated draft ChainGraph from a natural-language description using a configured LLM.
    pub async fn generate_from_nl(&self, description: &str) -> AppResult<ChainGraph> {
        let trimmed = description.trim();
        if trimmed.is_empty() {
            return Err(AppError::validation("Description cannot be empty"));
        }
        let route = self.router.select(&RouteRequest::default())?;
        let token = tokio_util::sync::CancellationToken::new();
        let req = CompletionRequest {
            model_key: route.model_key,
            system_prompt: Some(
                "Return ONLY valid JSON matching {\"nodes\":[{\"id\":\"n1\",\"node_type\":\"prompt|model|agent|transform|memory_read|memory_write|condition|merge|output\",\"label\":\"...\",\"x\":100,\"y\":100,\"config\":{}}],\"edges\":[{\"id\":\"e1\",\"source\":\"n1\",\"target\":\"n2\",\"condition\":null}]}. No markdown fences.".to_owned(),
            ),
            messages: vec![LlmMessage {
                role: "user".to_owned(),
                content: format!("Design a Juno visual chain for: {trimmed}"),
                images: Vec::new(),
            }],
            temperature: Some(0.2),
            max_tokens: Some(1200),
            reasoning_mode: None,
        };
        let res = self
            .providers
            .stream_chat(&route.provider_id, &req, &token, |_| {})
            .await?;
        let raw = res
            .content
            .trim()
            .strip_prefix("```json")
            .and_then(|s| s.strip_suffix("```"))
            .map(str::trim)
            .unwrap_or(res.content.trim());
        let graph: ChainGraph = serde_json::from_str(raw).map_err(|e| {
            AppError::validation(format!(
                "Model did not return a valid chain JSON graph: {e}"
            ))
        })?;
        Self::validate_graph(&graph)?;
        Ok(graph)
    }

    pub async fn run_chain(&self, chain_id: &str, input: Value) -> AppResult<ChainRunRecord> {
        let chain = self
            .get_chain(chain_id)?
            .ok_or_else(|| AppError::not_found(format!("Chain '{chain_id}' not found")))?;
        let topo_order = Self::validate_graph(&chain.graph)?;

        let run_id = Uuid::now_v7().to_string();
        let started_at = Utc::now().to_rfc3339();
        let handle = self.controls.register(&run_id, "chain_run");
        let input_str = serde_json::to_string(&input)?;

        {
            let conn = self.db.lock()?;
            conn.execute(
                "INSERT INTO chain_runs (id, chain_id, chain_version, status, input_json, output_json, current_node_id, error_message, started_at, ended_at)
                 VALUES (?1, ?2, ?3, 'running', ?4, NULL, NULL, NULL, ?5, NULL)",
                params![run_id, chain.id, chain.version, input_str, started_at],
            )?;
        }

        let node_map: HashMap<String, &ChainNode> = chain
            .graph
            .nodes
            .iter()
            .map(|n| (n.id.clone(), n))
            .collect();
        let mut outputs: HashMap<String, Value> = HashMap::new();
        let mut node_runs: Vec<ChainNodeRunRecord> = Vec::new();
        let mut last_output: Option<Value> = None;
        let mut final_status = "completed".to_owned();
        let mut run_error: Option<String> = None;

        for node_id in topo_order {
            if handle.cancel_token.is_cancelled() {
                final_status = "cancelled".to_owned();
                run_error = Some("Chain run cancelled by user".to_owned());
                break;
            }
            handle.wait_if_paused().await;

            let Some(node) = node_map.get(&node_id) else {
                continue;
            };
            let incoming_edges: Vec<&ChainEdge> = chain
                .graph
                .edges
                .iter()
                .filter(|e| e.target == node_id)
                .collect();

            // Evaluate conditional edges: if all incoming edges fail their condition, skip node.
            if !incoming_edges.is_empty() {
                let any_active = incoming_edges.iter().any(|e| {
                    let Some(src_val) = outputs.get(&e.source) else {
                        return false;
                    };
                    match e
                        .condition
                        .as_deref()
                        .map(str::trim)
                        .filter(|c| !c.is_empty())
                    {
                        None => true,
                        Some("true") => src_val
                            .get("matched")
                            .and_then(Value::as_bool)
                            .unwrap_or(true),
                        Some("false") => !src_val
                            .get("matched")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        Some(sub) => src_val.to_string().contains(sub),
                    }
                });
                if !any_active {
                    let nr =
                        self.record_node_run(&run_id, node, "skipped", json!({}), None, None, 0)?;
                    node_runs.push(nr);
                    continue;
                }
            }

            let upstream_vals: Vec<Value> = incoming_edges
                .iter()
                .filter_map(|e| outputs.get(&e.source).cloned())
                .collect();
            let node_input = if upstream_vals.is_empty() {
                input.clone()
            } else if upstream_vals.len() == 1 {
                upstream_vals[0].clone()
            } else {
                json!({ "inputs": upstream_vals })
            };

            let t0 = Instant::now();
            let exec_res = self
                .execute_node(&run_id, node, &node_input, &handle.cancel_token)
                .await;
            let dur_ms = t0.elapsed().as_millis() as i64;

            match exec_res {
                Ok(NodeOutcome::Completed(val)) => {
                    let nr = self.record_node_run(
                        &run_id,
                        node,
                        "completed",
                        node_input,
                        Some(val.clone()),
                        None,
                        dur_ms,
                    )?;
                    node_runs.push(nr);
                    outputs.insert(node.id.clone(), val.clone());
                    last_output = Some(val);
                }
                Ok(NodeOutcome::WaitingApproval(msg)) => {
                    let nr = self.record_node_run(
                        &run_id,
                        node,
                        "waiting_approval",
                        node_input,
                        None,
                        Some(&msg),
                        dur_ms,
                    )?;
                    node_runs.push(nr);
                    final_status = "waiting_approval".to_owned();
                    run_error = Some(msg);
                    break;
                }
                Err(err) => {
                    let nr = self.record_node_run(
                        &run_id,
                        node,
                        "failed",
                        node_input,
                        None,
                        Some(&err.message),
                        dur_ms,
                    )?;
                    node_runs.push(nr);
                    final_status = "failed".to_owned();
                    run_error = Some(err.message);
                    break;
                }
            }
        }

        self.controls.remove(&run_id);
        let ended_at = Utc::now().to_rfc3339();
        let out_str = last_output
            .as_ref()
            .and_then(|v| serde_json::to_string(v).ok());
        {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE chain_runs SET status = ?1, output_json = ?2, error_message = ?3, ended_at = ?4 WHERE id = ?5",
                params![final_status, out_str, run_error, ended_at, run_id],
            )?;
        }
        self.events.publish(DomainEvent::Custom {
            topic: "chain_run_finished".to_owned(),
            data: serde_json::json!({ "chain_run_id": run_id, "status": final_status }),
        });

        Ok(ChainRunRecord {
            id: run_id,
            chain_id: chain.id,
            chain_version: chain.version,
            status: final_status,
            input_json: input,
            output_json: last_output,
            current_node_id: None,
            error_message: run_error,
            started_at,
            ended_at: Some(ended_at),
            node_runs,
        })
    }

    pub fn list_runs(&self, chain_id: &str, limit: u32) -> AppResult<Vec<ChainRunRecord>> {
        let clamped = limit.clamp(1, 50) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, chain_id, chain_version, status, input_json, output_json, current_node_id, error_message, started_at, ended_at
             FROM chain_runs WHERE chain_id = ?1 ORDER BY started_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![chain_id, clamped], |r| {
            let in_s: String = r.get(4)?;
            let out_s: Option<String> = r.get(5)?;
            Ok(ChainRunRecord {
                id: r.get(0)?,
                chain_id: r.get(1)?,
                chain_version: r.get(2)?,
                status: r.get(3)?,
                input_json: serde_json::from_str(&in_s).unwrap_or(json!({})),
                output_json: out_s.and_then(|s| serde_json::from_str(&s).ok()),
                current_node_id: r.get(6)?,
                error_message: r.get(7)?,
                started_at: r.get(8)?,
                ended_at: r.get(9)?,
                node_runs: Vec::new(),
            })
        })?;
        let mut runs = Vec::new();
        for r in rows {
            runs.push(r?);
        }
        for run in &mut runs {
            let mut ns = conn.prepare(
                "SELECT id, chain_run_id, node_id, node_type, attempt, status, input_json, output_json, error_message, duration_ms, started_at, ended_at
                 FROM chain_node_runs WHERE chain_run_id = ?1 ORDER BY started_at ASC",
            )?;
            let nrows = ns.query_map(params![run.id], |r| {
                let in_s: String = r.get(6)?;
                let out_s: Option<String> = r.get(7)?;
                Ok(ChainNodeRunRecord {
                    id: r.get(0)?,
                    chain_run_id: r.get(1)?,
                    node_id: r.get(2)?,
                    node_type: r.get(3)?,
                    attempt: r.get(4)?,
                    status: r.get(5)?,
                    input_json: serde_json::from_str(&in_s).unwrap_or(json!({})),
                    output_json: out_s.and_then(|s| serde_json::from_str(&s).ok()),
                    error_message: r.get(8)?,
                    duration_ms: r.get(9)?,
                    started_at: r.get(10)?,
                    ended_at: r.get(11)?,
                })
            })?;
            for nr in nrows {
                run.node_runs.push(nr?);
            }
        }
        Ok(runs)
    }

    async fn execute_node(
        &self,
        run_id: &str,
        node: &ChainNode,
        input: &Value,
        cancel: &tokio_util::sync::CancellationToken,
    ) -> AppResult<NodeOutcome> {
        let input_text = value_to_text(input);
        match node.node_type.as_str() {
            "prompt" => {
                let tpl = node
                    .config
                    .get("template")
                    .and_then(Value::as_str)
                    .unwrap_or("{{input}}");
                let rendered = tpl.replace("{{input}}", &input_text);
                Ok(NodeOutcome::Completed(json!({ "text": rendered })))
            }
            "transform" => {
                let op = node
                    .config
                    .get("operation")
                    .and_then(Value::as_str)
                    .unwrap_or("trim");
                let out = match op {
                    "uppercase" => input_text.to_uppercase(),
                    "lowercase" => input_text.to_lowercase(),
                    _ => input_text.trim().to_owned(),
                };
                Ok(NodeOutcome::Completed(json!({ "text": out })))
            }
            "condition" => {
                let needle = node
                    .config
                    .get("contains")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let matched = input_text.to_lowercase().contains(&needle.to_lowercase());
                Ok(NodeOutcome::Completed(
                    json!({ "matched": matched, "text": input_text }),
                ))
            }
            "loop" => {
                let count = node
                    .config
                    .get("iterations")
                    .and_then(Value::as_u64)
                    .unwrap_or(2)
                    .clamp(1, 10);
                let mut acc = input_text;
                for i in 1..=count {
                    acc = format!("{acc}\n[pass {i}]");
                }
                Ok(NodeOutcome::Completed(
                    json!({ "text": acc, "iterations": count }),
                ))
            }
            "parallel" | "merge" | "output" | "error_handler" => Ok(NodeOutcome::Completed(
                json!({ "text": input_text, "raw": input }),
            )),
            "tool" => {
                let tool = node
                    .config
                    .get("tool_key")
                    .and_then(Value::as_str)
                    .unwrap_or("get_current_time");
                let out = match tool {
                    "get_current_time" => Utc::now().to_rfc3339(),
                    other => format!("Tool '{other}' is not available in chain tool node."),
                };
                Ok(NodeOutcome::Completed(json!({ "text": out })))
            }
            "memory_read" => {
                let query = node
                    .config
                    .get("query")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&input_text);
                let items = self.memory.list(None, None, Some(query), 6)?;
                let text = items
                    .iter()
                    .map(|m| format!("- {}: {}", m.title, m.content))
                    .collect::<Vec<_>>()
                    .join("\n");
                Ok(NodeOutcome::Completed(
                    json!({ "text": text, "count": items.len() }),
                ))
            }
            "memory_write" => {
                let title = node
                    .config
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("Chain Memory");
                let rec = self.memory.create(CreateMemoryInput {
                    scope: "global".to_owned(),
                    project_id: None,
                    agent_id: None,
                    conversation_id: None,
                    kind: "note".to_owned(),
                    title: title.to_owned(),
                    content: input_text.clone(),
                    source_type: Some("chain".to_owned()),
                    source_id: Some(run_id.to_owned()),
                })?;
                Ok(NodeOutcome::Completed(
                    json!({ "memory_id": rec.id, "text": input_text }),
                ))
            }
            "model" => {
                let preferred = node
                    .config
                    .get("model_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let route = self.router.select(&RouteRequest {
                    preferred_model_id: preferred,
                    ..RouteRequest::default()
                })?;
                let req = CompletionRequest {
                    model_key: route.model_key,
                    system_prompt: node
                        .config
                        .get("system_prompt")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    messages: vec![LlmMessage {
                        role: "user".to_owned(),
                        content: input_text,
                        images: Vec::new(),
                    }],
                    temperature: Some(0.3),
                    max_tokens: Some(1500),
                    reasoning_mode: None,
                };
                let res = self
                    .providers
                    .stream_chat(&route.provider_id, &req, cancel, |_| {})
                    .await?;
                Ok(NodeOutcome::Completed(json!({ "text": res.content })))
            }
            "agent" => {
                let agent_id = node
                    .config
                    .get("agent_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        AppError::validation("Agent node requires 'agent_id' in config")
                    })?;
                let run = self
                    .agents
                    .run_agent(agent_id, &input_text, None, None, Some(run_id.to_owned()))
                    .await?;
                Ok(NodeOutcome::Completed(
                    json!({ "text": run.final_output.unwrap_or_default(), "run_id": run.id }),
                ))
            }
            "approval" => {
                let created = self.approvals.create(CreateApprovalRequest {
                    category: ApprovalCategory::IrreversibleOps,
                    actor_type: "chain".to_owned(),
                    actor_id: Some(node.id.clone()),
                    run_id: Some(run_id.to_owned()),
                    domain: PermissionDomain::Agents,
                    action: "chain_approval".to_owned(),
                    resource: format!("chain_run:{run_id}/node:{}", node.id),
                    payload_summary: json!({ "label": node.label, "preview": input_text.chars().take(200).collect::<String>() }),
                    tainted: false,
                    ttl_seconds: Some(3600),
                })?;
                Ok(NodeOutcome::WaitingApproval(format!(
                    "Approval request {} created; approve in Settings → Security.",
                    created.id
                )))
            }
            "computer" => Err(AppError::unsupported_platform(
                "Computer Control chain node becomes executable in Phase 6.",
            )),
            "browser" => Err(AppError::unsupported_platform(
                "Browser chain node becomes executable in Phase 7.",
            )),
            "mcp" | "skill" | "code" => Err(AppError::unsupported_platform(format!(
                "Chain node '{}' becomes executable in Phase 8.",
                node.node_type
            ))),
            other => Err(AppError::validation(format!(
                "Unsupported chain node type '{other}'"
            ))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_node_run(
        &self,
        chain_run_id: &str,
        node: &ChainNode,
        status: &str,
        input_json: Value,
        output_json: Option<Value>,
        error_message: Option<&str>,
        duration_ms: i64,
    ) -> AppResult<ChainNodeRunRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let in_str = serde_json::to_string(&input_json)?;
        let out_str = output_json
            .as_ref()
            .and_then(|v| serde_json::to_string(v).ok());
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO chain_node_runs (id, chain_run_id, node_id, node_type, attempt, status, input_json, output_json, error_message, duration_ms, started_at, ended_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
            params![
                id,
                chain_run_id,
                node.id,
                node.node_type,
                status,
                in_str,
                out_str,
                error_message,
                duration_ms,
                now,
            ],
        )?;
        Ok(ChainNodeRunRecord {
            id,
            chain_run_id: chain_run_id.to_owned(),
            node_id: node.id.clone(),
            node_type: node.node_type.clone(),
            attempt: 1,
            status: status.to_owned(),
            input_json,
            output_json,
            error_message: error_message.map(str::to_owned),
            duration_ms: Some(duration_ms),
            started_at: now.clone(),
            ended_at: Some(now),
        })
    }
}

enum NodeOutcome {
    Completed(Value),
    WaitingApproval(String),
}

fn value_to_text(v: &Value) -> String {
    if let Some(s) = v.get("text").and_then(Value::as_str) {
        return s.to_owned();
    }
    if let Some(s) = v.as_str() {
        return s.to_owned();
    }
    serde_json::to_string(v).unwrap_or_default()
}

fn map_chain_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ChainRecord> {
    let graph_str: String = r.get(4)?;
    let is_tpl: i32 = r.get(6)?;
    Ok(ChainRecord {
        id: r.get(0)?,
        project_id: r.get(1)?,
        name: r.get(2)?,
        description: r.get(3)?,
        graph: serde_json::from_str(&graph_str).unwrap_or(ChainGraph {
            nodes: Vec::new(),
            edges: Vec::new(),
        }),
        version: r.get(5)?,
        is_template: is_tpl != 0,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}
