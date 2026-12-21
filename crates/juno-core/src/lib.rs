pub mod agents;
pub mod analytics;
pub mod browser;
pub mod chains;
pub mod chat;
pub mod computer;
pub mod credentials;
pub mod db;
pub mod ecosystem;
pub mod error;
pub mod events;
pub mod files;
pub mod jobs;
pub mod local_api;
pub mod memory;
pub mod notifications;
pub mod permissions;
pub mod platform;
pub mod productivity;
pub mod projects;
pub mod providers;
pub mod recovery;
pub mod router;
pub mod run_control;
pub mod search;
pub mod security;
pub mod settings;
pub mod swarms;
pub mod voice;

use crate::agents::AgentService;
use crate::analytics::AnalyticsService;
use crate::browser::BrowserService;
use crate::chains::ChainService;
use crate::chat::ChatService;
use crate::computer::ComputerService;
use crate::credentials::SecretStore;
use crate::db::{Database, DbStatus};
use crate::ecosystem::EcosystemService;
use crate::error::AppResult;
use crate::events::{BroadcastEventBus, EventBus};
use crate::files::FileService;
use crate::jobs::BackgroundJobRunner;
use crate::memory::MemoryService;
use crate::notifications::NotificationService;
use crate::permissions::{ApprovalQueue, AuditLogger, PermissionManager};
use crate::productivity::ProductivityService;
use crate::projects::ProjectService;
use crate::providers::ProviderManager;
use crate::recovery::RecoveryReport;
use crate::router::ModelRouter;
use crate::run_control::RunControlRegistry;
use crate::search::SearchService;
use crate::security::SecretRedactor;
use crate::settings::SettingsService;
use crate::swarms::SwarmService;
use crate::voice::VoiceEngine;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct CoreConfig {
    pub app_data_dir: PathBuf,
    pub db_filename: String,
}

impl CoreConfig {
    pub fn new(app_data_dir: impl Into<PathBuf>) -> Self {
        Self {
            app_data_dir: app_data_dir.into(),
            db_filename: "juno.db".to_owned(),
        }
    }
}

/// Real live operational counts rendered in Home, Sidebar badges, Status Bar, and Tray.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellOverview {
    pub display_name: String,
    pub pending_approvals: u64,
    pub unread_notifications: u64,
    pub active_jobs: u64,
    pub audit_entries: u64,
    pub providers_configured: u64,
    pub memory_items_count: u64,
    pub projects_count: u64,
    pub db_status: DbStatus,
    pub keychain_available: bool,
    pub keychain_backend: String,
}

/// Unified pure-Rust core service container shared by Tauri commands, tray, and tests.
pub struct JunoCore {
    pub files: FileService,
    pub db: Database,
    pub events: Arc<dyn EventBus>,
    pub redactor: Arc<SecretRedactor>,
    pub secrets: Arc<dyn SecretStore>,
    pub controls: Arc<RunControlRegistry>,
    pub audit: AuditLogger,
    pub permissions: PermissionManager,
    pub approvals: ApprovalQueue,
    pub settings: SettingsService,
    pub notifications: NotificationService,
    pub jobs: BackgroundJobRunner,
    pub analytics: AnalyticsService,
    pub search: SearchService,
    pub providers: ProviderManager,
    pub router: ModelRouter,
    pub projects: ProjectService,
    pub memory: MemoryService,
    pub chat: ChatService,
    pub voice: VoiceEngine,
    pub agents: AgentService,
    pub swarms: SwarmService,
    pub chains: ChainService,
    pub computer: ComputerService,
    pub browser: BrowserService,
    pub ecosystem: EcosystemService,
    pub productivity: ProductivityService,
    pub recovery: RecoveryReport,
}

impl JunoCore {
    pub fn boot(config: CoreConfig, secrets: Arc<dyn SecretStore>) -> AppResult<Self> {
        Self::boot_with_redactor(config, secrets, Arc::new(SecretRedactor::new()))
    }

