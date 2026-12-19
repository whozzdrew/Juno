use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationSeverity {
    Info,
    Warning,
    Error,
    Action,
}

impl NotificationSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Action => "action",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "warning" => Self::Warning,
            "error" => Self::Error,
            "action" => Self::Action,
            _ => Self::Info,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: String,
    pub category: String,
    pub severity: NotificationSeverity,
    pub title: String,
    pub body: String,
    pub route_link: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub read_at: Option<String>,
    pub dismissed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewNotification {
    pub category: String,
    pub severity: NotificationSeverity,
    pub title: String,
    pub body: String,
    pub route_link: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
}

#[derive(Clone)]
pub struct NotificationService {
    db: Database,
    events: Arc<dyn EventBus>,
}

impl NotificationService {
    pub fn new(db: Database, events: Arc<dyn EventBus>) -> Self {
        Self { db, events }
    }

    pub fn push(&self, input: NewNotification) -> AppResult<NotificationItem> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO notifications (id, category, severity, title, body, route_link, entity_type, entity_id, read_at, dismissed_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, ?9)",
            params![
                id,
                input.category,
                input.severity.as_str(),
                input.title,
                input.body,
                input.route_link,
                input.entity_type,
                input.entity_id,
                now
            ],
        )?;
        drop(conn);

        let unread = self.unread_count()?;
        self.events.publish(DomainEvent::NotificationCreated {
            notification_id: id.clone(),
            severity: input.severity.as_str().to_owned(),
            title: input.title.clone(),
        });
        self.events.publish(DomainEvent::NotificationsChanged {
            unread_count: unread,
        });

        Ok(NotificationItem {
            id,
            category: input.category,
            severity: input.severity,
            title: input.title,
            body: input.body,
            route_link: input.route_link,
            entity_type: input.entity_type,
            entity_id: input.entity_id,
            read_at: None,
            dismissed_at: None,
            created_at: now,
        })
    }

    pub fn list(&self, category: Option<&str>, limit: u32) -> AppResult<Vec<NotificationItem>> {
        let clamped = limit.clamp(1, 200) as i64;
        let conn = self.db.lock()?;
        let mut out = Vec::new();
        if let Some(cat) = category {
            let mut stmt = conn.prepare(
                "SELECT id, category, severity, title, body, route_link, entity_type, entity_id, read_at, dismissed_at, created_at
                 FROM notifications WHERE dismissed_at IS NULL AND category = ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![cat, clamped], map_notification_row)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, category, severity, title, body, route_link, entity_type, entity_id, read_at, dismissed_at, created_at
                 FROM notifications WHERE dismissed_at IS NULL
                 ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![clamped], map_notification_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn unread_count(&self) -> AppResult<u64> {
        let conn = self.db.lock()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM notifications WHERE dismissed_at IS NULL AND read_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        Ok(count.max(0) as u64)
    }

    pub fn mark_read(&self, id: &str) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        let affected = conn.execute(
            "UPDATE notifications SET read_at = COALESCE(read_at, ?1) WHERE id = ?2 AND dismissed_at IS NULL",
            params![now, id],
        )?;
        drop(conn);
        if affected == 0 {
            return Err(AppError::not_found(format!(
                "Notification '{id}' not found"
            )));
        }
        self.events.publish(DomainEvent::NotificationsChanged {
            unread_count: self.unread_count()?,
        });
        Ok(())
    }

    pub fn mark_all_read(&self) -> AppResult<u64> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        let affected = conn.execute(
            "UPDATE notifications SET read_at = ?1 WHERE dismissed_at IS NULL AND read_at IS NULL",
            params![now],
        )?;
        drop(conn);
        self.events
            .publish(DomainEvent::NotificationsChanged { unread_count: 0 });
        Ok(affected as u64)
    }

    pub fn dismiss(&self, id: &str) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        let affected = conn.execute(
            "UPDATE notifications SET dismissed_at = ?1 WHERE id = ?2 AND dismissed_at IS NULL",
            params![now, id],
        )?;
        drop(conn);
        if affected == 0 {
            return Err(AppError::not_found(format!(
                "Notification '{id}' not found"
            )));
        }
        self.events.publish(DomainEvent::NotificationsChanged {
            unread_count: self.unread_count()?,
        });
        Ok(())
    }
}

fn map_notification_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<NotificationItem> {
    let sev: String = row.get(2)?;
    Ok(NotificationItem {
        id: row.get(0)?,
        category: row.get(1)?,
        severity: NotificationSeverity::parse(&sev),
        title: row.get(3)?,
        body: row.get(4)?,
        route_link: row.get(5)?,
        entity_type: row.get(6)?,
        entity_id: row.get(7)?,
        read_at: row.get(8)?,
        dismissed_at: row.get(9)?,
        created_at: row.get(10)?,
    })
}
