use crate::state::AppState;
use juno_core::chains::{
    CHAIN_NODE_CATALOG, ChainGraph, ChainNodeTypeMeta, ChainRecord, ChainRunRecord, SaveChainInput,
};
use juno_core::error::AppError;
use juno_core::swarms::{CreateSwarmInput, SwarmDetail, SwarmMessageRecord, SwarmRecord};
use serde_json::Value;
use tauri::State;

// ── Swarms ────────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn create_swarm(
    state: State<'_, AppState>,
    input: CreateSwarmInput,
) -> Result<SwarmDetail, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.swarms.create_swarm(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_swarms(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<SwarmRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(30);
    tokio::task::spawn_blocking(move || core.swarms.list_swarms(lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn get_swarm_detail(
    state: State<'_, AppState>,
    swarm_id: String,
) -> Result<SwarmDetail, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.swarms.get_detail(&swarm_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn run_swarm(
    state: State<'_, AppState>,
    swarm_id: String,
) -> Result<SwarmDetail, AppError> {
    state.core.swarms.run_swarm(&swarm_id).await
}

#[tauri::command]
pub async fn pause_swarm(state: State<'_, AppState>, swarm_id: String) -> Result<bool, AppError> {
    Ok(state.core.swarms.pause_swarm(&swarm_id))
}

#[tauri::command]
pub async fn resume_swarm(state: State<'_, AppState>, swarm_id: String) -> Result<bool, AppError> {
    Ok(state.core.swarms.resume_swarm(&swarm_id))
}

#[tauri::command]
pub async fn cancel_swarm(state: State<'_, AppState>, swarm_id: String) -> Result<bool, AppError> {
    Ok(state.core.swarms.cancel_swarm(&swarm_id))
}

#[tauri::command]
pub async fn post_swarm_message(
    state: State<'_, AppState>,
    swarm_id: String,
    room_id: Option<String>,
    content: String,
) -> Result<SwarmMessageRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.swarms.post_message(
            &swarm_id,
            room_id.as_deref(),
            None,
            None,
            None,
            "message",
            &content,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

// ── Chains ────────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn list_chain_node_catalog() -> Result<Vec<ChainNodeTypeMeta>, AppError> {
    Ok(CHAIN_NODE_CATALOG.to_vec())
}

#[tauri::command]
pub async fn list_chains(state: State<'_, AppState>) -> Result<Vec<ChainRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.chains.list_chains())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_chain(
    state: State<'_, AppState>,
    input: SaveChainInput,
) -> Result<ChainRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.chains.save_chain(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_chain(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.chains.delete_chain(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn generate_chain_from_nl(
    state: State<'_, AppState>,
    description: String,
) -> Result<ChainGraph, AppError> {
    state.core.chains.generate_from_nl(&description).await
}

#[tauri::command]
pub async fn run_chain(
    state: State<'_, AppState>,
    chain_id: String,
    input: Value,
) -> Result<ChainRunRecord, AppError> {
    state.core.chains.run_chain(&chain_id, input).await
}

#[tauri::command]
pub async fn list_chain_runs(
    state: State<'_, AppState>,
    chain_id: String,
    limit: Option<u32>,
) -> Result<Vec<ChainRunRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(20);
    tokio::task::spawn_blocking(move || core.chains.list_runs(&chain_id, lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
