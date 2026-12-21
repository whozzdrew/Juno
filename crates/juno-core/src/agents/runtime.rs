use super::types::{AgentPresenceState, AgentRecord, AgentRunRecord, AgentRunStep};
use crate::analytics::{AnalyticsService, CostKind, RecordUsageEvent};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::memory::{CreateMemoryInput, MemoryService};
use crate::permissions::{
    AuditEntryInput, AuditLogger, PermissionCheckRequest, PermissionManager, PermissionOutcome,
};
use crate::projects::ProjectService;
use crate::providers::{CompletionRequest, LlmMessage, ProviderManager};
use crate::router::{ModelRouter, RouteRequest};
use crate::run_control::RunControlRegistry;
use crate::security::frame_untrusted;
use chrono::Utc;
use rusqlite::params;
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct AgentRuntimeDeps {
    pub db: Database,
    pub providers: ProviderManager,
    pub router: ModelRouter,
    pub memory: MemoryService,
    pub projects: ProjectService,
    pub analytics: AnalyticsService,
    pub permissions: PermissionManager,
    pub audit: AuditLogger,
    pub controls: Arc<RunControlRegistry>,
    pub events: Arc<dyn EventBus>,
}

/// Executes an agent against a real configured model with structured tool-call support,
/// step/token/budget caps, `PermissionManager` checks, `frame_untrusted` tool outputs,
/// and live presence transitions persisted in SQLite and published on `EventBus`.
pub async fn execute_agent_run(
    deps: &AgentRuntimeDeps,
    agent: &AgentRecord,
    prompt: &str,
    project_id: Option<String>,
    conversation_id: Option<String>,
    parent_run_id: Option<String>,
) -> AppResult<AgentRunRecord> {
    let prompt_trimmed = prompt.trim();
    if prompt_trimmed.is_empty() {
        return Err(AppError::validation("Agent prompt cannot be empty"));
    }

    // Check permission in the `agents` domain before executing.
    let perm = deps.permissions.check(&PermissionCheckRequest {
        domain: "agents".to_owned(),
        action: "run".to_owned(),
        resource: format!("agent:{}", agent.slug),
        project_id: project_id.clone(),
        agent_id: Some(agent.id.clone()),
        tainted: false,
    });
    if matches!(perm, PermissionOutcome::Deny { .. }) {
        return Err(AppError::permission_denied(format!(
            "Execution of agent '{}' is denied by permission policy.",
            agent.name
        )));
    }

    // Resolve model via agent's preferred model or ModelRouter.
    let route = deps.router.select(&RouteRequest {
        preferred_model_id: agent.model_id.clone(),
        required_context_tokens: None,
        require_tools: false,
        require_vision: false,
        require_reasoning: false,
        exclude_model_ids: Vec::new(),
    })?;

    let run_id = Uuid::now_v7().to_string();
    let started_at = Utc::now().to_rfc3339();
    let handle = deps.controls.register(&run_id, "agent_run");

    // Create persisted agent_runs row immediately.
    {
        let conn = deps.db.lock()?;
        conn.execute(
            "INSERT INTO agent_runs (
                id, agent_id, agent_version, project_id, conversation_id, parent_run_id,
                status, input_prompt, final_output, steps_used, tokens_used, cost_usd,
                trace_json, error_message, started_at, ended_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'thinking', ?7, NULL, 0, 0, 0.0, '[]', NULL, ?8, NULL)",
            params![
                run_id,
                agent.id,
                agent.current_version,
                project_id,
                conversation_id,
                parent_run_id,
                prompt_trimmed,
                started_at,
            ],
        )?;
    }

    set_agent_presence(deps, &agent.id, AgentPresenceState::Thinking);

    let mut trace: Vec<AgentRunStep> = Vec::new();
    let (system_prompt, mut messages) =
        build_initial_messages(deps, agent, prompt_trimmed, project_id.as_deref());
    let enabled_tools: Vec<String> = agent
        .tool_grants
        .iter()
        .filter(|g| g.enabled)
        .map(|g| g.tool_key.clone())
        .collect();

    let max_steps = agent.max_steps.clamp(1, 25);
    let max_tokens = agent.max_tokens_per_run.clamp(512, 200_000);
    let mut steps_used: i64 = 0;
    let mut tokens_used: i64 = 0;
    let mut cost_usd: f64 = 0.0;
    let mut final_output: Option<String> = None;
    let mut final_status = "completed".to_owned();
    let mut error_message: Option<String> = None;

    for step in 1..=max_steps {
        if handle.cancel_token.is_cancelled() {
            final_status = "cancelled".to_owned();
            error_message = Some("Agent run cancelled by user".to_owned());
            break;
        }
        handle.wait_if_paused().await;
        if let Some(budget) = agent.budget_limit_usd
            && cost_usd >= budget
        {
            final_status = "failed".to_owned();
            error_message = Some(format!(
                "Agent budget limit (${budget:.4}) reached after {steps_used} steps."
            ));
            break;
        }
        if tokens_used >= max_tokens {
            final_status = "failed".to_owned();
            error_message = Some(format!(
                "Agent token limit ({max_tokens}) reached after {steps_used} steps."
            ));
            break;
        }

        steps_used = step;
        set_agent_presence(deps, &agent.id, AgentPresenceState::Thinking);
        trace.push(AgentRunStep {
            step,
            kind: "model_call".to_owned(),
            label: format!("Model step {step} ({})", route.display_name),
            detail: format!("Calling {} via {}", route.model_key, route.reason),
            ts: Utc::now().to_rfc3339(),
        });

        let req = CompletionRequest {
            model_key: route.model_key.clone(),
            messages: messages.clone(),
            system_prompt: Some(system_prompt.clone()),
            temperature: Some(0.3),
            max_tokens: Some(((max_tokens - tokens_used).clamp(256, 4096)) as u32),
            reasoning_mode: None,
        };

        let step_result = deps
            .providers
            .stream_chat(&route.provider_id, &req, &handle.cancel_token, |_delta| {})
            .await;

        let res = match step_result {
            Ok(r) => r,
            Err(err) => {
                final_status = if handle.cancel_token.is_cancelled() {
                    "cancelled".to_owned()
                } else {
                    "failed".to_owned()
                };
                error_message = Some(err.message.clone());
                trace.push(AgentRunStep {
                    step,
                    kind: "error".to_owned(),
                    label: "Model call failed".to_owned(),
                    detail: err.message,
                    ts: Utc::now().to_rfc3339(),
                });
                break;
            }
        };

        let step_tokens = res.usage.input_tokens + res.usage.output_tokens;
        tokens_used += step_tokens;
        let step_cost = estimate_step_cost(
            deps,
            &route.model_id,
            res.usage.input_tokens,
            res.usage.output_tokens,
        );
        cost_usd += step_cost.unwrap_or(0.0);

        let _ = deps.analytics.record(RecordUsageEvent {
            project_id: project_id.clone(),
            conversation_id: conversation_id.clone(),
            agent_id: Some(agent.id.clone()),
            swarm_id: None,
            chain_run_id: None,
            workflow_run_id: None,
            provider_id: Some(route.provider_id.clone()),
            model_id: Some(route.model_id.clone()),
            operation_type: "agent_step".to_owned(),
            input_tokens: res.usage.input_tokens,
            output_tokens: res.usage.output_tokens,
            cached_tokens: res.usage.cached_tokens,
            latency_ms: Some(res.latency_ms),
            duration_ms: Some(res.latency_ms),
            cost_usd: step_cost,
            cost_kind: if step_cost.is_some() {
                CostKind::Estimated
            } else {
                CostKind::Unknown
            },
            status: "ok".to_owned(),
            error_code: None,
            tool_name: None,
        });

        // Check if the model emitted a structured tool call (`{"tool": "...", "args": {...}}`).
        if let Some((tool_name, args)) = parse_tool_call(&res.content) {
            if !enabled_tools.iter().any(|t| t == &tool_name) {
                let denied_msg = format!(
                    "Tool '{tool_name}' is not granted to agent '{}'. Respond without calling this tool.",
                    agent.name
                );
                trace.push(AgentRunStep {
                    step,
                    kind: "tool_denied".to_owned(),
                    label: format!("Denied tool: {tool_name}"),
                    detail: denied_msg.clone(),
                    ts: Utc::now().to_rfc3339(),
                });
                messages.push(LlmMessage {
                    role: "assistant".to_owned(),
                    content: res.content,
                    images: Vec::new(),
                });
                messages.push(LlmMessage {
                    role: "user".to_owned(),
                    content: denied_msg,
                    images: Vec::new(),
                });
                continue;
            }

            set_agent_presence(deps, &agent.id, AgentPresenceState::Working);
            let tool_output =
                execute_builtin_tool(deps, agent, project_id.as_deref(), &tool_name, &args);
            let framed = frame_untrusted("tool_output", &format!("tool:{tool_name}"), &tool_output);
            trace.push(AgentRunStep {
                step,
                kind: "tool_call".to_owned(),
                label: format!("Executed tool: {tool_name}"),
                detail: tool_output.chars().take(400).collect(),
                ts: Utc::now().to_rfc3339(),
            });
            messages.push(LlmMessage {
                role: "assistant".to_owned(),
                content: res.content,
                images: Vec::new(),
            });
            messages.push(LlmMessage {
                role: "user".to_owned(),
                content: format!("Tool '{tool_name}' result:\n{}", framed.wrapped),
                images: Vec::new(),
            });
            continue;
        }

        // Final natural-language answer.
        final_output = Some(res.content);
        break;
    }

    if final_output.is_none() && final_status == "completed" {
        final_status = "failed".to_owned();
        error_message = Some(format!(
            "Agent reached max_steps ({max_steps}) without producing a final answer."
        ));
    }

    deps.controls.remove(&run_id);
    let ended_at = Utc::now().to_rfc3339();
    let end_presence = match final_status.as_str() {
        "completed" => AgentPresenceState::Completed,
        "cancelled" => AgentPresenceState::Idle,
        _ => AgentPresenceState::Failed,
    };
    set_agent_presence(deps, &agent.id, end_presence);

    let trace_json = serde_json::to_string(&trace).unwrap_or_else(|_| "[]".to_owned());
    {
        let conn = deps.db.lock()?;
        conn.execute(
            "UPDATE agent_runs
             SET status = ?1, final_output = ?2, steps_used = ?3, tokens_used = ?4,
                 cost_usd = ?5, trace_json = ?6, error_message = ?7, ended_at = ?8
             WHERE id = ?9",
            params![
                final_status,
                final_output,
                steps_used,
                tokens_used,
                cost_usd,
                trace_json,
                error_message,
                ended_at,
                run_id,
            ],
        )?;
    }

    let _ = deps.audit.append(AuditEntryInput {
        actor_type: "agent".to_owned(),
        actor_id: Some(agent.id.clone()),
        run_id: Some(run_id.clone()),
        domain: "agents".to_owned(),
        action: "run".to_owned(),
        resource: format!("agent:{}", agent.slug),
        decision: "allow".to_owned(),
        approval_id: None,
        rule_id: None,
        tainted: false,
        summary: format!(
            "Agent '{}' finished with status '{}' ({steps_used} steps, {tokens_used} tokens)",
            agent.name, final_status
        ),
        outcome: if final_status == "completed" {
            "ok".to_owned()
        } else {
            final_status.clone()
        },
        error_code: None,
    });

    Ok(AgentRunRecord {
        id: run_id,
        agent_id: agent.id.clone(),
        agent_version: agent.current_version,
        project_id,
        conversation_id,
        parent_run_id,
        status: final_status,
        input_prompt: prompt_trimmed.to_owned(),
        final_output,
        steps_used,
        tokens_used,
        cost_usd,
        trace,
        error_message,
        started_at,
        ended_at: Some(ended_at),
    })
}