    pub fn boot_with_redactor(
        config: CoreConfig,
        secrets: Arc<dyn SecretStore>,
        redactor: Arc<SecretRedactor>,
    ) -> AppResult<Self> {
        let files = FileService::new(&config.app_data_dir)?;
        let db_path = files.root().join(&config.db_filename);
        let backups_dir = files.subdir("backups");
        let db = Database::open(&db_path, backups_dir)?;

        let events: Arc<dyn EventBus> = Arc::new(BroadcastEventBus::default());
        let controls = Arc::new(RunControlRegistry::new());
        let audit = AuditLogger::new(db.clone(), redactor.clone(), events.clone());
        let permissions = PermissionManager::new(db.clone(), audit.clone(), events.clone());
        let approvals = ApprovalQueue::new(
            db.clone(),
            permissions.clone(),
            audit.clone(),
            events.clone(),
        );
        let settings = SettingsService::new(db.clone(), events.clone());
        let notifications = NotificationService::new(db.clone(), events.clone(), settings.clone());
        let jobs = BackgroundJobRunner::new(db.clone(), controls.clone(), events.clone());
        let analytics = AnalyticsService::new(db.clone());
        let search = SearchService::new(db.clone());
        let providers = ProviderManager::new(
            db.clone(),
            secrets.clone(),
            redactor.clone(),
            settings.clone(),
            events.clone(),
        );
        let router = ModelRouter::new(db.clone(), providers.clone(), settings.clone());
        let projects = ProjectService::new(db.clone());
        let memory = MemoryService::new(db.clone());
        let chat = ChatService::new(
            db.clone(),
            files.clone(),
            providers.clone(),
            router.clone(),
            memory.clone(),
            analytics.clone(),
            controls.clone(),
            events.clone(),
        );
        let voice = VoiceEngine::new(db.clone(), events.clone());
        let agents = AgentService::new(
            db.clone(),
            files.clone(),
            providers.clone(),
            router.clone(),
            memory.clone(),
            projects.clone(),
            analytics.clone(),
            permissions.clone(),
            audit.clone(),
            controls.clone(),
            events.clone(),
        );
        let swarms = SwarmService::new(
            db.clone(),
            agents.clone(),
            approvals.clone(),
            controls.clone(),
            events.clone(),
        );
        let chains = ChainService::new(
            db.clone(),
            providers.clone(),
            router.clone(),
            agents.clone(),
            memory.clone(),
            approvals.clone(),
            controls.clone(),
            events.clone(),
        );
        let computer = ComputerService::new(
            db.clone(),
            files.clone(),
            permissions.clone(),
            approvals.clone(),
            audit.clone(),
            redactor.clone(),
            controls.clone(),
            events.clone(),
        );
        let browser = BrowserService::new(
            db.clone(),
            files.clone(),
            settings.clone(),
            permissions.clone(),
            approvals.clone(),
            audit.clone(),
            events.clone(),
        );
        let ecosystem = EcosystemService::new(
            db.clone(),
            files.clone(),
            secrets.clone(),
            redactor.clone(),
            settings.clone(),
            permissions.clone(),
            approvals.clone(),
            audit.clone(),
            events.clone(),
        );
        let productivity = ProductivityService::new(
            db.clone(),
            files.clone(),
            secrets.clone(),
            redactor.clone(),
            approvals.clone(),
            audit.clone(),
            browser.clone(),
            events.clone(),
        );

        let recovery = recovery::run_startup_recovery(&db, &approvals, &notifications, &events)?;

        Ok(Self {
            files,
            db,
            events,
            redactor,
            secrets,
            controls,
            audit,
            permissions,
            approvals,
            settings,
            notifications,
            jobs,
            analytics,
            search,
            providers,
            router,
            projects,
            memory,
            chat,
            voice,
            agents,
            swarms,
            chains,
            computer,
            browser,
            ecosystem,
            productivity,
            recovery,
        })
    }

    pub fn shell_overview(&self) -> AppResult<ShellOverview> {
        let settings = self.settings.load()?;
        let pending_approvals = self.approvals.pending_count()?;
        let unread_notifications = self.notifications.unread_count()?;
        let active_jobs = self.jobs.active_count()?;
        let audit_entries = self.audit.count()?;
        let db_status = self.db.status()?;

        let (providers_configured, memory_items_count, projects_count) = {
            let conn = self.db.lock()?;
            let providers: i64 =
                conn.query_row("SELECT COUNT(*) FROM providers", [], |r| r.get(0))?;
            let memories: i64 =
                conn.query_row("SELECT COUNT(*) FROM memory_items", [], |r| r.get(0))?;
            let projects: i64 = conn.query_row(
                "SELECT COUNT(*) FROM projects WHERE archived_at IS NULL",
                [],
                |r| r.get(0),
            )?;
            (
                providers.max(0) as u64,
                memories.max(0) as u64,
                projects.max(0) as u64,
            )
        };

        Ok(ShellOverview {
            display_name: settings.general.display_name,
            pending_approvals,
            unread_notifications,
            active_jobs,
            audit_entries,
            providers_configured,
            memory_items_count,
            projects_count,
            db_status,
            keychain_available: self.secrets.is_available(),
            keychain_backend: self.secrets.backend_name().to_owned(),
        })
    }

