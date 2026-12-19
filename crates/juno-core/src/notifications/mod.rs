use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::settings::{NotificationSettings, SettingsService};
use chrono::{NaiveTime, Timelike, Utc};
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

    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw {
            "info" => Ok(Self::Info),
            "warning" => Ok(Self::Warning),
            "error" => Ok(Self::Error),
            "action" => Ok(Self::Action),
            other => Err(AppError::validation(format!(
                "Unknown notification severity: {other}"
            ))),
        }
    }
}

/// Parses strict `HH:MM` (00..=23, 00..=59) into minutes since midnight.
pub fn parse_hhmm_minutes(value: &str) -> Option<u32> {
    let parts: Vec<&str> = value.split(':').collect();
    if parts.len() != 2
        || parts[0].len() != 2
        || parts[1].len() != 2
        || !parts[0].bytes().all(|b| b.is_ascii_digit())
        || !parts[1].bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let h: u32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    if h >= 24 || m >= 60 {
        return None;
    }
    Some(h * 60 + m)
}

/// Evaluates whether `now_minutes` falls inside `[start, end)` (handling overnight wraparound).
/// Equal `start == end` returns `false` so users cannot accidentally silence alerts 24/7.
pub fn is_within_quiet_hours(now_minutes: u32, start: &str, end: &str) -> bool {
    let (Some(start_min), Some(end_min)) = (parse_hhmm_minutes(start), parse_hhmm_minutes(end))
    else {
        return false;
    };
    if start_min == end_min {
        return false;
    }
    if start_min < end_min {
        now_minutes >= start_min && now_minutes < end_min
    } else {
        now_minutes >= start_min || now_minutes < end_min
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeDispatchDecision {
    pub show: bool,
    pub play_sound: bool,
}

/// Deterministic policy gating native OS notification dispatch and sound from `NotificationSettings`.
///
/// Matches UI contract: non-urgent (`Info` / `Warning`) banners and sounds are suppressed during
/// quiet hours; urgent (`Error` / `Action`) alerts still display muted when `native_enabled` is true.
pub fn evaluate_native_notification(
    cfg: &NotificationSettings,
    severity: NotificationSeverity,
    now_local: NaiveTime,
) -> NativeDispatchDecision {
    if !cfg.native_enabled {
        return NativeDispatchDecision {
            show: false,
            play_sound: false,
        };
    }
    let now_min = now_local.hour() * 60 + now_local.minute();
    let quiet = cfg.quiet_hours_enabled
        && is_within_quiet_hours(now_min, &cfg.quiet_hours_start, &cfg.quiet_hours_end);
    let urgent = matches!(
        severity,
        NotificationSeverity::Error | NotificationSeverity::Action
    );

    if urgent {
        NativeDispatchDecision {
            show: true,
            play_sound: cfg.sound_enabled && !quiet,
        }
    } else {
        NativeDispatchDecision {
            show: !quiet,
            play_sound: cfg.sound_enabled && !quiet,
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
    settings: SettingsService,
}

impl NotificationService {
    pub fn new(db: Database, events: Arc<dyn EventBus>, settings: SettingsService) -> Self {
        Self {
            db,
            events,
            settings,
        }
    }

    /// Publishes `NotificationCreated` (so native dispatch evaluates independently of `in_app_enabled`)
    /// and persists into the SQLite inbox only when `settings.notifications.in_app_enabled` is `true`.
    pub fn push(&self, input: NewNotification) -> AppResult<Option<NotificationItem>> {
        let notif_cfg = self.settings.load()?.notifications;
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();

        if !notif_cfg.in_app_enabled {
            self.events.publish(DomainEvent::NotificationCreated {
                notification_id: id,
                category: input.category,
                severity: input.severity.as_str().to_owned(),
                title: input.title,
                body: input.body,
            });
            return Ok(None);
        }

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
            category: input.category.clone(),
            severity: input.severity.as_str().to_owned(),
            title: input.title.clone(),
            body: input.body.clone(),
        });
        self.events.publish(DomainEvent::NotificationsChanged {
            unread_count: unread,
        });

        Ok(Some(NotificationItem {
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
        }))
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
    let severity = NotificationSeverity::parse(&sev).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(NotificationItem {
        id: row.get(0)?,
        category: row.get(1)?,
        severity,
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
