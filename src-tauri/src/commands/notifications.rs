use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::notifications::NotificationItem;
use tauri::State;

#[tauri::command]
pub async fn list_notifications(
    state: State<'_, AppState>,
    category: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<NotificationItem>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(100);
    tauri::async_runtime::spawn_blocking(move || core.notifications.list(category.as_deref(), lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn unread_notifications_count(state: State<'_, AppState>) -> Result<u64, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.notifications.unread_count())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn mark_notification_read(
    state: State<'_, AppState>,
    notification_id: String,
) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.notifications.mark_read(&notification_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn mark_all_notifications_read(state: State<'_, AppState>) -> Result<u64, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.notifications.mark_all_read())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn dismiss_notification(
    state: State<'_, AppState>,
    notification_id: String,
) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.notifications.dismiss(&notification_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
