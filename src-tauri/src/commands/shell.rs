use crate::state::AppState;
use juno_core::ShellOverview;
use juno_core::analytics::AnalyticsSummary;
use juno_core::error::AppError;
use juno_core::platform::PlatformCapabilities;
use juno_core::recovery::RecoveryReport;
use juno_core::search::SearchHit;
use tauri::State;

#[tauri::command]
pub fn get_shell_overview(state: State<'_, AppState>) -> Result<ShellOverview, AppError> {
    state.core.shell_overview()
}

#[tauri::command]
pub fn get_platform_capabilities(state: State<'_, AppState>) -> PlatformCapabilities {
    state.platform.capabilities()
}

#[tauri::command]
pub fn get_recovery_report(state: State<'_, AppState>) -> RecoveryReport {
    state.core.recovery.clone()
}

#[tauri::command]
pub fn search_global(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<SearchHit>, AppError> {
    state.core.search.search(&query, limit.unwrap_or(20))
}

#[tauri::command]
pub fn get_analytics_summary(
    state: State<'_, AppState>,
    since_iso: Option<String>,
) -> Result<AnalyticsSummary, AppError> {
    state.core.analytics.summary(since_iso.as_deref())
}
