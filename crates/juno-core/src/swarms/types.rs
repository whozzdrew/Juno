use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRoomRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub swarm_id: Option<String>,
    pub title: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmTaskSpec {
    pub key: String,
    pub title: String,
    pub instructions: String,
    pub agent_id: Option<String>,
    pub depends_on_keys: Vec<String>,
    pub max_retries: Option<i64>,
    pub requires_approval: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSwarmInput {
    pub project_id: Option<String>,
    pub conversation_id: Option<String>,
    pub goal: String,
    pub selection_mode: String, // "auto" | "manual"
    pub max_concurrency: Option<i64>,
    pub budget_limit_usd: Option<f64>,
    pub tasks: Vec<SwarmTaskSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub conversation_id: Option<String>,
    pub room_id: Option<String>,
    pub goal: String,
    pub selection_mode: String,
    pub status: String,
    pub max_concurrency: i64,
    pub budget_limit_usd: Option<f64>,
    pub tokens_used: i64,
    pub cost_usd: f64,
    pub final_output: Option<String>,
    pub verification_summary: Option<String>,
    pub error_message: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmTaskRecord {
    pub id: String,
    pub swarm_id: String,
    pub agent_id: Option<String>,
    pub title: String,
    pub instructions: String,
    pub status: String,
    pub attempt_count: i64,
    pub max_retries: i64,
    pub requires_approval: bool,
    pub approval_id: Option<String>,
    pub depends_on: Vec<String>,
    pub output_text: Option<String>,
    pub error_message: Option<String>,
    pub tokens_used: i64,
    pub cost_usd: f64,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmMessageRecord {
    pub id: String,
    pub swarm_id: String,
    pub room_id: Option<String>,
    pub from_agent_id: Option<String>,
    pub to_agent_id: Option<String>,
    pub task_id: Option<String>,
    pub msg_type: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmDetail {
    pub swarm: SwarmRecord,
    pub room: Option<AgentRoomRecord>,
    pub tasks: Vec<SwarmTaskRecord>,
    pub messages: Vec<SwarmMessageRecord>,
}
