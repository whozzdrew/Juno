use crate::db::Database;
use crate::error::AppResult;
use crate::events::{DomainEvent, EventBus};
use crate::notifications::{NewNotification, NotificationService, NotificationSeverity};
use crate::permissions::ApprovalQueue;
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryReport {
    pub interrupted_jobs: u64,
    pub expired_approvals: u64,
    pub scanned_at: String,
}

/// Scans persisted state on startup to ensure no orphaned active runs or pending approvals survive a crash.
pub fn run_startup_recovery(
    db: &Database,
    approvals: &ApprovalQueue,
    notifications: &NotificationService,
    events: &Arc<dyn EventBus>,
) -> AppResult<RecoveryReport> {
    let now = Utc::now().to_rfc3339();
    let interrupted_jobs = {
        let conn = db.lock()?;
        let affected = conn.execute(
            "UPDATE background_jobs
             SET status = 'interrupted',
                 error_message = COALESCE(error_message, CASE status
                     WHEN 'queued' THEN 'Queued job interrupted when Juno stopped (persistent scheduler not yet active)'
                     WHEN 'paused' THEN 'Paused job cannot be automatically resumed after restart'
                     ELSE 'Interrupted when Juno stopped or crashed'
                 END),
                 updated_at = ?1
             WHERE status IN ('queued', 'running', 'thinking', 'working', 'listening', 'paused')",
            params![now],
        )?;
        affected as u64
    };

    let expired_approvals = approvals.expire_pending_on_boot()?;

    if interrupted_jobs > 0 || expired_approvals > 0 {
        let mut parts = Vec::new();
        if interrupted_jobs > 0 {
            parts.push(format!(
                "{interrupted_jobs} interrupted background job{}",
                if interrupted_jobs == 1 { "" } else { "s" }
            ));
        }
        if expired_approvals > 0 {
            parts.push(format!(
                "{expired_approvals} expired pending approval{}",
                if expired_approvals == 1 { "" } else { "s" }
            ));
        }
        notifications.push(NewNotification {
            category: "recovery".to_owned(),
            severity: NotificationSeverity::Warning,
            title: "Recovered from previous session".to_owned(),
            body: format!(
                "Startup recovery cleaned up {}. Nothing was automatically resumed or approved.",
                parts.join(" and ")
            ),
            route_link: Some("home".to_owned()),
            entity_type: Some("recovery".to_owned()),
            entity_id: None,
        })?;
    }

    events.publish(DomainEvent::RecoveryCompleted {
        interrupted_jobs,
        expired_approvals,
    });

    Ok(RecoveryReport {
        interrupted_jobs,
        expired_approvals,
        scanned_at: now,
    })
}