fn build_initial_messages(
    deps: &AgentRuntimeDeps,
    agent: &AgentRecord,
    prompt: &str,
    project_id: Option<&str>,
) -> (String, Vec<LlmMessage>) {
    let mut sys = String::new();
    if !agent.system_prompt.trim().is_empty() {
        sys.push_str(agent.system_prompt.trim());
    } else {
        sys.push_str(&format!("You are {}, {}.", agent.name, agent.role));
    }
    if !agent.personality.trim().is_empty() {
        sys.push_str(&format!("\nPersonality: {}", agent.personality.trim()));
    }
    if !agent.specialization.trim().is_empty() {
        sys.push_str(&format!(
            "\nSpecialization: {}",
            agent.specialization.trim()
        ));
    }

    let enabled_tools: Vec<&str> = agent
        .tool_grants
        .iter()
        .filter(|g| g.enabled)
        .map(|g| g.tool_key.as_str())
        .collect();
    if !enabled_tools.is_empty() {
        sys.push_str("\n\nAvailable tools: ");
        sys.push_str(&enabled_tools.join(", "));
        sys.push_str(
            "\nTo invoke a tool, respond ONLY with JSON: {\"tool\":\"<name>\",\"args\":{...}}. Otherwise respond directly in plain text/Markdown.",
        );
    }

    if agent.memory_enabled
        && let Ok(items) = deps
            .memory
            .retrieve_for_context(prompt, project_id, Some(&agent.id), 4)
        && !items.is_empty()
    {
        let mut mem_block = String::new();
        for m in items {
            mem_block.push_str(&format!("- [{}] {}: {}\n", m.scope, m.title, m.content));
        }
        let framed = frame_untrusted("memory_item", "agent_memory", &mem_block);
        sys.push_str("\n\nRelevant local memory:\n");
        sys.push_str(&framed.wrapped);
    }

    (
        sys,
        vec![LlmMessage {
            role: "user".to_owned(),
            content: prompt.to_owned(),
            images: Vec::new(),
        }],
    )
}

