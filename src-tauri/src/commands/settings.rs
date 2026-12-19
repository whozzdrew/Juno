use crate::logging::LogStatus;
use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::settings::AppSettings;
use tauri::State;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.settings.load())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, AppError> {
    let core = state.core.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || core.settings.save(&settings))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))??;
    if let Err(err) = state.logging.apply_level(saved.advanced.log_level) {
        tracing::warn!(error = %err, "Failed to reload log filter after saving settings");
    }
    Ok(saved)
}

#[tauri::command]
pub async fn reset_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    let core = state.core.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || core.settings.reset_defaults())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))??;
    if let Err(err) = state.logging.apply_level(saved.advanced.log_level) {
        tracing::warn!(error = %err, "Failed to reload log filter after resetting settings");
    }
    Ok(saved)
}

#[tauri::command]
pub fn get_log_status(state: State<'_, AppState>) -> LogStatus {
    state.logging.status()
}

#[tauri::command]
pub async fn export_settings_json(state: State<'_, AppState>) -> Result<String, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let raw = core.settings.export_json()?;
        Ok(core.redactor.redact(&raw))
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
