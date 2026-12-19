use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::providers::{
    AddManualModelInput, CreateProviderInput, ModelRecord, ProviderRecord, ProviderTestResult,
    UpdateProviderInput,
};
use juno_core::router::{RouteDecision, RouteRequest, RouterConfig};
use tauri::State;

#[tauri::command]
pub async fn list_providers(state: State<'_, AppState>) -> Result<Vec<ProviderRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.list_providers())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_provider(
    state: State<'_, AppState>,
    input: CreateProviderInput,
) -> Result<ProviderRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.create_provider(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_provider(
    state: State<'_, AppState>,
    input: UpdateProviderInput,
) -> Result<ProviderRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.update_provider(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_provider(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.delete_provider(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn test_provider_connection(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<ProviderTestResult, AppError> {
    state.core.providers.test_and_discover(&provider_id).await
}

#[tauri::command]
pub async fn list_models(
    state: State<'_, AppState>,
    provider_id: Option<String>,
) -> Result<Vec<ModelRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.list_models(provider_id.as_deref()))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn add_manual_model(
    state: State<'_, AppState>,
    input: AddManualModelInput,
) -> Result<ModelRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.add_manual_model(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn set_default_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.set_default_model(&model_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_model(state: State<'_, AppState>, model_id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.providers.delete_model(&model_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn get_router_config(state: State<'_, AppState>) -> Result<RouterConfig, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.router.get_config())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_router_config(
    state: State<'_, AppState>,
    default_model_id: Option<String>,
    fallback_chain: Vec<String>,
    prefer_local: bool,
    max_cost_per_mtok: Option<f64>,
) -> Result<RouterConfig, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.router.save_config(
            default_model_id,
            fallback_chain,
            prefer_local,
            max_cost_per_mtok,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn preview_route(
    state: State<'_, AppState>,
    req: RouteRequest,
) -> Result<RouteDecision, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.router.select(&req))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
