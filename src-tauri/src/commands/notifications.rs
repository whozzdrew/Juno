use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::notifications::NotificationItem;
use tauri::State;

#[tauri::command]
pub fn list_notifications(
    state: State<'_, AppState>,
    category: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<NotificationItem>, AppError> {
    state
        .core
        .notifications
        .list(category.as_deref(), limit.unwrap_or(100))
}

#[tauri::command]
pub fn unread_notifications_count(state: State<'_, AppState>) -> Result<u64, AppError> {
    state.core.notifications.unread_count()
}

#[tauri::command]
pub fn mark_notification_read(
    state: State<'_, AppState>,
    notification_id: String,
) -> Result<(), AppError> {
    state.core.notifications.mark_read(&notification_id)
}

#[tauri::command]
pub fn mark_all_notifications_read(state: State<'_, AppState>) -> Result<u64, AppError> {
    state.core.notifications.mark_all_read()
}

#[tauri::command]
pub fn dismiss_notification(
    state: State<'_, AppState>,
    notification_id: String,
) -> Result<(), AppError> {
    state.core.notifications.dismiss(&notification_id)
}
