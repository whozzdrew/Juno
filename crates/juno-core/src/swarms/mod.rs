pub mod types;

pub use types::*;

use crate::agents::{AgentPresenceState, AgentService};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::permissions::{
    ApprovalCategory, ApprovalQueue, ApprovalStatus, CreateApprovalRequest, PermissionDomain,
};
use crate::run_control::RunControlRegistry;
use crate::security::frame_untrusted;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use tokio::sync::Semaphore;
use uuid::Uuid;

#[derive(Clone)]
pub struct SwarmService {
    db: Database,
    agents: AgentService,
    approvals: ApprovalQueue,
    controls: Arc<RunControlRegistry>,
    events: Arc<dyn EventBus>,
}

impl SwarmService {
    pub fn new(
        db: Database,
        agents: AgentService,
        approvals: ApprovalQueue,
        controls: Arc<RunControlRegistry>,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            agents,
            approvals,
            controls,
            events,
        }
    }

    /// Validates that task dependency keys form a valid acyclic DAG (Kahn's algorithm).
    pub fn validate_task_dag(tasks: &[SwarmTaskSpec]) -> AppResult<()> {
        if tasks.is_empty() {
            return Err(AppError::validation(
                "A swarm must contain at least one task.",
            ));
        }
        let mut keys = HashSet::new();
        for t in tasks {
            if t.key.trim().is_empty() || t.title.trim().is_empty() {
                return Err(AppError::validation(
                    "Every swarm task requires a non-empty key and title.",
                ));
            }
            if !keys.insert(t.key.clone()) {
                return Err(AppError::validation(format!(
                    "Duplicate task key '{}'",
                    t.key
                )));
            }
        }

        let mut indegree: HashMap<String, usize> = keys.iter().map(|k| (k.clone(), 0)).collect();
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();
        for t in tasks {
            for dep in &t.depends_on_keys {
                if !keys.contains(dep) {
                    return Err(AppError::validation(format!(
                        "Task '{}' depends on unknown task key '{}'",
                        t.key, dep
                    )));
                }
                if dep == &t.key {
                    return Err(AppError::validation(format!(
                        "Task '{}' cannot depend on itself",
                        t.key
                    )));
                }
                adj.entry(dep.clone()).or_default().push(t.key.clone());
                *indegree.entry(t.key.clone()).or_insert(0) += 1;
            }
        }

        let mut queue: VecDeque<String> = indegree
            .iter()
            .filter_map(|(k, &deg)| if deg == 0 { Some(k.clone()) } else { None })
            .collect();
        let mut visited = 0usize;
        while let Some(node) = queue.pop_front() {
            visited += 1;
            if let Some(neighbors) = adj.get(&node) {
                for nxt in neighbors {
                    if let Some(d) = indegree.get_mut(nxt) {
                        *d -= 1;
                        if *d == 0 {
                            queue.push_back(nxt.clone());
                        }
                    }
                }
            }
        }
        if visited != tasks.len() {
            return Err(AppError::validation(
                "Swarm task dependencies contain a cycle.",
            ));
        }
        Ok(())
    }

    pub fn create_swarm(&self, input: CreateSwarmInput) -> AppResult<SwarmDetail> {
        if input.goal.trim().is_empty() {
            return Err(AppError::validation("Swarm goal cannot be empty"));
        }
        if !matches!(input.selection_mode.as_str(), "auto" | "manual") {
            return Err(AppError::validation(
                "selection_mode must be 'auto' or 'manual'",
            ));
        }
        Self::validate_task_dag(&input.tasks)?;

        let all_agents = self.agents.list(false)?;
        let default_agent_id = all_agents.first().map(|a| a.id.clone());

        let swarm_id = Uuid::now_v7().to_string();
        let room_id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let max_concurrency = input.max_concurrency.unwrap_or(3).clamp(1, 8);
        let plan_json = serde_json::to_string(&input.tasks)?;

        let mut key_to_id = HashMap::new();
        for t in &input.tasks {
            key_to_id.insert(t.key.clone(), Uuid::now_v7().to_string());
        }

        {
            let mut conn = self.db.lock()?;
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO agent_rooms (id, project_id, swarm_id, title, status, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
                params![
                    room_id,
                    input.project_id,
                    swarm_id,
                    format!("Room: {}", input.goal.trim().chars().take(64).collect::<String>()),
                    now
                ],
            )?;
            tx.execute(
                "INSERT INTO swarms (
                    id, project_id, conversation_id, room_id, goal, selection_mode, status,
                    max_concurrency, budget_limit_usd, tokens_used, cost_usd, plan_json,
                    final_output, verification_summary, error_message, created_at, started_at, ended_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'planned', ?7, ?8, 0, 0.0, ?9, NULL, NULL, NULL, ?10, NULL, NULL)",
                params![
                    swarm_id,
                    input.project_id,
                    input.conversation_id,
                    room_id,
                    input.goal.trim(),
                    input.selection_mode,
                    max_concurrency,
                    input.budget_limit_usd,
                    plan_json,
                    now,
                ],
            )?;

            for (idx, t) in input.tasks.iter().enumerate() {
                let task_id = key_to_id[&t.key].clone();
                let assigned = t.agent_id.clone().or_else(|| {
                    if input.selection_mode == "auto" && !all_agents.is_empty() {
                        Some(all_agents[idx % all_agents.len()].id.clone())
                    } else {
                        default_agent_id.clone()
                    }
                });
                let max_retries = t.max_retries.unwrap_or(1).clamp(0, 5);
                let req_appr = i32::from(t.requires_approval.unwrap_or(false));
                tx.execute(
                    "INSERT INTO swarm_tasks (
                        id, swarm_id, agent_id, title, instructions, status, attempt_count,
                        max_retries, requires_approval, approval_id, output_text, error_message,
                        tokens_used, cost_usd, started_at, ended_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, 'pending', 0, ?6, ?7, NULL, NULL, NULL, 0, 0.0, NULL, NULL)",
                    params![
                        task_id,
                        swarm_id,
                        assigned,
                        t.title.trim(),
                        t.instructions.trim(),
                        max_retries,
                        req_appr,
                    ],
                )?;
            }

            for t in &input.tasks {
                let task_id = &key_to_id[&t.key];
                for dep_key in &t.depends_on_keys {
                    let dep_id = &key_to_id[dep_key];
                    tx.execute(
                        "INSERT INTO swarm_task_deps (task_id, depends_on_task_id) VALUES (?1, ?2)",
                        params![task_id, dep_id],
                    )?;
                }
            }

            tx.execute(
                "INSERT INTO swarm_messages (id, swarm_id, room_id, from_agent_id, to_agent_id, task_id, msg_type, content, created_at)
                 VALUES (?1, ?2, ?3, NULL, NULL, NULL, 'system', ?4, ?5)",
                params![
                    Uuid::now_v7().to_string(),
                    swarm_id,
                    room_id,
                    format!("Swarm planned with {} tasks for goal: {}", input.tasks.len(), input.goal.trim()),
                    now
                ],
            )?;
            tx.commit()?;
        }

        self.events.publish(DomainEvent::Custom {
            topic: "swarm_updated".to_owned(),
            data: serde_json::json!({ "swarm_id": swarm_id, "status": "planned" }),
        });
        self.get_detail(&swarm_id)
    }

    pub fn list_swarms(&self, limit: u32) -> AppResult<Vec<SwarmRecord>> {
        let clamped = limit.clamp(1, 100) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, conversation_id, room_id, goal, selection_mode, status,
                    max_concurrency, budget_limit_usd, tokens_used, cost_usd, final_output,
                    verification_summary, error_message, created_at, started_at, ended_at
             FROM swarms ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![clamped], map_swarm_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_detail(&self, swarm_id: &str) -> AppResult<SwarmDetail> {
        let conn = self.db.lock()?;
        let swarm = conn
            .query_row(
                "SELECT id, project_id, conversation_id, room_id, goal, selection_mode, status,
                        max_concurrency, budget_limit_usd, tokens_used, cost_usd, final_output,
                        verification_summary, error_message, created_at, started_at, ended_at
                 FROM swarms WHERE id = ?1",
                params![swarm_id],
                map_swarm_row,
            )
            .optional()?
            .ok_or_else(|| AppError::not_found(format!("Swarm '{swarm_id}' not found")))?;

        let room = if let Some(ref rid) = swarm.room_id {
            conn.query_row(
                "SELECT id, project_id, swarm_id, title, status, created_at, updated_at
                 FROM agent_rooms WHERE id = ?1",
                params![rid],
                |r| {
                    Ok(AgentRoomRecord {
                        id: r.get(0)?,
                        project_id: r.get(1)?,
                        swarm_id: r.get(2)?,
                        title: r.get(3)?,
                        status: r.get(4)?,
                        created_at: r.get(5)?,
                        updated_at: r.get(6)?,
                    })
                },
            )
            .optional()?
        } else {
            None
        };

        let mut dep_map: HashMap<String, Vec<String>> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT d.task_id, d.depends_on_task_id
                 FROM swarm_task_deps d
                 JOIN swarm_tasks t ON t.id = d.task_id
                 WHERE t.swarm_id = ?1",
            )?;
            let rows = stmt.query_map(params![swarm_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?;
            for row in rows {
                let (tid, dep) = row?;
                dep_map.entry(tid).or_default().push(dep);
            }
        }

        let mut tasks = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, swarm_id, agent_id, title, instructions, status, attempt_count,
                        max_retries, requires_approval, approval_id, output_text, error_message,
                        tokens_used, cost_usd, started_at, ended_at
                 FROM swarm_tasks WHERE swarm_id = ?1 ORDER BY rowid ASC",
            )?;
            let rows = stmt.query_map(params![swarm_id], |r| {
                let id: String = r.get(0)?;
                let req_appr: i32 = r.get(8)?;
                Ok(SwarmTaskRecord {
                    depends_on: dep_map.get(&id).cloned().unwrap_or_default(),
                    id,
                    swarm_id: r.get(1)?,
                    agent_id: r.get(2)?,
                    title: r.get(3)?,
                    instructions: r.get(4)?,
                    status: r.get(5)?,
                    attempt_count: r.get(6)?,
                    max_retries: r.get(7)?,
                    requires_approval: req_appr != 0,
                    approval_id: r.get(9)?,
                    output_text: r.get(10)?,
                    error_message: r.get(11)?,
                    tokens_used: r.get(12)?,
                    cost_usd: r.get(13)?,
                    started_at: r.get(14)?,
                    ended_at: r.get(15)?,
                })
            })?;
            for r in rows {
                tasks.push(r?);
            }
        }

        let mut messages = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, swarm_id, room_id, from_agent_id, to_agent_id, task_id, msg_type, content, created_at
                 FROM swarm_messages WHERE swarm_id = ?1 ORDER BY created_at ASC",
            )?;
            let rows = stmt.query_map(params![swarm_id], |r| {
                Ok(SwarmMessageRecord {
                    id: r.get(0)?,
                    swarm_id: r.get(1)?,
                    room_id: r.get(2)?,
                    from_agent_id: r.get(3)?,
                    to_agent_id: r.get(4)?,
                    task_id: r.get(5)?,
                    msg_type: r.get(6)?,
                    content: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })?;
            for r in rows {
                messages.push(r?);
            }
        }

        Ok(SwarmDetail {
            swarm,
            room,
            tasks,
            messages,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn post_message(
        &self,
        swarm_id: &str,
        room_id: Option<&str>,
        from_agent_id: Option<&str>,
        to_agent_id: Option<&str>,
        task_id: Option<&str>,
        msg_type: &str,
        content: &str,
    ) -> AppResult<SwarmMessageRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO swarm_messages (id, swarm_id, room_id, from_agent_id, to_agent_id, task_id, msg_type, content, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                id,
                swarm_id,
                room_id,
                from_agent_id,
                to_agent_id,
                task_id,
                msg_type,
                content,
                now
            ],
        )?;
        drop(conn);
        let msg = SwarmMessageRecord {
            id,
            swarm_id: swarm_id.to_owned(),
            room_id: room_id.map(str::to_owned),
            from_agent_id: from_agent_id.map(str::to_owned),
            to_agent_id: to_agent_id.map(str::to_owned),
            task_id: task_id.map(str::to_owned),
            msg_type: msg_type.to_owned(),
            content: content.to_owned(),
            created_at: now,
        };
        self.events.publish(DomainEvent::Custom {
            topic: "swarm_message".to_owned(),
            data: serde_json::json!({ "swarm_id": swarm_id, "message_id": msg.id }),
        });
        Ok(msg)
    }

    pub fn pause_swarm(&self, swarm_id: &str) -> bool {
        let ok = self.controls.pause(swarm_id);
        if ok {
            self.set_swarm_status(swarm_id, "paused", None);
        }
        ok
    }

    pub fn resume_swarm(&self, swarm_id: &str) -> bool {
        let ok = self.controls.resume(swarm_id);
        if ok {
            self.set_swarm_status(swarm_id, "running", None);
        }
        ok
    }

    pub fn cancel_swarm(&self, swarm_id: &str) -> bool {
        let ok = self.controls.cancel(swarm_id);
        if ok {
            self.set_swarm_status(swarm_id, "cancelled", Some("Cancelled by user"));
        }
        ok
    }

    /// Executes the swarm DAG wave-by-wave respecting dependencies, concurrency limits,
    /// retries, approval checkpoints, budget limits, pause/resume, and cancellation.
    pub async fn run_swarm(&self, swarm_id: &str) -> AppResult<SwarmDetail> {
        let detail = self.get_detail(swarm_id)?;
        let handle = self.controls.register(swarm_id, "swarm");
        let started_at = Utc::now().to_rfc3339();
        {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE swarms SET status = 'running', started_at = COALESCE(started_at, ?1), error_message = NULL WHERE id = ?2",
                params![started_at, swarm_id],
            )?;
        }
        self.publish_swarm_event(swarm_id, "running");

        let semaphore = Arc::new(Semaphore::new(
            detail.swarm.max_concurrency.clamp(1, 8) as usize
        ));
        let mut total_tokens = detail.swarm.tokens_used;
        let mut total_cost = detail.swarm.cost_usd;
        let mut final_status = "completed".to_owned();
        let mut swarm_error: Option<String> = None;

        loop {
            if handle.cancel_token.is_cancelled() {
                final_status = "cancelled".to_owned();
                swarm_error = Some("Swarm cancelled by user".to_owned());
                break;
            }
            handle.wait_if_paused().await;

            if let Some(budget) = detail.swarm.budget_limit_usd
                && total_cost >= budget
            {
                final_status = "failed".to_owned();
                swarm_error = Some(format!("Swarm budget limit (${budget:.4}) exceeded."));
                break;
            }

            let current = self.get_detail(swarm_id)?;
            let completed_outputs: HashMap<String, String> = current
                .tasks
                .iter()
                .filter(|t| t.status == "completed")
                .map(|t| (t.id.clone(), t.output_text.clone().unwrap_or_default()))
                .collect();
            let failed_ids: HashSet<String> = current
                .tasks
                .iter()
                .filter(|t| matches!(t.status.as_str(), "failed" | "cancelled"))
                .map(|t| t.id.clone())
                .collect();

            // Mark downstream tasks whose upstream dependency failed as skipped.
            for t in &current.tasks {
                if t.status == "pending" && t.depends_on.iter().any(|d| failed_ids.contains(d)) {
                    self.update_task_status(
                        &t.id,
                        "skipped",
                        None,
                        Some("Skipped because upstream dependency failed"),
                    );
                }
            }

            let refreshed = self.get_detail(swarm_id)?;
            let ready: Vec<SwarmTaskRecord> = refreshed
                .tasks
                .iter()
                .filter(|t| {
                    t.status == "pending"
                        && t.depends_on
                            .iter()
                            .all(|d| completed_outputs.contains_key(d))
                })
                .cloned()
                .collect();

            if ready.is_empty() {
                let any_waiting = refreshed
                    .tasks
                    .iter()
                    .any(|t| t.status == "waiting_approval");
                let any_failed = refreshed.tasks.iter().any(|t| t.status == "failed");
                if any_waiting {
                    final_status = "waiting_approval".to_owned();
                } else if any_failed {
                    final_status = "failed".to_owned();
                    swarm_error = Some("One or more swarm tasks failed.".to_owned());
                }
                break;
            }

            // Execute ready wave concurrently up to `max_concurrency`.
            let mut join_set = tokio::task::JoinSet::new();
            for task in ready {
                // Approval checkpoint before executing sensitive task.
                if task.requires_approval {
                    let approved =
                        self.check_or_create_task_approval(swarm_id, &detail.swarm, &task)?;
                    if !approved {
                        self.update_task_status(
                            &task.id,
                            "waiting_approval",
                            None,
                            Some("Waiting for user approval in Settings → Security"),
                        );
                        continue;
                    }
                }

                let svc = self.clone();
                let sem = semaphore.clone();
                let room_id = detail.swarm.room_id.clone();
                let project_id = detail.swarm.project_id.clone();
                let goal = detail.swarm.goal.clone();
                let upstream_ctx = task
                    .depends_on
                    .iter()
                    .filter_map(|d| completed_outputs.get(d).map(|o| (d.clone(), o.clone())))
                    .collect::<Vec<_>>();

                join_set.spawn(async move {
                    let _permit = sem.acquire_owned().await.ok()?;
                    Some(
                        svc.execute_single_task(
                            &task,
                            &goal,
                            room_id.as_deref(),
                            project_id,
                            &upstream_ctx,
                        )
                        .await,
                    )
                });
            }

            while let Some(res) = join_set.join_next().await {
                if let Ok(Some((toks, cost))) = res {
                    total_tokens += toks;
                    total_cost += cost;
                }
            }
        }

        self.controls.remove(swarm_id);

        let after = self.get_detail(swarm_id)?;
        let completed_count = after
            .tasks
            .iter()
            .filter(|t| t.status == "completed")
            .count();
        let failed_count = after.tasks.iter().filter(|t| t.status == "failed").count();
        let verification_summary = format!(
            "Verified {}/{} tasks completed ({} failed). Total: {} tokens, ${:.4}.",
            completed_count,
            after.tasks.len(),
            failed_count,
            total_tokens,
            total_cost
        );
        let final_output = if completed_count > 0 {
            Some(
                after
                    .tasks
                    .iter()
                    .filter(|t| t.status == "completed")
                    .map(|t| {
                        format!(
                            "### {}\n{}",
                            t.title,
                            t.output_text.as_deref().unwrap_or("")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n"),
            )
        } else {
            None
        };

        let ended_at = if final_status == "waiting_approval" {
            None
        } else {
            Some(Utc::now().to_rfc3339())
        };
        {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE swarms
                 SET status = ?1, tokens_used = ?2, cost_usd = ?3, final_output = ?4,
                     verification_summary = ?5, error_message = ?6, ended_at = ?7
                 WHERE id = ?8",
                params![
                    final_status,
                    total_tokens,
                    total_cost,
                    final_output,
                    verification_summary,
                    swarm_error,
                    ended_at,
                    swarm_id,
                ],
            )?;
        }
        let _ = self.post_message(
            swarm_id,
            detail.swarm.room_id.as_deref(),
            None,
            None,
            None,
            "decision",
            &format!("Swarm {final_status}: {verification_summary}"),
        );
        self.publish_swarm_event(swarm_id, &final_status);
        self.get_detail(swarm_id)
    }

    async fn execute_single_task(
        &self,
        task: &SwarmTaskRecord,
        goal: &str,
        room_id: Option<&str>,
        project_id: Option<String>,
        upstream_ctx: &[(String, String)],
    ) -> (i64, f64) {
        let Some(ref agent_id) = task.agent_id else {
            self.update_task_status(&task.id, "failed", None, Some("No agent assigned to task"));
            return (0, 0.0);
        };

        let mut prompt = format!(
            "Swarm Goal: {goal}\nYour Task: {}\nInstructions: {}",
            task.title, task.instructions
        );
        if !upstream_ctx.is_empty() {
            let combined = upstream_ctx
                .iter()
                .map(|(id, out)| format!("From task {id}:\n{out}"))
                .collect::<Vec<_>>()
                .join("\n\n");
            let framed = frame_untrusted("swarm_upstream", &task.id, &combined);
            prompt.push_str("\n\nShared context from completed upstream agents:\n");
            prompt.push_str(&framed.wrapped);
        }

        let _ = self.post_message(
            &task.swarm_id,
            room_id,
            None,
            Some(agent_id),
            Some(&task.id),
            "assignment",
            &format!("Assigned task '{}' to agent {}", task.title, agent_id),
        );

        let mut toks = 0i64;
        let mut cost = 0.0f64;
        let max_attempts = task.max_retries.max(0) + 1;

        for attempt in 1..=max_attempts {
            {
                let conn = self.db.lock().ok();
                if let Some(c) = conn {
                    let _ = c.execute(
                        "UPDATE swarm_tasks SET status = 'running', attempt_count = ?1, started_at = COALESCE(started_at, ?2) WHERE id = ?3",
                        params![attempt, Utc::now().to_rfc3339(), task.id],
                    );
                }
            }
            self.agents
                .set_presence(agent_id, AgentPresenceState::Communicating);
            self.publish_swarm_event(&task.swarm_id, "running");

            match self
                .agents
                .run_agent(
                    agent_id,
                    &prompt,
                    project_id.clone(),
                    None,
                    Some(task.swarm_id.clone()),
                )
                .await
            {
                Ok(run) if run.status == "completed" => {
                    toks += run.tokens_used;
                    cost += run.cost_usd;
                    let out = run.final_output.unwrap_or_default();
                    {
                        if let Ok(conn) = self.db.lock() {
                            let _ = conn.execute(
                                "UPDATE swarm_tasks
                                 SET status = 'completed', output_text = ?1, tokens_used = ?2,
                                     cost_usd = ?3, error_message = NULL, ended_at = ?4
                                 WHERE id = ?5",
                                params![out, toks, cost, Utc::now().to_rfc3339(), task.id],
                            );
                        }
                    }
                    let _ = self.post_message(
                        &task.swarm_id,
                        room_id,
                        Some(agent_id),
                        None,
                        Some(&task.id),
                        "output",
                        &out,
                    );
                    return (toks, cost);
                }
                Ok(run) => {
                    toks += run.tokens_used;
                    cost += run.cost_usd;
                    let err_msg = run
                        .error_message
                        .unwrap_or_else(|| format!("Agent exited with status '{}'", run.status));
                    if attempt == max_attempts {
                        self.update_task_status(&task.id, "failed", None, Some(&err_msg));
                    }
                }
                Err(err) => {
                    if attempt == max_attempts {
                        self.update_task_status(&task.id, "failed", None, Some(&err.message));
                    }
                }
            }
        }
        (toks, cost)
    }

    fn check_or_create_task_approval(
        &self,
        swarm_id: &str,
        swarm: &SwarmRecord,
        task: &SwarmTaskRecord,
    ) -> AppResult<bool> {
        if let Some(ref existing_id) = task.approval_id
            && let Some(req) = self.approvals.get(existing_id)?
        {
            return Ok(matches!(
                req.status,
                ApprovalStatus::ApprovedOnce | ApprovalStatus::ApprovedRuleCreated
            ));
        }

        let created = self.approvals.create(CreateApprovalRequest {
            category: ApprovalCategory::IrreversibleOps,
            actor_type: "swarm".to_owned(),
            actor_id: Some(swarm_id.to_owned()),
            run_id: Some(swarm_id.to_owned()),
            domain: PermissionDomain::Agents,
            action: "swarm_task".to_owned(),
            resource: format!("swarm:{swarm_id}/task:{}", task.id),
            payload_summary: serde_json::json!({
                "goal": swarm.goal,
                "task_title": task.title,
            }),
            tainted: false,
            ttl_seconds: Some(3600),
        })?;
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE swarm_tasks SET approval_id = ?1 WHERE id = ?2",
            params![created.id, task.id],
        )?;
        Ok(false)
    }

    fn set_swarm_status(&self, swarm_id: &str, status: &str, err: Option<&str>) {
        if let Ok(conn) = self.db.lock() {
            let _ = conn.execute(
                "UPDATE swarms SET status = ?1, error_message = COALESCE(?2, error_message) WHERE id = ?3",
                params![status, err, swarm_id],
            );
        }
        self.publish_swarm_event(swarm_id, status);
    }

    fn update_task_status(
        &self,
        task_id: &str,
        status: &str,
        output: Option<&str>,
        error: Option<&str>,
    ) {
        if let Ok(conn) = self.db.lock() {
            let _ = conn.execute(
                "UPDATE swarm_tasks SET status = ?1, output_text = COALESCE(?2, output_text), error_message = ?3, ended_at = ?4 WHERE id = ?5",
                params![status, output, error, Utc::now().to_rfc3339(), task_id],
            );
        }
    }

    fn publish_swarm_event(&self, swarm_id: &str, status: &str) {
        self.events.publish(DomainEvent::Custom {
            topic: "swarm_updated".to_owned(),
            data: serde_json::json!({ "swarm_id": swarm_id, "status": status }),
        });
    }
}

fn map_swarm_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SwarmRecord> {
    Ok(SwarmRecord {
        id: r.get(0)?,
        project_id: r.get(1)?,
        conversation_id: r.get(2)?,
        room_id: r.get(3)?,
        goal: r.get(4)?,
        selection_mode: r.get(5)?,
        status: r.get(6)?,
        max_concurrency: r.get(7)?,
        budget_limit_usd: r.get(8)?,
        tokens_used: r.get(9)?,
        cost_usd: r.get(10)?,
        final_output: r.get(11)?,
        verification_summary: r.get(12)?,
        error_message: r.get(13)?,
        created_at: r.get(14)?,
        started_at: r.get(15)?,
        ended_at: r.get(16)?,
    })
}