    /// Exports a sanitized JSON snapshot of all user-authored workspace data (settings,
    /// projects, agents, memory items, tasks, notes, workflows, audit verification) with
    /// zero Keychain secrets and full redactor scrubbing.
    pub fn export_all_user_data_json(&self) -> AppResult<String> {
        let settings = self.settings.load()?;
        let projects = self.projects.list(true)?;
        let agents = self.agents.list(false)?;
        let memories = self.memory.list(None, None, None, 10_000)?;
        let tasks = self.productivity.list_tasks()?;
        let notes = self.productivity.list_notes()?;
        let workflows = self.productivity.list_workflows()?;
        let audit_integrity = self.audit.verify_chain()?;

        let payload = serde_json::json!({
            "schema": "juno.user_data_export.v1",
            "exported_at": chrono::Utc::now().to_rfc3339(),
            "contains_secrets": false,
            "app_version": env!("CARGO_PKG_VERSION"),
            "settings": settings,
            "projects": projects,
            "agents": agents,
            "memory_items": memories,
            "tasks": tasks,
            "notes": notes,
            "workflows": workflows,
            "audit_integrity": audit_integrity,
        });
        let raw = serde_json::to_string_pretty(&payload)?;
        Ok(self.redactor.redact(&raw))
    }

    /// Irreversibly clears user-authored SQLite tables and managed artifact/attachment/capture
    /// files. Requires the exact confirmation phrase `"WIPE JUNO DATA"`.
    pub fn wipe_all_user_data(&self, confirmation: &str) -> AppResult<u64> {
        if confirmation.trim() != "WIPE JUNO DATA" {
            return Err(crate::error::AppError::validation(
                "Confirmation phrase must exactly match 'WIPE JUNO DATA'",
            ));
        }

        let mut deleted_rows: u64 = 0;
        {
            let mut conn = self.db.lock()?;
            let tx = conn.transaction()?;
            let tables = [
                "workflow_runs",
                "workflows",
                "creative_artifacts",
                "research_claims",
                "research_sources",
                "research_sessions",
                "comm_messages",
                "comm_accounts",
                "contacts",
                "notes",
                "calendar_events",
                "tasks",
                "dev_execution_traces",
                "integrations",
                "skills",
                "mcp_tools",
                "mcp_servers",
                "browser_downloads",
                "browser_history",
                "browser_bookmarks",
                "browser_tabs",
                "computer_actions",
                "computer_sessions",
                "chain_runs",
                "chains",
                "swarm_messages",
                "swarm_tasks",
                "swarms",
                "agent_runs",
                "agent_versions",
                "voice_sessions",
                "saved_responses",
                "attachments",
                "messages",
                "conversations",
                "conversation_folders",
                "memory_items",
                "projects",
                "notifications",
                "usage_events",
            ];
            for table in tables {
                let n = tx.execute(&format!("DELETE FROM {table}"), [])?;
                deleted_rows = deleted_rows.saturating_add(n as u64);
            }
            // Remove user-created agents while keeping seeded built-in templates intact.
            let n = tx.execute("DELETE FROM agents WHERE is_template_origin = 0", [])?;
            deleted_rows = deleted_rows.saturating_add(n as u64);
            tx.commit()?;
        }

        for subdir in ["attachments", "artifacts", "captures", "downloads", "temp"] {
            let dir = self.files.subdir(subdir);
            if dir.exists()
                && let Ok(entries) = std::fs::read_dir(&dir)
            {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        let _ = std::fs::remove_dir_all(&path);
                    } else {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }

        let _ = self.audit.append(crate::permissions::AuditEntryInput {
            actor_type: "user".to_owned(),
            actor_id: None,
            run_id: None,
            domain: "storage".to_owned(),
            action: "wipe_all_user_data".to_owned(),
            resource: "local_workspace".to_owned(),
            decision: "allow".to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: false,
            summary: format!("Cleared {deleted_rows} rows across user tables"),
            outcome: "completed".to_owned(),
            error_code: None,
        });

        Ok(deleted_rows)
    }

    pub fn shutdown(&self) -> AppResult<()> {
        self.controls.cancel_all();
        self.db.flush_wal()
    }
}
