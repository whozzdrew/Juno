use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::jobs::BackgroundJob;
use tauri::State;

#[tauri::command]
pub fn list_jobs(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<BackgroundJob>, AppError> {
    state.core.jobs.list(limit.unwrap_or(50))
}

#[tauri::command]
pub fn cancel_job(state: State<'_, AppState>, job_id: String) -> Result<(), AppError> {
    state.core.jobs.cancel(&job_id)
}
