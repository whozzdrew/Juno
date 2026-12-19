pub mod analytics;
pub mod credentials;
pub mod db;
pub mod error;
pub mod events;
pub mod files;
pub mod jobs;
pub mod notifications;
pub mod permissions;
pub mod platform;
pub mod recovery;
pub mod run_control;
pub mod search;
pub mod security;
pub mod settings;

use crate::analytics::AnalyticsService;
use crate::credentials::SecretStore;
use crate::db::{Database, DbStatus};
use crate::error::AppResult;
use crate::events::{BroadcastEventBus, EventBus};
use crate::files::FileService;
use crate::jobs::BackgroundJobRunner;
use crate::notifications::NotificationService;
use crate::permissions::{ApprovalQueue, AuditLogger, PermissionManager};
use crate::recovery::RecoveryReport;
use crate::run_control::RunControlRegistry;
use crate::search::SearchService;
use crate::security::SecretRedactor;
use crate::settings::SettingsService;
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

    pub fn shutdown(&self) -> AppResult<()> {
        self.controls.cancel_all();
        self.db.flush_wal()
    }
}
