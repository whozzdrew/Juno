use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── Secretary ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub due_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEventRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub description: String,
    pub location: String,
    pub starts_at: String,
    pub ends_at: String,
    pub all_day: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactRecord {
    pub id: String,
    pub name: String,
    pub email: String,
    pub handle: String,
    pub organization: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyBriefing {
    pub generated_at: String,
    pub open_tasks: Vec<TaskRecord>,
    pub upcoming_events: Vec<CalendarEventRecord>,
    pub pending_approvals: u64,
    pub summary_line: String,
}

// ── Communications ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommAccountRecord {
    pub id: String,
    pub provider: String,
    pub display_name: String,
    pub address: String,
    pub has_secret: bool,
    pub enabled: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommMessageRecord {
    pub id: String,
    pub account_id: String,
    pub direction: String,
    pub recipient: String,
    pub subject: String,
    pub body: String,
    pub approval_id: Option<String>,
    pub status: String,
    pub created_at: String,
}

// ── Research Engine ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSessionRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub topic: String,
    pub summary: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSourceRecord {
    pub id: String,
    pub session_id: String,
    pub url: String,
    pub title: String,
    pub excerpt: String,
    pub content_hash: String,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchClaimRecord {
    pub id: String,
    pub session_id: String,
    pub source_id: Option<String>,
    pub claim_kind: String, // "sourced_fact" | "hypothesis" | "synthesis"
    pub statement: String,
    pub created_at: String,
}

// ── Creative Studio ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreativeArtifactRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub filename: String,
    pub storage_rel_path: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveArtifactInput {
    pub project_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub filename: String,
    pub mime_type: String,
    pub content_base64: String,
}

// ── Automation Studio (Workflows) ─────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub name: String,
    pub description: String,
    pub trigger_kind: String, // "manual" | "cron" | "event"
    pub schedule_cron: Option<String>,
    pub steps: Vec<Value>,
    pub current_version: i64,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRunRecord {
    pub id: String,
    pub workflow_id: String,
    pub version: i64,
    pub trigger_kind: String,
    pub status: String,
    pub output_summary: String,
    pub error_message: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
}
