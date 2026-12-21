use crate::state::AppState;
use juno_core::agents::{
    AgentDefaultsSettings, AgentExportBundle, AgentRecord, AgentRunRecord, AgentVersionRecord,
    BUILTIN_AGENT_TOOLS, CreateAgentInput, UpdateAgentInput,
};
use juno_core::error::AppError;
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct BuiltinToolMeta {
    pub key: String,
    pub label: String,
    pub description: String,
}

#[tauri::command]
pub async fn list_builtin_agent_tools() -> Result<Vec<BuiltinToolMeta>, AppError> {
    Ok(BUILTIN_AGENT_TOOLS
        .iter()
        .map(|(k, l, d)| BuiltinToolMeta {
            key: (*k).to_owned(),
            label: (*l).to_owned(),
            description: (*d).to_owned(),
        })
        .collect())
}

#[tauri::command]
pub async fn get_agent_defaults(
    state: State<'_, AppState>,
) -> Result<AgentDefaultsSettings, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.get_defaults())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_agent_defaults(
    state: State<'_, AppState>,
    settings: AgentDefaultsSettings,
) -> Result<AgentDefaultsSettings, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.save_defaults(&settings))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_agents(
    state: State<'_, AppState>,
    include_archived: Option<bool>,
) -> Result<Vec<AgentRecord>, AppError> {
    let core = state.core.clone();
    let inc = include_archived.unwrap_or(false);
    tokio::task::spawn_blocking(move || core.agents.list(inc))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_agent(
    state: State<'_, AppState>,
    input: CreateAgentInput,
) -> Result<AgentRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.create(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_agent(
    state: State<'_, AppState>,
    id: String,
    input: UpdateAgentInput,
) -> Result<AgentRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.update(&id, input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn clone_agent(
    state: State<'_, AppState>,
    id: String,
    new_name: Option<String>,
) -> Result<AgentRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.clone_agent(&id, new_name))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_agent(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.delete(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_agent_versions(
    state: State<'_, AppState>,
    agent_id: String,
) -> Result<Vec<AgentVersionRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.list_versions(&agent_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn rollback_agent_version(
    state: State<'_, AppState>,
    agent_id: String,
    version: i64,
) -> Result<AgentRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.rollback_version(&agent_id, version))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn export_agent_bundle(
    state: State<'_, AppState>,
    agent_id: String,
) -> Result<AgentExportBundle, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.export_bundle(&agent_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn import_agent_bundle(
    state: State<'_, AppState>,
    bundle: AgentExportBundle,
) -> Result<AgentRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.agents.import_bundle(bundle))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn run_agent(
    state: State<'_, AppState>,
    agent_id: String,
    prompt: String,
    project_id: Option<String>,
    conversation_id: Option<String>,
) -> Result<AgentRunRecord, AppError> {
    state
        .core
        .agents
        .run_agent(&agent_id, &prompt, project_id, conversation_id, None)
        .await
}

#[tauri::command]
pub async fn cancel_agent_run(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<bool, AppError> {
    Ok(state.core.agents.cancel_run(&run_id))
}

#[tauri::command]
pub async fn list_agent_runs(
    state: State<'_, AppState>,
    agent_id: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<AgentRunRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(30);
    tokio::task::spawn_blocking(move || core.agents.list_runs(agent_id.as_deref(), lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
