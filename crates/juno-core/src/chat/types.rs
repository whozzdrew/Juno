use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationFolder {
    pub id: String,
    pub name: String,
    pub project_id: Option<String>,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationRecord {
    pub id: String,
    pub title: String,
    pub folder_id: Option<String>,
    pub project_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub routing_mode: String,
    pub reasoning_mode: Option<String>,
    pub custom_instructions: Option<String>,
    pub execution_mode: String,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateConversationInput {
    pub title: Option<String>,
    pub folder_id: Option<String>,
    pub project_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub routing_mode: Option<String>,
    pub reasoning_mode: Option<String>,
    pub custom_instructions: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateConversationInput {
    pub id: String,
    pub title: Option<String>,
    pub folder_id: Option<String>,
    pub clear_folder: Option<bool>,
    pub project_id: Option<String>,
    pub clear_project: Option<bool>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub routing_mode: Option<String>,
    pub reasoning_mode: Option<String>,
    pub custom_instructions: Option<String>,
    pub execution_mode: Option<String>,
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: String,
    pub conversation_id: String,
    pub parent_message_id: Option<String>,
    pub compare_group_id: Option<String>,
    pub role: String,
    pub content: String,
    pub status: String,
    pub error_message: Option<String>,
    pub execution_mode: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_tokens: i64,
    pub latency_ms: Option<i64>,
    pub cost_usd: Option<f64>,
    pub cost_kind: String,
    pub used_memory_ids: Vec<String>,
    pub voice_session_id: Option<String>,
    #[serde(default)]
    pub agent_key: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentRecord {
    pub id: String,
    pub conversation_id: String,
    pub message_id: Option<String>,
    pub filename: String,
    pub mime_type: String,
    pub kind: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub storage_rel_path: String,
    pub extracted_text: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedResponseRecord {
    pub id: String,
    pub conversation_id: Option<String>,
    pub message_id: Option<String>,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatStreamChunk {
    pub message_id: String,
    pub conversation_id: String,
    pub delta: String,
    pub done: bool,
    pub status: String,
    pub error: Option<String>,
    pub routing_reason: Option<String>,
    pub model_display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendMessageInput {
    pub conversation_id: String,
    pub content: String,
    pub parent_message_id: Option<String>,
    pub model_id: Option<String>,
    pub attachment_ids: Vec<String>,
    pub execution_mode_override: Option<String>,
    pub voice_session_id: Option<String>,
    #[serde(default)]
    pub agent_key: Option<String>,
    #[serde(default)]
    pub system_prompt_override: Option<String>,
}
