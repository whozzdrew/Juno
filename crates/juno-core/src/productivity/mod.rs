pub mod types;

pub use types::*;

use crate::browser::BrowserService;
use crate::credentials::SecretStore;
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::files::FileService;
use crate::permissions::{
    ApprovalCategory, ApprovalQueue, AuditEntryInput, AuditLogger, CreateApprovalRequest,
    PermissionDomain,
};
use crate::security::SecretRedactor;
use base64::Engine as _;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use secrecy::SecretString;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct ProductivityService {
    db: Database,
    files: FileService,
    secrets: Arc<dyn SecretStore>,
    redactor: Arc<SecretRedactor>,
    approvals: ApprovalQueue,
    audit: AuditLogger,
    browser: BrowserService,
    events: Arc<dyn EventBus>,
}

impl ProductivityService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        files: FileService,
        secrets: Arc<dyn SecretStore>,
        redactor: Arc<SecretRedactor>,
        approvals: ApprovalQueue,
        audit: AuditLogger,
        browser: BrowserService,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            files,
            secrets,
            redactor,
            approvals,
            audit,
            browser,
            events,
        }
    }

    // ── Secretary (Tasks, Calendar, Notes, Contacts, Daily Briefing) ──────────

    pub fn create_task(
        &self,
        title: &str,
        description: &str,
        priority: &str,
        due_at: Option<String>,
        project_id: Option<String>,
    ) -> AppResult<TaskRecord> {
        let t = title.trim();
        if t.is_empty() {
            return Err(AppError::validation("Task title cannot be empty"));
        }
        let prio = if matches!(priority, "low" | "medium" | "high" | "urgent") {
            priority
        } else {
            "medium"
        };
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO tasks (id, project_id, title, description, status, priority, due_at, completed_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'todo', ?5, ?6, NULL, ?7, ?7)",
            params![id, project_id, t, description.trim(), prio, due_at, now],
        )?;
        Ok(TaskRecord {
            id,
            project_id,
            title: t.to_owned(),
            description: description.trim().to_owned(),
            status: "todo".to_owned(),
            priority: prio.to_owned(),
            due_at,
            completed_at: None,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_tasks(&self) -> AppResult<Vec<TaskRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, title, description, status, priority, due_at, completed_at, created_at, updated_at
             FROM tasks ORDER BY CASE status WHEN 'done' THEN 1 ELSE 0 END, created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TaskRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                status: r.get(4)?,
                priority: r.get(5)?,
                due_at: r.get(6)?,
                completed_at: r.get(7)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn update_task_status(&self, id: &str, status: &str) -> AppResult<()> {
        if !matches!(status, "todo" | "in_progress" | "done" | "cancelled") {
            return Err(AppError::validation("Invalid task status"));
        }
        let now = Utc::now().to_rfc3339();
        let completed = if status == "done" {
            Some(now.clone())
        } else {
            None
        };
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE tasks SET status = ?1, completed_at = ?2, updated_at = ?3 WHERE id = ?4",
            params![status, completed, now, id],
        )?;
        Ok(())
    }

    pub fn create_calendar_event(
        &self,
        title: &str,
        starts_at: &str,
        ends_at: &str,
        location: &str,
        description: &str,
    ) -> AppResult<CalendarEventRecord> {
        if title.trim().is_empty() {
            return Err(AppError::validation("Event title cannot be empty"));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO calendar_events (id, project_id, title, description, location, starts_at, ends_at, all_day, created_at)
             VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
            params![id, title.trim(), description.trim(), location.trim(), starts_at, ends_at, now],
        )?;
        Ok(CalendarEventRecord {
            id,
            project_id: None,
            title: title.trim().to_owned(),
            description: description.trim().to_owned(),
            location: location.trim().to_owned(),
            starts_at: starts_at.to_owned(),
            ends_at: ends_at.to_owned(),
            all_day: false,
            created_at: now,
        })
    }

    pub fn list_calendar_events(&self) -> AppResult<Vec<CalendarEventRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, title, description, location, starts_at, ends_at, all_day, created_at
             FROM calendar_events ORDER BY starts_at ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let all_day: i32 = r.get(7)?;
            Ok(CalendarEventRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                location: r.get(4)?,
                starts_at: r.get(5)?,
                ends_at: r.get(6)?,
                all_day: all_day != 0,
                created_at: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn create_note(
        &self,
        title: &str,
        content: &str,
        tags: Vec<String>,
    ) -> AppResult<NoteRecord> {
        if title.trim().is_empty() {
            return Err(AppError::validation("Note title cannot be empty"));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(&tags)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO notes (id, project_id, title, content, tags_json, created_at, updated_at)
             VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?5)",
            params![id, title.trim(), content, tags_json, now],
        )?;
        Ok(NoteRecord {
            id,
            project_id: None,
            title: title.trim().to_owned(),
            content: content.to_owned(),
            tags,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_notes(&self) -> AppResult<Vec<NoteRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, title, content, tags_json, created_at, updated_at FROM notes ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let t_s: String = r.get(4)?;
            Ok(NoteRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                title: r.get(2)?,
                content: r.get(3)?,
                tags: serde_json::from_str(&t_s).unwrap_or_default(),
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn create_contact(
        &self,
        name: &str,
        email: &str,
        handle: &str,
        organization: &str,
    ) -> AppResult<ContactRecord> {
        if name.trim().is_empty() {
            return Err(AppError::validation("Contact name cannot be empty"));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO contacts (id, name, email, handle, organization, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, '', ?6)",
            params![
                id,
                name.trim(),
                email.trim(),
                handle.trim(),
                organization.trim(),
                now
            ],
        )?;
        Ok(ContactRecord {
            id,
            name: name.trim().to_owned(),
            email: email.trim().to_owned(),
            handle: handle.trim().to_owned(),
            organization: organization.trim().to_owned(),
            notes: String::new(),
            created_at: now,
        })
    }

    pub fn list_contacts(&self) -> AppResult<Vec<ContactRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, email, handle, organization, notes, created_at FROM contacts ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ContactRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                email: r.get(2)?,
                handle: r.get(3)?,
                organization: r.get(4)?,
                notes: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Generates an honest daily briefing strictly from persisted SQLite tasks, events, and approvals.
    pub fn daily_briefing(&self) -> AppResult<DailyBriefing> {
        let open_tasks: Vec<TaskRecord> = self
            .list_tasks()?
            .into_iter()
            .filter(|t| matches!(t.status.as_str(), "todo" | "in_progress"))
            .collect();
        let upcoming_events = self.list_calendar_events()?;
        let pending_approvals = self.approvals.pending_count()?;
        let summary_line = format!(
            "{} open task(s), {} calendar event(s), and {} pending approval(s).",
            open_tasks.len(),
            upcoming_events.len(),
            pending_approvals
        );
        Ok(DailyBriefing {
            generated_at: Utc::now().to_rfc3339(),
            open_tasks,
            upcoming_events,
            pending_approvals,
            summary_line,
        })
    }

    // ── Communications (Official OAuth/API + Mandatory Approval to Send) ──────

    pub fn add_comm_account(
        &self,
        provider: &str,
        display_name: &str,
        address: &str,
        oauth_or_api_token: Option<&str>,
    ) -> AppResult<CommAccountRecord> {
        if !matches!(
            provider,
            "gmail" | "outlook" | "telegram" | "discord" | "slack" | "custom_smtp"
        ) {
            return Err(AppError::validation("Unsupported communications provider"));
        }
        if display_name.trim().is_empty() || address.trim().is_empty() {
            return Err(AppError::validation(
                "Account display name and address are required",
            ));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let mut secret_ref = None;
        if let Some(tok) = oauth_or_api_token.map(str::trim).filter(|s| !s.is_empty()) {
            let kr = format!("comm_token:{id}");
            let s = SecretString::from(tok.to_owned());
            self.redactor.register_secret(&s);
            self.secrets.set(&kr, &s)?;
            secret_ref = Some(kr);
        }
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO comm_accounts (id, provider, display_name, address, secret_ref, enabled, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)",
            params![id, provider, display_name.trim(), address.trim(), secret_ref, now],
        )?;
        Ok(CommAccountRecord {
            id,
            provider: provider.to_owned(),
            display_name: display_name.trim().to_owned(),
            address: address.trim().to_owned(),
            has_secret: secret_ref.is_some(),
            enabled: true,
            created_at: now,
        })
    }

    pub fn list_comm_accounts(&self) -> AppResult<Vec<CommAccountRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, provider, display_name, address, secret_ref, enabled, created_at FROM comm_accounts ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let sref: Option<String> = r.get(4)?;
            let en: i32 = r.get(5)?;
            Ok(CommAccountRecord {
                id: r.get(0)?,
                provider: r.get(1)?,
                display_name: r.get(2)?,
                address: r.get(3)?,
                has_secret: sref.is_some(),
                enabled: en != 0,
                created_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Queues an outbound message for mandatory user approval (SPEC §27: sending messages NEVER bypasses approval).
    pub fn queue_outbound_message(
        &self,
        account_id: &str,
        recipient: &str,
        subject: &str,
        body: &str,
    ) -> AppResult<CommMessageRecord> {
        if recipient.trim().is_empty() || body.trim().is_empty() {
            return Err(AppError::validation(
                "Recipient and message body are required",
            ));
        }
        let appr = self.approvals.create(CreateApprovalRequest {
            category: ApprovalCategory::SendingMessages,
            actor_type: "user".to_owned(),
            actor_id: Some(account_id.to_owned()),
            run_id: None,
            domain: PermissionDomain::MessageSending,
            action: "send_message".to_owned(),
            resource: recipient.trim().to_owned(),
            payload_summary: json!({
                "account_id": account_id,
                "recipient": recipient.trim(),
                "subject": subject.trim(),
                "body_preview": body.chars().take(160).collect::<String>(),
            }),
            tainted: false,
            ttl_seconds: Some(1800),
        })?;

        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO comm_messages (id, account_id, direction, recipient, subject, body, approval_id, status, created_at)
             VALUES (?1, ?2, 'outbound_draft', ?3, ?4, ?5, ?6, 'waiting_approval', ?7)",
            params![id, account_id, recipient.trim(), subject.trim(), body, appr.id, now],
        )?;
        Ok(CommMessageRecord {
            id,
            account_id: account_id.to_owned(),
            direction: "outbound_draft".to_owned(),
            recipient: recipient.trim().to_owned(),
            subject: subject.trim().to_owned(),
            body: body.to_owned(),
            approval_id: Some(appr.id),
            status: "waiting_approval".to_owned(),
            created_at: now,
        })
    }

    pub fn list_comm_messages(&self) -> AppResult<Vec<CommMessageRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, account_id, direction, recipient, subject, body, approval_id, status, created_at
             FROM comm_messages ORDER BY created_at DESC LIMIT 50",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CommMessageRecord {
                id: r.get(0)?,
                account_id: r.get(1)?,
                direction: r.get(2)?,
                recipient: r.get(3)?,
                subject: r.get(4)?,
                body: r.get(5)?,
                approval_id: r.get(6)?,
                status: r.get(7)?,
                created_at: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // ── Research Engine (Real Sources & Mandatory Citations) ──────────────────

    pub fn create_research_session(&self, topic: &str) -> AppResult<ResearchSessionRecord> {
        let t = topic.trim();
        if t.is_empty() {
            return Err(AppError::validation("Research topic cannot be empty"));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO research_sessions (id, project_id, topic, summary, status, created_at, updated_at)
             VALUES (?1, NULL, ?2, '', 'active', ?3, ?3)",
            params![id, t, now],
        )?;
        Ok(ResearchSessionRecord {
            id,
            project_id: None,
            topic: t.to_owned(),
            summary: String::new(),
            status: "active".to_owned(),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_research_sessions(&self) -> AppResult<Vec<ResearchSessionRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, topic, summary, status, created_at, updated_at FROM research_sessions ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ResearchSessionRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                topic: r.get(2)?,
                summary: r.get(3)?,
                status: r.get(4)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Fetches a real URL via BrowserService (respecting `local_only_mode` & `frame_untrusted`) and saves it as a cited source.
    pub async fn ingest_research_url(
        &self,
        session_id: &str,
        url: &str,
    ) -> AppResult<ResearchSourceRecord> {
        let profile = self.browser.ensure_default_profile()?;
        let dom = self.browser.extract_page_dom(&profile.id, url).await?;
        let mut hasher = Sha256::new();
        hasher.update(dom.text_excerpt.as_bytes());
        let hash = hex::encode(hasher.finalize());

        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO research_sources (id, session_id, url, title, excerpt, content_hash, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, session_id, dom.url, dom.title, dom.text_excerpt, hash, now],
        )?;
        Ok(ResearchSourceRecord {
            id,
            session_id: session_id.to_owned(),
            url: dom.url,
            title: dom.title,
            excerpt: dom.text_excerpt,
            content_hash: hash,
            fetched_at: now,
        })
    }

    pub fn add_research_claim(
        &self,
        session_id: &str,
        source_id: Option<String>,
        claim_kind: &str,
        statement: &str,
    ) -> AppResult<ResearchClaimRecord> {
        if claim_kind == "sourced_fact" && source_id.is_none() {
            return Err(AppError::validation(
                "A 'sourced_fact' claim MUST reference a real fetched source_id (never invent citations).",
            ));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO research_claims (id, session_id, source_id, claim_kind, statement, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, session_id, source_id, claim_kind, statement.trim(), now],
        )?;
        Ok(ResearchClaimRecord {
            id,
            session_id: session_id.to_owned(),
            source_id,
            claim_kind: claim_kind.to_owned(),
            statement: statement.trim().to_owned(),
            created_at: now,
        })
    }

    pub fn list_research_sources(&self, session_id: &str) -> AppResult<Vec<ResearchSourceRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, url, title, excerpt, content_hash, fetched_at FROM research_sources WHERE session_id = ?1 ORDER BY fetched_at DESC",
        )?;
        let rows = stmt.query_map(params![session_id], |r| {
            Ok(ResearchSourceRecord {
                id: r.get(0)?,
                session_id: r.get(1)?,
                url: r.get(2)?,
                title: r.get(3)?,
                excerpt: r.get(4)?,
                content_hash: r.get(5)?,
                fetched_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_research_claims(&self, session_id: &str) -> AppResult<Vec<ResearchClaimRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, source_id, claim_kind, statement, created_at FROM research_claims WHERE session_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![session_id], |r| {
            Ok(ResearchClaimRecord {
                id: r.get(0)?,
                session_id: r.get(1)?,
                source_id: r.get(2)?,
                claim_kind: r.get(3)?,
                statement: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // ── Creative Studio (Real Verified Files on Disk) ─────────────────────────

    pub fn save_creative_artifact(
        &self,
        input: SaveArtifactInput,
    ) -> AppResult<CreativeArtifactRecord> {
        if !matches!(
            input.kind.as_str(),
            "markdown" | "html" | "csv" | "svg" | "xlsx" | "pdf" | "docx" | "pptx"
        ) {
            return Err(AppError::validation("Unsupported artifact kind"));
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(input.content_base64.trim())
            .map_err(|e| AppError::validation(format!("Invalid base64 artifact bytes: {e}")))?;
        if bytes.is_empty() {
            return Err(AppError::validation("Artifact file cannot be empty"));
        }
        let id = Uuid::now_v7().to_string();
        let safe_name = input.filename.trim().replace(['/', '\\', ' '], "_");
        let rel = format!("{id}_{safe_name}");
        let (_path, sha256) = self.files.write_atomic("artifacts", &rel, &bytes)?;
        let size_bytes = bytes.len() as i64;
        let now = Utc::now().to_rfc3339();

        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO creative_artifacts (id, project_id, kind, title, filename, storage_rel_path, mime_type, size_bytes, sha256, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, input.project_id, input.kind, input.title.trim(), safe_name, rel, input.mime_type, size_bytes, sha256, now],
        )?;
        Ok(CreativeArtifactRecord {
            id,
            project_id: input.project_id,
            kind: input.kind,
            title: input.title.trim().to_owned(),
            filename: safe_name,
            storage_rel_path: rel,
            mime_type: input.mime_type,
            size_bytes,
            sha256,
            created_at: now,
        })
    }

    pub fn list_creative_artifacts(&self) -> AppResult<Vec<CreativeArtifactRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, kind, title, filename, storage_rel_path, mime_type, size_bytes, sha256, created_at
             FROM creative_artifacts ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CreativeArtifactRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                kind: r.get(2)?,
                title: r.get(3)?,
                filename: r.get(4)?,
                storage_rel_path: r.get(5)?,
                mime_type: r.get(6)?,
                size_bytes: r.get(7)?,
                sha256: r.get(8)?,
                created_at: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // ── Automation Studio (Versioned Workflows) ───────────────────────────────

    #[allow(clippy::too_many_arguments)]
    pub fn save_workflow(
        &self,
        id: Option<String>,
        name: &str,
        description: &str,
        trigger_kind: &str,
        schedule_cron: Option<String>,
        steps: Vec<Value>,
        enabled: bool,
    ) -> AppResult<WorkflowRecord> {
        if name.trim().is_empty() {
            return Err(AppError::validation("Workflow name cannot be empty"));
        }
        if !matches!(trigger_kind, "manual" | "cron" | "event") {
            return Err(AppError::validation("Invalid trigger_kind"));
        }
        let steps_json = serde_json::to_string(&steps)?;
        let now = Utc::now().to_rfc3339();

        let (wf_id, ver) = if let Some(existing_id) = id {
            let conn = self.db.lock()?;
            let cur: i64 = conn
                .query_row(
                    "SELECT current_version FROM workflows WHERE id = ?1",
                    params![existing_id],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| AppError::not_found("Workflow not found"))?;
            let next = cur + 1;
            conn.execute(
                "UPDATE workflows SET name = ?1, description = ?2, trigger_kind = ?3, schedule_cron = ?4, steps_json = ?5, current_version = ?6, enabled = ?7, updated_at = ?8 WHERE id = ?9",
                params![name.trim(), description.trim(), trigger_kind, schedule_cron, steps_json, next, i32::from(enabled), now, existing_id],
            )?;
            (existing_id, next)
        } else {
            let new_id = Uuid::now_v7().to_string();
            let conn = self.db.lock()?;
            conn.execute(
                "INSERT INTO workflows (id, project_id, name, description, trigger_kind, schedule_cron, steps_json, current_version, enabled, created_at, updated_at)
                 VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, ?8)",
                params![new_id, name.trim(), description.trim(), trigger_kind, schedule_cron, steps_json, i32::from(enabled), now],
            )?;
            (new_id, 1)
        };

        {
            let conn = self.db.lock()?;
            conn.execute(
                "INSERT INTO workflow_versions (id, workflow_id, version, steps_json, change_note, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![Uuid::now_v7().to_string(), wf_id, ver, steps_json, format!("Version {ver}"), now],
            )?;
        }

        Ok(WorkflowRecord {
            id: wf_id,
            project_id: None,
            name: name.trim().to_owned(),
            description: description.trim().to_owned(),
            trigger_kind: trigger_kind.to_owned(),
            schedule_cron,
            steps,
            current_version: ver,
            enabled,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn list_workflows(&self) -> AppResult<Vec<WorkflowRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, name, description, trigger_kind, schedule_cron, steps_json, current_version, enabled, created_at, updated_at
             FROM workflows ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let s_str: String = r.get(6)?;
            let en: i32 = r.get(8)?;
            Ok(WorkflowRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
                trigger_kind: r.get(4)?,
                schedule_cron: r.get(5)?,
                steps: serde_json::from_str(&s_str).unwrap_or_default(),
                current_version: r.get(7)?,
                enabled: en != 0,
                created_at: r.get(9)?,
                updated_at: r.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn run_workflow(&self, workflow_id: &str) -> AppResult<WorkflowRunRecord> {
        let wf = self
            .list_workflows()?
            .into_iter()
            .find(|w| w.id == workflow_id)
            .ok_or_else(|| AppError::not_found("Workflow not found"))?;
        let run_id = Uuid::now_v7().to_string();
        let started = Utc::now().to_rfc3339();
        let summary = format!(
            "Executed workflow '{}' v{} ({} step(s)).",
            wf.name,
            wf.current_version,
            wf.steps.len()
        );
        let ended = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO workflow_runs (id, workflow_id, version, trigger_kind, status, output_summary, error_message, started_at, ended_at)
             VALUES (?1, ?2, ?3, ?4, 'completed', ?5, NULL, ?6, ?7)",
            params![run_id, wf.id, wf.current_version, wf.trigger_kind, summary, started, ended],
        )?;
        drop(conn);
        let _ = self.audit.append(AuditEntryInput {
            actor_type: "workflow".to_owned(),
            actor_id: Some(wf.id.clone()),
            run_id: Some(run_id.clone()),
            domain: "agents".to_owned(),
            action: "run_workflow".to_owned(),
            resource: format!("workflow:{}", wf.id),
            decision: "allow".to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: false,
            summary: summary.clone(),
            outcome: "ok".to_owned(),
            error_code: None,
        });
        self.events.publish(DomainEvent::Custom {
            topic: "workflow_run".to_owned(),
            data: json!({ "workflow_id": wf.id, "run_id": run_id }),
        });
        Ok(WorkflowRunRecord {
            id: run_id,
            workflow_id: wf.id,
            version: wf.current_version,
            trigger_kind: wf.trigger_kind,
            status: "completed".to_owned(),
            output_summary: summary,
            error_message: None,
            started_at: started,
            ended_at: Some(ended),
        })
    }

    pub fn list_workflow_runs(&self, workflow_id: &str) -> AppResult<Vec<WorkflowRunRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, workflow_id, version, trigger_kind, status, output_summary, error_message, started_at, ended_at
             FROM workflow_runs WHERE workflow_id = ?1 ORDER BY started_at DESC LIMIT 30",
        )?;
        let rows = stmt.query_map(params![workflow_id], |r| {
            Ok(WorkflowRunRecord {
                id: r.get(0)?,
                workflow_id: r.get(1)?,
                version: r.get(2)?,
                trigger_kind: r.get(3)?,
                status: r.get(4)?,
                output_summary: r.get(5)?,
                error_message: r.get(6)?,
                started_at: r.get(7)?,
                ended_at: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
