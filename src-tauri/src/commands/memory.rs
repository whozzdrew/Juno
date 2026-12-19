use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::memory::{CreateMemoryInput, MemoryRecord, UpdateMemoryInput};
use tauri::State;

#[tauri::command]
pub async fn list_memories(
    state: State<'_, AppState>,
    scope: Option<String>,
    project_id: Option<String>,
    search_query: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<MemoryRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(100);
    tauri::async_runtime::spawn_blocking(move || {
        core.memory.list(
            scope.as_deref(),
            project_id.as_deref(),
            search_query.as_deref(),
            lim,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_memory(
    state: State<'_, AppState>,
    input: CreateMemoryInput,
) -> Result<MemoryRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.memory.create(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_memory(
    state: State<'_, AppState>,
    input: UpdateMemoryInput,
) -> Result<MemoryRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.memory.update(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_memory(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.memory.delete(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn export_memories_json(state: State<'_, AppState>) -> Result<String, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.memory.export_json())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