fn parse_tool_call(content: &str) -> Option<(String, Value)> {
    let trimmed = content.trim();
    let json_str = trimmed
        .strip_prefix("```json")
        .and_then(|s| s.strip_suffix("```"))
        .map(str::trim)
        .unwrap_or(trimmed);
    if !json_str.starts_with('{') || !json_str.ends_with('}') {
        return None;
    }
    let val: Value = serde_json::from_str(json_str).ok()?;
    let tool = val.get("tool")?.as_str()?.trim().to_owned();
    if tool.is_empty() {
        return None;
    }
    let args = val
        .get("args")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    Some((tool, args))
}

fn execute_builtin_tool(
    deps: &AgentRuntimeDeps,
    agent: &AgentRecord,
    project_id: Option<&str>,
    tool_name: &str,
    args: &Value,
) -> String {
    match tool_name {
        "get_current_time" => Utc::now().to_rfc3339(),
        "list_projects" => match deps.projects.list(false) {
            Ok(list) => {
                if list.is_empty() {
                    "No active projects.".to_owned()
                } else {
                    list.into_iter()
                        .map(|p| format!("- {} ({}): {}", p.name, p.id, p.description))
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            }
            Err(e) => format!("Error listing projects: {}", e.message),
        },
        "search_memory" => {
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            match deps.memory.list(None, project_id, Some(query), 8) {
                Ok(items) => {
                    if items.is_empty() {
                        "No matching memories found.".to_owned()
                    } else {
                        items
                            .into_iter()
                            .map(|m| format!("- [{}] {}: {}", m.scope, m.title, m.content))
                            .collect::<Vec<_>>()
                            .join("\n")
                    }
                }
                Err(e) => format!("Error searching memory: {}", e.message),
            }
        }
        "save_memory" => {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Agent Note");
            let content = args.get("content").and_then(Value::as_str).unwrap_or("");
            if content.trim().is_empty() {
                return "Refused to save empty memory content.".to_owned();
            }
            match deps.memory.create(CreateMemoryInput {
                scope: "agent".to_owned(),
                project_id: project_id.map(str::to_owned),
                agent_id: Some(agent.id.clone()),
                conversation_id: None,
                kind: "agent_memory".to_owned(),
                title: title.to_owned(),
                content: content.to_owned(),
                source_type: Some("agent_tool".to_owned()),
                source_id: Some(agent.id.clone()),
            }) {
                Ok(rec) => format!("Saved agent memory '{}' (id: {}).", rec.title, rec.id),
                Err(e) => format!("Error saving memory: {}", e.message),
            }
        }
        "list_agents" => match deps.db.lock() {
            Ok(conn) => {
                let res = (|| -> rusqlite::Result<Vec<String>> {
                    let mut stmt = conn.prepare(
                        "SELECT name, role, presence_state FROM agents WHERE archived_at IS NULL ORDER BY name ASC",
                    )?;
                    let rows = stmt.query_map([], |r| {
                        Ok(format!(
                            "- {} ({}) [{}]",
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?
                        ))
                    })?;
                    rows.collect()
                })();
                match res {
                    Ok(lines) if lines.is_empty() => "No agents configured.".to_owned(),
                    Ok(lines) => lines.join("\n"),
                    Err(e) => format!("Error listing agents: {e}"),
                }
            }
            Err(e) => format!("DB lock error: {}", e.message),
        },
        "create_agent" => {
            let name = args
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                return "create_agent requires a non-empty 'name'.".to_owned();
            }
            let role = args
                .get("role")
                .and_then(Value::as_str)
                .unwrap_or("Specialist");
            let spec = args
                .get("specialization")
                .and_then(Value::as_str)
                .unwrap_or("General tasks");
            let sys_prompt = args
                .get("system_prompt")
                .and_then(Value::as_str)
                .unwrap_or("You are a helpful specialist agent in Juno.");
            let id = Uuid::now_v7().to_string();
            let slug = format!(
                "{}-{}",
                name.to_lowercase()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect::<String>(),
                &id[..6]
            );
            let now = Utc::now().to_rfc3339();
            match deps.db.lock() {
                Ok(conn) => match conn.execute(
                    "INSERT INTO agents (
                        id, slug, name, avatar_id, description, personality, role, specialization,
                        system_prompt, provider_id, model_id, memory_enabled, memory_scope_json,
                        max_steps, max_tokens_per_run, budget_limit_usd, current_version,
                        presence_state, is_template_origin, archived_at, created_at, updated_at
                    ) VALUES (?1, ?2, ?3, NULL, ?4, 'Helpful and focused.', ?5, ?6, ?7, NULL, NULL, 1, '[\"agent\",\"project\"]', 8, 16000, 0.5, 1, 'idle', 0, NULL, ?8, ?8)",
                    params![id, slug, name, format!("Created by {}", agent.name), role, spec, sys_prompt, now],
                ) {
                    Ok(_) => format!("Created agent '{}' (id: {}, role: {}).", name, id, role),
                    Err(e) => format!("Error creating agent: {e}"),
                },
                Err(e) => format!("DB lock error: {}", e.message),
            }
        }
        "create_swarm" => {
            let goal = args
                .get("goal")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if goal.is_empty() {
                return "create_swarm requires a non-empty 'goal'.".to_owned();
            }
            let tasks_arr = args
                .get("tasks")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let swarm_id = Uuid::now_v7().to_string();
            let room_id = Uuid::now_v7().to_string();
            let now = Utc::now().to_rfc3339();
            match deps.db.lock() {
                Ok(mut conn) => {
                    let res = (|| -> rusqlite::Result<usize> {
                        let tx = conn.transaction()?;
                        tx.execute(
                            "INSERT INTO agent_rooms (id, name, description, project_id, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                            params![room_id, format!("Swarm: {}", &goal[..goal.len().min(40)]), goal, project_id, now],
                        )?;
                        tx.execute(
                            "INSERT INTO swarms (
                                id, room_id, project_id, goal, status, max_concurrency, budget_limit_usd,
                                tokens_used, cost_usd, shared_context_json, created_at, updated_at
                            ) VALUES (?1, ?2, ?3, ?4, 'planned', 3, 1.0, 0, 0.0, '{}', ?5, ?5)",
                            params![swarm_id, room_id, project_id, goal, now],
                        )?;
                        let mut count = 0usize;
                        for (idx, t) in tasks_arr.iter().enumerate() {
                            let title = t
                                .as_str()
                                .or_else(|| t.get("title").and_then(Value::as_str))
                                .unwrap_or("Subtask");
                            let task_id = Uuid::now_v7().to_string();
                            tx.execute(
                                "INSERT INTO swarm_tasks (
                                    id, swarm_id, title, prompt, assigned_agent_id, status, wave_index,
                                    max_retries, retries_used, requires_approval, output_text, error_message,
                                    created_at, updated_at
                                ) VALUES (?1, ?2, ?3, ?4, ?5, 'pending', ?6, 1, 0, 0, NULL, NULL, ?7, ?7)",
                                params![task_id, swarm_id, title, title, agent.id, idx as i64, now],
                            )?;
                            count += 1;
                        }
                        tx.commit()?;
                        Ok(count)
                    })();
                    match res {
                        Ok(n) => format!(
                            "Created swarm '{}' (id: {}) with {} task(s). Open Swarms to run it.",
                            goal, swarm_id, n
                        ),
                        Err(e) => format!("Error creating swarm: {e}"),
                    }
                }
                Err(e) => format!("DB lock error: {}", e.message),
            }
        }
        "list_workflows" => match deps.db.lock() {
            Ok(conn) => {
                let res = (|| -> rusqlite::Result<Vec<String>> {
                    let mut stmt = conn.prepare(
                        "SELECT name, trigger_kind, schedule_expr, enabled FROM workflows ORDER BY updated_at DESC LIMIT 20",
                    )?;
                    let rows = stmt.query_map([], |r| {
                        let enabled: i64 = r.get(3)?;
                        Ok(format!(
                            "- {} [{} / {}] ({})",
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Option<String>>(2)?
                                .unwrap_or_else(|| "manual".to_owned()),
                            if enabled != 0 { "enabled" } else { "disabled" }
                        ))
                    })?;
                    rows.collect()
                })();
                match res {
                    Ok(lines) if lines.is_empty() => "No workflows configured.".to_owned(),
                    Ok(lines) => lines.join("\n"),
                    Err(e) => format!("Error listing workflows: {e}"),
                }
            }
            Err(e) => format!("DB lock error: {}", e.message),
        },
        "create_workflow" => {
            let name = args
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                return "create_workflow requires a non-empty 'name'.".to_owned();
            }
            let trigger = args
                .get("trigger_kind")
                .and_then(Value::as_str)
                .unwrap_or("manual");
            let schedule = args.get("schedule_expr").and_then(Value::as_str);
            let summary = args
                .get("action_summary")
                .and_then(Value::as_str)
                .unwrap_or("Agent-created workflow");
            let wf_id = Uuid::now_v7().to_string();
            let ver_id = Uuid::now_v7().to_string();
            let now = Utc::now().to_rfc3339();
            let definition =
                serde_json::json!({ "action_summary": summary, "created_by": agent.name });
            match deps.db.lock() {
                Ok(mut conn) => {
                    let res = (|| -> rusqlite::Result<()> {
                        let tx = conn.transaction()?;
                        tx.execute(
                            "INSERT INTO workflows (id, name, description, trigger_kind, schedule_expr, enabled, current_version, definition_json, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, 1, 1, ?6, ?7, ?7)",
                            params![wf_id, name, summary, trigger, schedule, definition.to_string(), now],
                        )?;
                        tx.execute(
                            "INSERT INTO workflow_versions (id, workflow_id, version, definition_json, change_note, created_at)
                             VALUES (?1, ?2, 1, ?3, ?4, ?5)",
                            params![ver_id, wf_id, definition.to_string(), format!("Created by {}", agent.name), now],
                        )?;
                        tx.commit()?;
                        Ok(())
                    })();
                    match res {
                        Ok(_) => format!(
                            "Created workflow '{}' (id: {}, trigger: {}).",
                            name, wf_id, trigger
                        ),
                        Err(e) => format!("Error creating workflow: {e}"),
                    }
                }
                Err(e) => format!("DB lock error: {}", e.message),
            }
        }
        "create_project" => {
            let name = args
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                return "create_project requires a non-empty 'name'.".to_owned();
            }
            let desc = args
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned);
            match deps.projects.create(crate::projects::CreateProjectInput {
                name: name.to_owned(),
                description: desc,
                color: None,
                icon: None,
                workspace_path: None,
                custom_instructions: None,
                default_model_id: None,
                budget_limit_usd: None,
            }) {
                Ok(p) => format!("Created project '{}' (id: {}).", p.name, p.id),
                Err(e) => format!("Error creating project: {}", e.message),
            }
        }
        "list_tasks" => match deps.db.lock() {
            Ok(conn) => {
                let res = (|| -> rusqlite::Result<Vec<String>> {
                    let mut stmt = conn.prepare(
                        "SELECT title, status, priority FROM tasks WHERE status != 'done' ORDER BY created_at DESC LIMIT 20",
                    )?;
                    let rows = stmt.query_map([], |r| {
                        Ok(format!(
                            "- [{} / {}] {}",
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(0)?
                        ))
                    })?;
                    rows.collect()
                })();
                match res {
                    Ok(lines) if lines.is_empty() => "No open tasks.".to_owned(),
                    Ok(lines) => lines.join("\n"),
                    Err(e) => format!("Error listing tasks: {e}"),
                }
            }
            Err(e) => format!("DB lock error: {}", e.message),
        },
        "create_task" => {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return "create_task requires a non-empty 'title'.".to_owned();
            }
            let desc = args
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let prio = args
                .get("priority")
                .and_then(Value::as_str)
                .unwrap_or("medium");
            let id = Uuid::now_v7().to_string();
            let now = Utc::now().to_rfc3339();
            match deps.db.lock() {
                Ok(conn) => match conn.execute(
                    "INSERT INTO tasks (id, project_id, title, description, status, priority, due_at, completed_at, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 'todo', ?5, NULL, NULL, ?6, ?6)",
                    params![id, project_id, title, desc, prio, now],
                ) {
                    Ok(_) => format!("Created task '{}' (id: {}, priority: {}).", title, id, prio),
                    Err(e) => format!("Error creating task: {e}"),
                },
                Err(e) => format!("DB lock error: {}", e.message),
            }
        }
        "create_note" => {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if title.is_empty() {
                return "create_note requires a non-empty 'title'.".to_owned();
            }
            let content = args.get("content").and_then(Value::as_str).unwrap_or("");
            let id = Uuid::now_v7().to_string();
            let now = Utc::now().to_rfc3339();
            match deps.db.lock() {
                Ok(conn) => match conn.execute(
                    "INSERT INTO notes (id, project_id, title, content, tags_json, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, '[]', ?5, ?5)",
                    params![id, project_id, title, content, now],
                ) {
                    Ok(_) => format!("Created note '{}' (id: {}).", title, id),
                    Err(e) => format!("Error creating note: {e}"),
                },
                Err(e) => format!("DB lock error: {}", e.message),
            }
        }
        "delegate_to_agent" => {
            let slug = args
                .get("agent_slug")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let task = args
                .get("task")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if slug.is_empty() || task.is_empty() {
                return "delegate_to_agent requires 'agent_slug' and 'task'.".to_owned();
            }
            match deps.db.lock() {
                Ok(conn) => {
                    let target: Option<(String, String)> = conn
                        .query_row(
                            "SELECT id, name FROM agents WHERE (lower(slug) = ?1 OR lower(name) = ?1) AND archived_at IS NULL LIMIT 1",
                            params![slug],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .ok();
                    match target {
                        Some((target_id, target_name)) => {
                            let task_id = Uuid::now_v7().to_string();
                            let now = Utc::now().to_rfc3339();
                            let _ = conn.execute(
                                "INSERT INTO tasks (id, project_id, title, description, status, priority, due_at, completed_at, created_at, updated_at)
                                 VALUES (?1, ?2, ?3, ?4, 'in_progress', 'medium', NULL, NULL, ?5, ?5)",
                                params![
                                    task_id,
                                    project_id,
                                    format!("@{target_name}: {task}"),
                                    format!("Delegated by {} to {} ({})", agent.name, target_name, target_id),
                                    now
                                ],
                            );
                            format!(
                                "Delegated task to {} (id: {}): '{}'.",
                                target_name, target_id, task
                            )
                        }
                        None => format!("No active agent found matching '{slug}'."),
                    }
                }
                Err(e) => format!("DB lock error: {}", e.message),
            }
        }
        other => format!("Unknown tool '{other}'."),
    }
}

