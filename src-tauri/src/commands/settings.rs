use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::settings::AppSettings;
use tauri::State;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.core.settings.load()
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, AppError> {
    state.core.settings.save(&settings)
}

#[tauri::command]
pub fn reset_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.core.settings.reset_defaults()
}

#[tauri::command]
pub fn export_settings_json(state: State<'_, AppState>) -> Result<String, AppError> {
    state.core.settings.export_json()
}
