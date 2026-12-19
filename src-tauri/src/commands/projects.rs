use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::projects::{CreateProjectInput, ProjectRecord, UpdateProjectInput};
use tauri::State;

#[tauri::command]
pub async fn list_projects(
    state: State<'_, AppState>,
    include_archived: Option<bool>,
) -> Result<Vec<ProjectRecord>, AppError> {
    let core = state.core.clone();
    let inc = include_archived.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || core.projects.list(inc))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_project(
    state: State<'_, AppState>,
    input: CreateProjectInput,
) -> Result<ProjectRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.projects.create(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_project(
    state: State<'_, AppState>,
    input: UpdateProjectInput,
) -> Result<ProjectRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.projects.update(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_project(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.projects.delete(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
