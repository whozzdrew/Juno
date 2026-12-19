use crate::state::AppState;
use juno_core::ShellOverview;
use juno_core::analytics::AnalyticsSummary;
use juno_core::error::AppError;
use juno_core::platform::PlatformCapabilities;
use juno_core::recovery::RecoveryReport;
use juno_core::search::SearchHit;
use tauri::State;

#[tauri::command]
pub async fn get_shell_overview(state: State<'_, AppState>) -> Result<ShellOverview, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.shell_overview())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn get_platform_capabilities(
    state: State<'_, AppState>,
) -> Result<PlatformCapabilities, AppError> {
    let platform = state.platform.clone();
    tauri::async_runtime::spawn_blocking(move || platform.capabilities())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))
}

#[tauri::command]
pub fn get_recovery_report(state: State<'_, AppState>) -> RecoveryReport {
    state.core.recovery.clone()
}

#[tauri::command]
pub async fn search_global(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<SearchHit>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(20);
    tauri::async_runtime::spawn_blocking(move || core.search.search(&query, lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn get_analytics_summary(
    state: State<'_, AppState>,
    since_iso: Option<String>,
) -> Result<AnalyticsSummary, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.analytics.summary(since_iso.as_deref()))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
