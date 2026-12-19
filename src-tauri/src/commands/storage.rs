use crate::state::AppState;
use chrono::Utc;
use juno_core::db::BackupInfo;
use juno_core::error::AppError;
use juno_core::files::StorageStats;
use tauri::State;

#[tauri::command]
pub fn get_storage_stats(state: State<'_, AppState>) -> Result<StorageStats, AppError> {
    state.core.files.storage_stats(state.core.db.path())
}

#[tauri::command]
pub fn create_backup(state: State<'_, AppState>) -> Result<BackupInfo, AppError> {
    state.core.db.backup_now()
}

#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupInfo>, AppError> {
    state.core.db.list_backups()
}

#[tauri::command]
pub fn vacuum_db(state: State<'_, AppState>) -> Result<(), AppError> {
    state.core.db.vacuum()
}

/// Produces a sanitized diagnostics snapshot containing zero secrets.
#[tauri::command]
pub fn export_diagnostics_json(state: State<'_, AppState>) -> Result<String, AppError> {
    let overview = state.core.shell_overview()?;
    let storage = state.core.files.storage_stats(state.core.db.path())?;
    let platform = state.platform.capabilities();
    let audit_check = state.core.audit.verify_chain()?;
    let settings = state.core.settings.load()?;

    let payload = serde_json::json!({
        "schema": "juno.diagnostics.v1",
        "exported_at": Utc::now().to_rfc3339(),
        "contains_secrets": false,
        "app_version": env!("CARGO_PKG_VERSION"),
        "platform": platform,
        "overview": overview,
        "storage": storage,
        "recovery": state.core.recovery,
        "audit_integrity": audit_check,
        "settings": settings,
    });
    let raw = serde_json::to_string_pretty(&payload)?;
    Ok(state.core.redactor.redact(&raw))
}
