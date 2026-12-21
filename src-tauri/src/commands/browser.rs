use crate::state::AppState;
use juno_core::browser::{
    BrowserBookmarkRecord, BrowserDownloadRecord, BrowserHistoryRecord, BrowserProfileRecord,
    BrowserTabRecord, CreateBrowserProfileInput, ExtractedPageData,
};
use juno_core::error::AppError;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
pub async fn list_browser_profiles(
    state: State<'_, AppState>,
) -> Result<Vec<BrowserProfileRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.list_profiles())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_browser_profile(
    state: State<'_, AppState>,
    input: CreateBrowserProfileInput,
) -> Result<BrowserProfileRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.create_profile(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_browser_profile_domains(
    state: State<'_, AppState>,
    profile_id: String,
    allowed_domains: Vec<String>,
    denied_domains: Vec<String>,
    cdp_endpoint: Option<String>,
) -> Result<BrowserProfileRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.browser.update_profile_domains(
            &profile_id,
            allowed_domains,
            denied_domains,
            cdp_endpoint,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_browser_tabs(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<Vec<BrowserTabRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.list_tabs(&profile_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn open_browser_tab(
    state: State<'_, AppState>,
    profile_id: String,
    url: Option<String>,
) -> Result<BrowserTabRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.open_tab(&profile_id, url.as_deref()))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn navigate_browser_tab(
    state: State<'_, AppState>,
    tab_id: String,
    url: String,
) -> Result<BrowserTabRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.navigate_tab(&tab_id, &url))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn close_browser_tab(state: State<'_, AppState>, tab_id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.close_tab(&tab_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

/// Opens an untrusted web URL in a dedicated secondary Tauri `WebviewWindow` with ZERO
/// privileged Juno IPC capabilities (capabilities/default.json is scoped strictly to `main`).
#[tauri::command]
pub async fn open_browser_webview_window(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
    url: String,
) -> Result<(), AppError> {
    let parsed = state
        .core
        .browser
        .validate_navigation_url(&profile_id, &url)?;
    let label = format!("browser-{}", uuid::Uuid::now_v7().simple());
    let parsed_tauri = tauri::Url::parse(parsed.as_str())
        .map_err(|e| AppError::validation(format!("Invalid URL: {e}")))?;

    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(parsed_tauri))
        .title(format!(
            "Juno Browser — {}",
            parsed.host_str().unwrap_or("")
        ))
        .inner_size(1100.0, 760.0)
        .build()
        .map_err(|e| AppError::internal(format!("Failed to open browser webview: {e}")))?;
    Ok(())
}

#[tauri::command]
pub async fn list_browser_bookmarks(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<Vec<BrowserBookmarkRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.list_bookmarks(&profile_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn add_browser_bookmark(
    state: State<'_, AppState>,
    profile_id: String,
    title: String,
    url: String,
    folder: Option<String>,
) -> Result<BrowserBookmarkRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.browser
            .add_bookmark(&profile_id, &title, &url, folder.as_deref())
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_browser_bookmark(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.delete_bookmark(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_browser_history(
    state: State<'_, AppState>,
    profile_id: String,
    limit: Option<u32>,
) -> Result<Vec<BrowserHistoryRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(50);
    tokio::task::spawn_blocking(move || core.browser.list_history(&profile_id, lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_browser_downloads(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<Vec<BrowserDownloadRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.browser.list_downloads(&profile_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn extract_browser_page_dom(
    state: State<'_, AppState>,
    profile_id: String,
    url: String,
) -> Result<ExtractedPageData, AppError> {
    state.core.browser.extract_page_dom(&profile_id, &url).await
}

#[tauri::command]
pub async fn download_browser_url(
    state: State<'_, AppState>,
    profile_id: String,
    url: String,
) -> Result<BrowserDownloadRecord, AppError> {
    state.core.browser.download_url(&profile_id, &url).await
}

#[tauri::command]
pub async fn request_browser_form_submit_approval(
    state: State<'_, AppState>,
    profile_id: String,
    url: String,
    field_names: Vec<String>,
) -> Result<String, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.browser
            .request_form_submit_approval(&profile_id, &url, &field_names)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
