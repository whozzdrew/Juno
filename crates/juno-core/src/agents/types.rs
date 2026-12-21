use serde::{Deserialize, Serialize};

/// All 8 real presence states defined in docs/SPEC.md §6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentPresenceState {
    Idle,
    Thinking,
    Working,
    Communicating,
    Waiting,
    Paused,
    Completed,
    Failed,
}

impl AgentPresenceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Communicating => "communicating",
            Self::Waiting => "waiting",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "thinking" => Self::Thinking,
            "working" => Self::Working,
            "communicating" => Self::Communicating,
            "waiting" => Self::Waiting,
            "paused" => Self::Paused,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            _ => Self::Idle,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvatarKind {
    Library,
    Uploaded,
    AiGenerated,
}

impl AvatarKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Library => "library",
            Self::Uploaded => "uploaded",
            Self::AiGenerated => "ai_generated",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "uploaded" => Self::Uploaded,
            "ai_generated" => Self::AiGenerated,
            _ => Self::Library,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarRecord {
    pub id: String,
    pub kind: AvatarKind,
    pub library_key: Option<String>,
    pub primary_color: String,
    pub accent_color: String,
    pub storage_rel_path: Option<String>,
    pub mime_type: Option<String>,
    pub generation_prompt: Option<String>,
    pub data_url: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarInput {
    pub kind: AvatarKind,
    pub library_key: Option<String>,
    pub primary_color: String,
    pub accent_color: String,
    /// Optional base64-encoded image bytes when uploading a custom avatar.
    pub image_base64: Option<String>,
    pub mime_type: Option<String>,
    pub generation_prompt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentToolGrant {
    pub tool_key: String,
    pub enabled: bool,
    pub config_json: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRecord {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub avatar_id: Option<String>,
    pub avatar: Option<AvatarRecord>,
    pub description: String,
    pub personality: String,
    pub role: String,
    pub specialization: String,
    pub system_prompt: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub memory_enabled: bool,
    pub memory_scopes: Vec<String>,
    pub max_steps: i64,
    pub max_tokens_per_run: i64,
    pub budget_limit_usd: Option<f64>,
    pub current_version: i64,
    pub presence_state: AgentPresenceState,
    pub is_template_origin: bool,
    pub tool_grants: Vec<AgentToolGrant>,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAgentInput {
    pub slug: Option<String>,
    pub name: String,
    pub description: String,
    pub personality: String,
    pub role: String,
    pub specialization: String,
    pub system_prompt: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub memory_enabled: bool,
    pub memory_scopes: Vec<String>,
    pub max_steps: i64,
    pub max_tokens_per_run: i64,
    pub budget_limit_usd: Option<f64>,
    pub avatar: Option<AvatarInput>,
    pub tool_grants: Vec<AgentToolGrant>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAgentInput {
    pub name: String,
    pub description: String,
    pub personality: String,
    pub role: String,
    pub specialization: String,
    pub system_prompt: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub memory_enabled: bool,
    pub memory_scopes: Vec<String>,
    pub max_steps: i64,
    pub max_tokens_per_run: i64,
    pub budget_limit_usd: Option<f64>,
    pub avatar: Option<AvatarInput>,
    pub tool_grants: Vec<AgentToolGrant>,
    pub change_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentVersionRecord {
    pub id: String,
    pub agent_id: String,
    pub version: i64,
    pub snapshot_json: serde_json::Value,
    pub change_note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunStep {
    pub step: i64,
    pub kind: String,
    pub label: String,
    pub detail: String,
    pub ts: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunRecord {
    pub id: String,
    pub agent_id: String,
    pub agent_version: i64,
    pub project_id: Option<String>,
    pub conversation_id: Option<String>,
    pub parent_run_id: Option<String>,
    pub status: String,
    pub input_prompt: String,
    pub final_output: Option<String>,
    pub steps_used: i64,
    pub tokens_used: i64,
    pub cost_usd: f64,
    pub trace: Vec<AgentRunStep>,
    pub error_message: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

/// Sanitized portable export bundle — contains zero API keys, secrets, or machine-local file paths.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentExportBundle {
    pub format_version: u32,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub personality: String,
    pub role: String,
    pub specialization: String,
    pub system_prompt: String,
    pub memory_enabled: bool,
    pub memory_scopes: Vec<String>,
    pub max_steps: i64,
    pub max_tokens_per_run: i64,
    pub budget_limit_usd: Option<f64>,
    pub avatar_library_key: Option<String>,
    pub avatar_primary_color: String,
    pub avatar_accent_color: String,
    pub tool_grants: Vec<AgentToolGrant>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDefaultsSettings {
    pub default_max_steps: i64,
    pub default_max_tokens_per_run: i64,
    pub default_budget_limit_usd: Option<f64>,
    pub require_approval_for_mutating_tools: bool,
}

impl Default for AgentDefaultsSettings {
    fn default() -> Self {
        Self {
            default_max_steps: 8,
            default_max_tokens_per_run: 16_000,
            default_budget_limit_usd: Some(0.50),
            require_approval_for_mutating_tools: true,
        }
    }
}

/// Built-in safe agent tool catalog (honest: only real tools that actually execute).
pub const BUILTIN_AGENT_TOOLS: &[(&str, &str, &str)] = &[
    (
        "search_memory",
        "Search Memory",
        "Query scoped FTS5 memories relevant to the current task.",
    ),
    (
        "save_memory",
        "Save Memory",
        "Persist a structured agent memory note into SQLite.",
    ),
    (
        "list_projects",
        "List Projects",
        "Inspect active local Juno project workspaces.",
    ),
    (
        "get_current_time",
        "Current Time",
        "Return the current UTC timestamp for scheduling and date reasoning.",
    ),
    (
        "list_agents",
        "List Agents",
        "List all active agents and their roles/presence states.",
    ),
    (
        "create_agent",
        "Create Agent",
        "Create a new specialist agent in Agent Studio (args: name, role, specialization, system_prompt).",
    ),
    (
        "create_swarm",
        "Create Swarm",
        "Plan and register a multi-agent swarm with tasks in SQLite (args: goal, tasks).",
    ),
    (
        "list_workflows",
        "List Workflows",
        "List configured automation workflows and their triggers.",
    ),
    (
        "create_workflow",
        "Create Workflow",
        "Create a versioned automation workflow (args: name, trigger_kind, schedule_expr, action_summary).",
    ),
    (
        "create_project",
        "Create Project",
        "Create a new project workspace (args: name, description).",
    ),
    (
        "list_tasks",
        "List Tasks",
        "List open secretary tasks from local SQLite.",
    ),
    (
        "create_task",
        "Create Task",
        "Add a secretary task (args: title, description, priority).",
    ),
    (
        "create_note",
        "Create Note",
        "Save a local note (args: title, content).",
    ),
    (
        "delegate_to_agent",
        "Delegate to Agent",
        "Hand off a scoped subtask to another specialist agent (args: agent_slug, task).",
    ),
];
