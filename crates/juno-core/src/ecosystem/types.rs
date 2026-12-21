use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── MCP ───────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerRecord {
    pub id: String,
    pub name: String,
    pub transport: String, // "stdio" | "streamable_http" | "sse"
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub has_auth_secret: bool,
    pub enabled: bool,
    pub health_status: String,
    pub last_error: Option<String>,
    pub last_connected_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateMcpServerInput {
    pub name: String,
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub auth_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolRecord {
    pub server_id: String,
    pub tool_name: String,
    pub description: String,
    pub input_schema: Value,
    pub requires_approval: bool,
    pub discovered_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpLogRecord {
    pub id: String,
    pub server_id: String,
    pub direction: String,
    pub level: String,
    pub redacted_payload: String,
    pub latency_ms: Option<i64>,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCallResult {
    pub server_id: String,
    pub tool_name: String,
    pub latency_ms: i64,
    pub raw_result: Value,
    pub framed_output: String,
}

// ── Skills (SKILL.md) ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillRecord {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub author: String,
    pub source_type: String,
    pub source_uri: String,
    pub install_rel_path: String,
    pub declared_permissions: Vec<String>,
    pub trust_status: String, // "unreviewed" | "reviewed" | "blocked"
    pub enabled: bool,
    pub content_preview: String,
    pub updated_at: String,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorSkillInput {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub body_markdown: String,
    pub declared_permissions: Vec<String>,
}

// ── Integrations & Webhooks ───────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationRecord {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub auth_type: String,
    pub has_secret: bool,
    pub enabled: bool,
    pub health_status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateIntegrationInput {
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub auth_type: String,
    pub api_secret: Option<String>,
    pub openapi_spec_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiEndpointRecord {
    pub id: String,
    pub integration_id: String,
    pub name: String,
    pub method: String,
    pub path: String,
    pub mutating: bool,
    pub requires_approval: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestCallResult {
    pub status_code: u16,
    pub latency_ms: i64,
    pub framed_body: String,
    pub approval_id: Option<String>,
}

// ── Dev Environment ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevEnvCapabilities {
    pub docker_available: bool,
    pub git_available: bool,
    pub python_available: bool,
    pub node_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevCommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: i64,
    pub sandbox_mode: String,
    pub approval_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitStatusReport {
    pub branch: String,
    pub is_clean: bool,
    pub changed_files: Vec<String>,
    pub recent_commits: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevTraceRecord {
    pub id: String,
    pub run_id: Option<String>,
    pub trace_type: String,
    pub span_id: String,
    pub label: String,
    pub redacted_input_json: Value,
    pub redacted_output_json: Value,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub duration_ms: i64,
    pub status: String,
    pub created_at: String,
}
