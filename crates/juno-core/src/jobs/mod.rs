use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::run_control::{RunControlRegistry, RunHandle};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Thinking,
    Working,
    Listening,
    Paused,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl JobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Listening => "listening",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "queued" => Self::Queued,
            "running" => Self::Running,
            "thinking" => Self::Thinking,
            "working" => Self::Working,
            "listening" => Self::Listening,
            "paused" => Self::Paused,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "interrupted" => Self::Interrupted,
            _ => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundJob {
    pub id: String,
    pub job_type: String,
    pub label: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub status: JobStatus,
    pub progress: f64,
    pub schedule_cron: Option<String>,
    pub next_run_at: Option<String>,
    pub last_run_at: Option<String>,
    pub payload: Value,
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct BackgroundJobRunner {
    db: Database,
    controls: Arc<RunControlRegistry>,
    events: Arc<dyn EventBus>,
}

impl BackgroundJobRunner {
    pub fn new(db: Database, controls: Arc<RunControlRegistry>, events: Arc<dyn EventBus>) -> Self {
        Self {
            db,
            controls,
            events,
        }
    }

    pub fn create_job(
        &self,
        job_type: impl Into<String>,
        label: impl Into<String>,
        status: JobStatus,
        payload: Value,
    ) -> AppResult<BackgroundJob> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let job_type = job_type.into();
        let label = label.into();
        let payload_json = serde_json::to_string(&payload)?;

        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO background_jobs (id, job_type, label, entity_type, entity_id, status, progress, payload_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, NULL, NULL, ?4, 0.0, ?5, ?6, ?6)",
            params![id, job_type, label, status.as_str(), payload_json, now],
        )?;
        drop(conn);

        self.events.publish(DomainEvent::JobUpdated {
            job_id: id.clone(),
            status: status.as_str().to_owned(),
            progress: 0.0,
        });

        self.get(&id)?
            .ok_or_else(|| AppError::internal("Created background job missing"))
    }

    pub fn update_status(
        &self,
        job_id: &str,
        status: JobStatus,
        progress: f64,
        error_message: Option<&str>,
    ) -> AppResult<()> {
        let clamped = progress.clamp(0.0, 1.0);
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        let affected = conn.execute(
            "UPDATE background_jobs
             SET status = ?1, progress = ?2, error_message = ?3, updated_at = ?4
             WHERE id = ?5",
            params![status.as_str(), clamped, error_message, now, job_id],
        )?;
        drop(conn);
        if affected == 0 {
            return Err(AppError::not_found(format!(
                "Background job '{job_id}' not found"
            )));
        }
        self.events.publish(DomainEvent::JobUpdated {
            job_id: job_id.to_owned(),
            status: status.as_str().to_owned(),
            progress: clamped,
        });
        Ok(())
    }

    /// Spawns a supervised Tokio task tracked in SQLite and wired to `RunControlRegistry`.
    pub fn spawn_supervised<F, Fut>(
        &self,
        job_type: impl Into<String>,
        label: impl Into<String>,
        task: F,
    ) -> AppResult<BackgroundJob>
    where
        F: FnOnce(RunHandle, BackgroundJobRunner, String) -> Fut + Send + 'static,
        Fut: Future<Output = AppResult<()>> + Send + 'static,
    {
        let job = self.create_job(job_type, label, JobStatus::Running, serde_json::json!({}))?;
        let job_id = job.id.clone();
        let handle = self.controls.register(&job_id, "background_job");
        let runner = self.clone();

        tokio::spawn(async move {
            let result = task(handle.clone(), runner.clone(), job_id.clone()).await;
            runner.controls.remove(&job_id);
            match result {
                Ok(()) => {
                    let final_status = if handle.is_cancelled() {
                        JobStatus::Cancelled
                    } else {
                        JobStatus::Completed
                    };
                    let progress = if final_status == JobStatus::Completed {
                        1.0
                    } else {
                        0.0
                    };
                    let _ = runner.update_status(&job_id, final_status, progress, None);
                }
                Err(err) => {
                    let status = if matches!(err.code, crate::error::ErrorCode::Cancelled) {
                        JobStatus::Cancelled
                    } else {
                        JobStatus::Failed
                    };
                    let _ = runner.update_status(&job_id, status, 0.0, Some(&err.message));
                }
            }
        });

        Ok(job)
    }

    pub fn cancel(&self, job_id: &str) -> AppResult<()> {
        let signalled = self.controls.cancel(job_id);
        let existing = self
            .get(job_id)?
            .ok_or_else(|| AppError::not_found(format!("Background job '{job_id}' not found")))?;
        if matches!(
            existing.status,
            JobStatus::Queued
                | JobStatus::Running
                | JobStatus::Thinking
                | JobStatus::Working
                | JobStatus::Listening
                | JobStatus::Paused
        ) {
            self.update_status(
                job_id,
                JobStatus::Cancelled,
                existing.progress,
                if signalled {
                    Some("Cancelled by user")
                } else {
                    Some("Marked cancelled (no live task handle)")
                },
            )?;
        }
        Ok(())
    }

    pub fn list(&self, limit: u32) -> AppResult<Vec<BackgroundJob>> {
        let clamped = limit.clamp(1, 200) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, job_type, label, entity_type, entity_id, status, progress,
                    schedule_cron, next_run_at, last_run_at, payload_json, error_message, created_at, updated_at
             FROM background_jobs ORDER BY updated_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![clamped], map_job_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn active_count(&self) -> AppResult<u64> {
        let conn = self.db.lock()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM background_jobs WHERE status IN ('queued','running','thinking','working','listening','paused')",
            [],
            |r| r.get(0),
        )?;
        Ok(count.max(0) as u64)
    }

    pub fn get(&self, id: &str) -> AppResult<Option<BackgroundJob>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, job_type, label, entity_type, entity_id, status, progress,
                    schedule_cron, next_run_at, last_run_at, payload_json, error_message, created_at, updated_at
             FROM background_jobs WHERE id = ?1",
            params![id],
            map_job_row,
        )
        .optional()
        .map_err(AppError::from)
    }
}

fn map_job_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BackgroundJob> {
    let status_raw: String = row.get(5)?;
    let payload_raw: String = row.get(10)?;
    Ok(BackgroundJob {
        id: row.get(0)?,
        job_type: row.get(1)?,
        label: row.get(2)?,
        entity_type: row.get(3)?,
        entity_id: row.get(4)?,
        status: JobStatus::parse(&status_raw),
        progress: row.get(6)?,
        schedule_cron: row.get(7)?,
        next_run_at: row.get(8)?,
        last_run_at: row.get(9)?,
        payload: serde_json::from_str(&payload_raw).unwrap_or(Value::Object(Default::default())),
        error_message: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}
