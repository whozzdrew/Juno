use crate::state::AppState;
use juno_core::ecosystem::{
    ApiEndpointRecord, AuthorSkillInput, CreateIntegrationInput, CreateMcpServerInput,
    DevCommandResult, DevEnvCapabilities, DevTraceRecord, GitStatusReport, IntegrationRecord,
    McpCallResult, McpLogRecord, McpServerRecord, McpToolRecord, RestCallResult, SkillRecord,
};
use juno_core::error::AppError;
use serde_json::Value;
use tauri::State;

#[tauri::command]
pub async fn list_mcp_servers(
    state: State<'_, AppState>,
) -> Result<Vec<McpServerRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.list_mcp_servers())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_mcp_server(
    state: State<'_, AppState>,
    input: CreateMcpServerInput,
) -> Result<McpServerRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.create_mcp_server(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_mcp_server(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.delete_mcp_server(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn discover_mcp_tools(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<Vec<McpToolRecord>, AppError> {
    state.core.ecosystem.discover_mcp_tools(&server_id).await
}

#[tauri::command]
pub async fn list_mcp_tools(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<Vec<McpToolRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.list_mcp_tools(&server_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_mcp_logs(
    state: State<'_, AppState>,
    server_id: String,
    limit: Option<u32>,
) -> Result<Vec<McpLogRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(40);
    tokio::task::spawn_blocking(move || core.ecosystem.list_mcp_logs(&server_id, lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn call_mcp_tool(
    state: State<'_, AppState>,
    server_id: String,
    tool_name: String,
    arguments: Value,
) -> Result<McpCallResult, AppError> {
    state
        .core
        .ecosystem
        .call_mcp_tool(&server_id, &tool_name, arguments)
        .await
}

#[tauri::command]
pub async fn list_skills(state: State<'_, AppState>) -> Result<Vec<SkillRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.list_skills())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn import_skill_from_local(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<SkillRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.import_skill_from_local(&folder_path))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn import_skill_from_git(
    state: State<'_, AppState>,
    repo_url: String,
) -> Result<SkillRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.import_skill_from_git(&repo_url))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn author_skill(
    state: State<'_, AppState>,
    input: AuthorSkillInput,
) -> Result<SkillRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.author_skill(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn review_skill(
    state: State<'_, AppState>,
    id: String,
    trust_status: String,
    enable: bool,
) -> Result<SkillRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.review_skill(&id, &trust_status, enable))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_skill(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.delete_skill(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_integrations(
    state: State<'_, AppState>,
) -> Result<Vec<IntegrationRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.list_integrations())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_integration(
    state: State<'_, AppState>,
    input: CreateIntegrationInput,
) -> Result<IntegrationRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.create_integration(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_api_endpoints(
    state: State<'_, AppState>,
    integration_id: String,
) -> Result<Vec<ApiEndpointRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.list_api_endpoints(&integration_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn call_rest_endpoint(
    state: State<'_, AppState>,
    integration_id: String,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<RestCallResult, AppError> {
    state
        .core
        .ecosystem
        .call_rest_endpoint(&integration_id, &method, &path, body)
        .await
}

#[tauri::command]
pub async fn get_devenv_capabilities(
    state: State<'_, AppState>,
) -> Result<DevEnvCapabilities, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || Ok(core.ecosystem.devenv_capabilities()))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn run_dev_command(
    state: State<'_, AppState>,
    cwd: String,
    command: String,
    approved: Option<bool>,
) -> Result<DevCommandResult, AppError> {
    let core = state.core.clone();
    let ok = approved.unwrap_or(false);
    tokio::task::spawn_blocking(move || core.ecosystem.run_dev_command(&cwd, &command, ok))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn get_git_status(
    state: State<'_, AppState>,
    cwd: String,
) -> Result<GitStatusReport, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.ecosystem.git_status(&cwd))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_dev_traces(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<DevTraceRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(40);
    tokio::task::spawn_blocking(move || core.ecosystem.list_traces(lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
