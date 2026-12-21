pub mod types;

pub use types::*;

use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::files::FileService;
use crate::permissions::{
    ApprovalCategory, ApprovalQueue, AuditEntryInput, AuditLogger, CreateApprovalRequest,
    PermissionCheckRequest, PermissionDomain, PermissionManager, PermissionOutcome,
};
use crate::run_control::RunControlRegistry;
use crate::security::SecretRedactor;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

const COMPUTER_SETTINGS_KEY: &str = "computer_control";

/// Pure-Rust computer control coordinator enforcing:
/// - Strict `PermissionDomain::Computer` isolation (never shares `browser` permission)
/// - `ApprovalQueue` gate for sensitive or input-synthesizing steps
/// - `RunControlRegistry` pause, resume, stop, and instant user takeover
/// - Secret-redacted action timeline & hash-chained `AuditLogger` entries
#[derive(Clone)]
pub struct ComputerService {
    db: Database,
    files: FileService,
    permissions: PermissionManager,
    approvals: ApprovalQueue,
    audit: AuditLogger,
    redactor: Arc<SecretRedactor>,
    controls: Arc<RunControlRegistry>,
    events: Arc<dyn EventBus>,
}

impl ComputerService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        files: FileService,
        permissions: PermissionManager,
        approvals: ApprovalQueue,
        audit: AuditLogger,
        redactor: Arc<SecretRedactor>,
        controls: Arc<RunControlRegistry>,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            files,
            permissions,
            approvals,
            audit,
            redactor,
            controls,
            events,
        }
    }

    pub fn load_settings(&self) -> AppResult<ComputerSettings> {
        let conn = self.db.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                params![COMPUTER_SETTINGS_KEY],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    pub fn save_settings(&self, input: &ComputerSettings) -> AppResult<ComputerSettings> {
        if input.capture_retention_hours > 24 * 30 {
            return Err(AppError::validation(
                "Capture retention cannot exceed 720 hours (30 days).",
            ));
        }
        if input.max_action_retries > 5 {
            return Err(AppError::validation(
                "Max action retries must be between 0 and 5.",
            ));
        }
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(input)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![COMPUTER_SETTINGS_KEY, json, now],
        )?;
        Ok(input.clone())
    }

    /// Evaluates strictly the `computer` permission domain (never `browser`).
    pub fn check_computer_permission(
        &self,
        action: &str,
        resource: &str,
        agent_id: Option<String>,
    ) -> PermissionOutcome {
        self.permissions.check(&PermissionCheckRequest {
            domain: "computer".to_owned(),
            action: action.to_owned(),
            resource: resource.to_owned(),
            project_id: None,
            agent_id,
            tainted: false,
        })
    }

    pub fn start_session(
        &self,
        objective: &str,
        display_id: Option<String>,
        project_id: Option<String>,
        agent_id: Option<String>,
    ) -> AppResult<ComputerSessionRecord> {
        let obj = objective.trim();
        if obj.is_empty() {
            return Err(AppError::validation("Session objective cannot be empty."));
        }
        let outcome = self.check_computer_permission("session", "desktop", agent_id.clone());
        if matches!(outcome, PermissionOutcome::Deny { .. }) {
            return Err(AppError::permission_denied(
                "Computer Control is denied by permission policy. Allow it in Settings → Security.",
            ));
        }

        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let _ = self.controls.register(&id, "computer_session");

        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO computer_sessions (id, project_id, agent_id, status, active_display_id, active_app, objective, started_at, ended_at, error_message)
             VALUES (?1, ?2, ?3, 'active', ?4, NULL, ?5, ?6, NULL, NULL)",
            params![id, project_id, agent_id, display_id, obj, now],
        )?;
        drop(conn);

        let _ = self.audit.append(AuditEntryInput {
            actor_type: if agent_id.is_some() {
                "agent".to_owned()
            } else {
                "user".to_owned()
            },
            actor_id: agent_id.clone(),
            run_id: Some(id.clone()),
            domain: "computer".to_owned(),
            action: "start_session".to_owned(),
            resource: display_id
                .clone()
                .unwrap_or_else(|| "main_display".to_owned()),
            decision: "allow".to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: false,
            summary: format!("Started computer control session: {obj}"),
            outcome: "ok".to_owned(),
            error_code: None,
        });

        self.events.publish(DomainEvent::Custom {
            topic: "computer_session".to_owned(),
            data: json!({ "session_id": id, "status": "active" }),
        });

        Ok(ComputerSessionRecord {
            id,
            project_id,
            agent_id,
            status: "active".to_owned(),
            active_display_id: display_id,
            active_app: None,
            objective: obj.to_owned(),
            started_at: now,
            ended_at: None,
            error_message: None,
        })
    }

    pub fn update_session_status(
        &self,
        session_id: &str,
        status: &str,
        error: Option<&str>,
    ) -> AppResult<ComputerSessionRecord> {
        match status {
            "paused" => {
                self.controls.pause(session_id);
            }
            "active" => {
                self.controls.resume(session_id);
            }
            "taken_over" => {
                self.controls.takeover(session_id);
                self.controls.cancel(session_id);
                self.controls.remove(session_id);
            }
            "stopped" | "completed" | "failed" => {
                self.controls.cancel(session_id);
                self.controls.remove(session_id);
            }
            other => {
                return Err(AppError::validation(format!(
                    "Invalid computer session status '{other}'"
                )));
            }
        }
        let ended = if matches!(status, "taken_over" | "stopped" | "completed" | "failed") {
            Some(Utc::now().to_rfc3339())
        } else {
            None
        };
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE computer_sessions SET status = ?1, ended_at = COALESCE(?2, ended_at), error_message = COALESCE(?3, error_message) WHERE id = ?4",
            params![status, ended, error, session_id],
        )?;
        drop(conn);

        self.events.publish(DomainEvent::Custom {
            topic: "computer_session".to_owned(),
            data: json!({ "session_id": session_id, "status": status }),
        });
        self.get_session(session_id)?.ok_or_else(|| {
            AppError::not_found(format!("Computer session '{session_id}' not found"))
        })
    }

    pub fn panic_stop_all(&self) -> AppResult<usize> {
        let active_ids: Vec<String> = {
            let conn = self.db.lock()?;
            let mut stmt = conn
                .prepare("SELECT id FROM computer_sessions WHERE status IN ('active', 'paused')")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            out
        };
        let count = active_ids.len();
        for id in active_ids {
            let _ = self.update_session_status(&id, "taken_over", Some("Panic takeover triggered"));
        }
        Ok(count)
    }

    pub fn list_sessions(&self, limit: u32) -> AppResult<Vec<ComputerSessionRecord>> {
        let clamped = limit.clamp(1, 100) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, agent_id, status, active_display_id, active_app, objective, started_at, ended_at, error_message
             FROM computer_sessions ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![clamped], map_session_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_session(&self, id: &str) -> AppResult<Option<ComputerSessionRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, project_id, agent_id, status, active_display_id, active_app, objective, started_at, ended_at, error_message
             FROM computer_sessions WHERE id = ?1",
            params![id],
            map_session_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn is_session_runnable(&self, session_id: &str) -> AppResult<bool> {
        let s = self.get_session(session_id)?.ok_or_else(|| {
            AppError::not_found(format!("Computer session '{session_id}' not found"))
        })?;
        if s.status != "active" {
            return Ok(false);
        }
        if let Some(h) = self.controls.get(session_id)
            && (h.is_cancelled() || h.is_taken_over() || h.is_paused())
        {
            return Ok(false);
        }
        Ok(true)
    }

    /// Checks whether an action requires user approval before executing.
    pub fn require_approval_if_needed(
        &self,
        input: &ComputerActionInput,
    ) -> AppResult<Option<String>> {
        let settings = self.load_settings()?;
        let is_mutating_input = matches!(
            input.action_type.as_str(),
            "click"
                | "double_click"
                | "right_click"
                | "drag"
                | "type_text"
                | "press_hotkey"
                | "launch_app"
                | "clipboard_write"
        );
        let needs_approval = input.sensitive.unwrap_or(false)
            || (settings.require_approval_for_input && is_mutating_input);
        if !needs_approval {
            return Ok(None);
        }

        let outcome = self.check_computer_permission(
            &input.action_type,
            input.target_app.as_deref().unwrap_or("desktop"),
            None,
        );
        if matches!(outcome, PermissionOutcome::Allow { .. }) && !input.sensitive.unwrap_or(false) {
            return Ok(None);
        }
        if matches!(outcome, PermissionOutcome::Deny { .. }) {
            return Err(AppError::permission_denied(format!(
                "Computer action '{}' is denied by permission policy.",
                input.action_type
            )));
        }

        let created = self.approvals.create(CreateApprovalRequest {
            category: ApprovalCategory::IrreversibleOps,
            actor_type: "system".to_owned(),
            actor_id: Some(input.session_id.clone()),
            run_id: Some(input.session_id.clone()),
            domain: PermissionDomain::Computer,
            action: input.action_type.clone(),
            resource: input
                .target_app
                .clone()
                .unwrap_or_else(|| "desktop".to_owned()),
            payload_summary: json!({
                "action_type": input.action_type,
                "target_label": input.target_label,
                "x": input.x,
                "y": input.y,
            }),
            tainted: false,
            ttl_seconds: Some(600),
        })?;
        Ok(Some(created.id))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_action(
        &self,
        input: &ComputerActionInput,
        status: &str,
        verification_status: &str,
        screenshot_rel_path: Option<String>,
        approval_id: Option<String>,
        error_message: Option<String>,
        duration_ms: i64,
    ) -> AppResult<ComputerActionRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let redacted_text = input.text.as_deref().map(|t| self.redactor.redact(t));
        let payload = json!({
            "text": redacted_text,
            "hotkey": input.hotkey,
        });
        let payload_str = serde_json::to_string(&payload)?;

        let conn = self.db.lock()?;
        let next_seq: i64 = conn.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM computer_actions WHERE session_id = ?1",
            params![input.session_id],
            |r| r.get(0),
        )?;
        conn.execute(
            "INSERT INTO computer_actions (
                id, session_id, seq, action_type, target_app, target_label, x, y, x2, y2,
                payload_redacted_json, screenshot_rel_path, verification_status, approval_id,
                status, error_message, duration_ms, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                id,
                input.session_id,
                next_seq,
                input.action_type,
                input.target_app,
                input.target_label,
                input.x,
                input.y,
                input.x2,
                input.y2,
                payload_str,
                screenshot_rel_path,
                verification_status,
                approval_id,
                status,
                error_message,
                duration_ms,
                now,
            ],
        )?;
        drop(conn);

        let _ = self.audit.append(AuditEntryInput {
            actor_type: "system".to_owned(),
            actor_id: Some(input.session_id.clone()),
            run_id: Some(input.session_id.clone()),
            domain: "computer".to_owned(),
            action: input.action_type.clone(),
            resource: input
                .target_app
                .clone()
                .unwrap_or_else(|| "desktop".to_owned()),
            decision: if approval_id.is_some() {
                "require_approval".to_owned()
            } else {
                "allow".to_owned()
            },
            approval_id: approval_id.clone(),
            rule_id: None,
            tainted: false,
            summary: format!("Computer action '{}' ({status})", input.action_type),
            outcome: if status == "completed" {
                "ok".to_owned()
            } else {
                status.to_owned()
            },
            error_code: None,
        });

        Ok(ComputerActionRecord {
            id,
            session_id: input.session_id.clone(),
            seq: next_seq,
            action_type: input.action_type.clone(),
            target_app: input.target_app.clone(),
            target_label: input.target_label.clone(),
            x: input.x,
            y: input.y,
            x2: input.x2,
            y2: input.y2,
            payload_redacted_json: payload,
            screenshot_rel_path,
            verification_status: verification_status.to_owned(),
            approval_id,
            status: status.to_owned(),
            error_message,
            duration_ms: Some(duration_ms),
            created_at: now,
        })
    }

    pub fn list_actions(&self, session_id: &str) -> AppResult<Vec<ComputerActionRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, seq, action_type, target_app, target_label, x, y, x2, y2,
                    payload_redacted_json, screenshot_rel_path, verification_status, approval_id,
                    status, error_message, duration_ms, created_at
             FROM computer_actions WHERE session_id = ?1 ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map(params![session_id], |r| {
            let p_str: String = r.get(10)?;
            Ok(ComputerActionRecord {
                id: r.get(0)?,
                session_id: r.get(1)?,
                seq: r.get(2)?,
                action_type: r.get(3)?,
                target_app: r.get(4)?,
                target_label: r.get(5)?,
                x: r.get(6)?,
                y: r.get(7)?,
                x2: r.get(8)?,
                y2: r.get(9)?,
                payload_redacted_json: serde_json::from_str(&p_str).unwrap_or(json!({})),
                screenshot_rel_path: r.get(11)?,
                verification_status: r.get(12)?,
                approval_id: r.get(13)?,
                status: r.get(14)?,
                error_message: r.get(15)?,
                duration_ms: r.get(16)?,
                created_at: r.get(17)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_capture_png(&self, bytes: &[u8]) -> AppResult<String> {
        let filename = format!("cap_{}.png", Uuid::now_v7());
        self.files.write_atomic("captures", &filename, bytes)?;
        Ok(filename)
    }

    pub fn captures_dir(&self) -> std::path::PathBuf {
        self.files.subdir("captures")
    }
}

fn map_session_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ComputerSessionRecord> {
    Ok(ComputerSessionRecord {
        id: r.get(0)?,
        project_id: r.get(1)?,
        agent_id: r.get(2)?,
        status: r.get(3)?,
        active_display_id: r.get(4)?,
        active_app: r.get(5)?,
        objective: r.get(6)?,
        started_at: r.get(7)?,
        ended_at: r.get(8)?,
        error_message: r.get(9)?,
    })
}