fn estimate_step_cost(
    deps: &AgentRuntimeDeps,
    model_id: &str,
    input_tokens: i64,
    output_tokens: i64,
) -> Option<f64> {
    let conn = deps.db.lock().ok()?;
    let (in_cost, out_cost): (Option<f64>, Option<f64>) = conn
        .query_row(
            "SELECT input_cost_per_mtok, output_cost_per_mtok FROM models WHERE id = ?1",
            params![model_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()?;
    match (in_cost, out_cost) {
        (Some(ic), Some(oc)) => {
            Some(((input_tokens as f64) * ic + (output_tokens as f64) * oc) / 1_000_000.0)
        }
        _ => None,
    }
}

pub fn set_agent_presence(deps: &AgentRuntimeDeps, agent_id: &str, state: AgentPresenceState) {
    if let Ok(conn) = deps.db.lock() {
        let _ = conn.execute(
            "UPDATE agents SET presence_state = ?1, updated_at = ?2 WHERE id = ?3",
            params![state.as_str(), Utc::now().to_rfc3339(), agent_id],
        );
    }
    deps.events.publish(DomainEvent::Custom {
        topic: "agent_presence".to_owned(),
        data: serde_json::json!({
            "agent_id": agent_id,
            "state": state.as_str(),
        }),
    });
}
