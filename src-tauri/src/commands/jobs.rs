use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::jobs::BackgroundJob;
use tauri::State;

#[tauri::command]
pub async fn list_jobs(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<BackgroundJob>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(50);
    tauri::async_runtime::spawn_blocking(move || core.jobs.list(lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn cancel_job(state: State<'_, AppState>, job_id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.jobs.cancel(&job_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
