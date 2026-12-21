use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::productivity::{
    CalendarEventRecord, CommAccountRecord, CommMessageRecord, ContactRecord,
    CreativeArtifactRecord, DailyBriefing, NoteRecord, ResearchClaimRecord, ResearchSessionRecord,
    ResearchSourceRecord, SaveArtifactInput, TaskRecord, WorkflowRecord, WorkflowRunRecord,
};
use serde_json::Value;
use tauri::State;

#[tauri::command]
pub async fn list_tasks(state: State<'_, AppState>) -> Result<Vec<TaskRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_tasks())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_task(
    state: State<'_, AppState>,
    title: String,
    description: Option<String>,
    priority: Option<String>,
    due_at: Option<String>,
    project_id: Option<String>,
) -> Result<TaskRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.productivity.create_task(
            &title,
            description.as_deref().unwrap_or(""),
            priority.as_deref().unwrap_or("medium"),
            due_at,
            project_id,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_task_status(
    state: State<'_, AppState>,
    id: String,
    status: String,
) -> Result<(), AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.update_task_status(&id, &status))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_calendar_events(
    state: State<'_, AppState>,
) -> Result<Vec<CalendarEventRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_calendar_events())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_calendar_event(
    state: State<'_, AppState>,
    title: String,
    starts_at: String,
    ends_at: String,
    location: Option<String>,
    description: Option<String>,
) -> Result<CalendarEventRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.productivity.create_calendar_event(
            &title,
            &starts_at,
            &ends_at,
            location.as_deref().unwrap_or(""),
            description.as_deref().unwrap_or(""),
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_notes(state: State<'_, AppState>) -> Result<Vec<NoteRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_notes())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_note(
    state: State<'_, AppState>,
    title: String,
    content: String,
    tags: Vec<String>,
) -> Result<NoteRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.create_note(&title, &content, tags))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_contacts(state: State<'_, AppState>) -> Result<Vec<ContactRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_contacts())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_contact(
    state: State<'_, AppState>,
    name: String,
    email: Option<String>,
    handle: Option<String>,
    organization: Option<String>,
) -> Result<ContactRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.productivity.create_contact(
            &name,
            email.as_deref().unwrap_or(""),
            handle.as_deref().unwrap_or(""),
            organization.as_deref().unwrap_or(""),
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn get_daily_briefing(state: State<'_, AppState>) -> Result<DailyBriefing, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.daily_briefing())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_comm_accounts(
    state: State<'_, AppState>,
) -> Result<Vec<CommAccountRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_comm_accounts())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn add_comm_account(
    state: State<'_, AppState>,
    provider: String,
    display_name: String,
    address: String,
    oauth_or_api_token: Option<String>,
) -> Result<CommAccountRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.productivity.add_comm_account(
            &provider,
            &display_name,
            &address,
            oauth_or_api_token.as_deref(),
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn queue_outbound_message(
    state: State<'_, AppState>,
    account_id: String,
    recipient: String,
    subject: String,
    body: String,
) -> Result<CommMessageRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.productivity
            .queue_outbound_message(&account_id, &recipient, &subject, &body)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_comm_messages(
    state: State<'_, AppState>,
) -> Result<Vec<CommMessageRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_comm_messages())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_research_sessions(
    state: State<'_, AppState>,
) -> Result<Vec<ResearchSessionRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_research_sessions())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_research_session(
    state: State<'_, AppState>,
    topic: String,
) -> Result<ResearchSessionRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.create_research_session(&topic))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn ingest_research_url(
    state: State<'_, AppState>,
    session_id: String,
    url: String,
) -> Result<ResearchSourceRecord, AppError> {
    state
        .core
        .productivity
        .ingest_research_url(&session_id, &url)
        .await
}

#[tauri::command]
pub async fn add_research_claim(
    state: State<'_, AppState>,
    session_id: String,
    source_id: Option<String>,
    claim_kind: String,
    statement: String,
) -> Result<ResearchClaimRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.productivity
            .add_research_claim(&session_id, source_id, &claim_kind, &statement)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_research_sources(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<ResearchSourceRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_research_sources(&session_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_research_claims(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<ResearchClaimRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_research_claims(&session_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_creative_artifact(
    state: State<'_, AppState>,
    input: SaveArtifactInput,
) -> Result<CreativeArtifactRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.save_creative_artifact(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_creative_artifacts(
    state: State<'_, AppState>,
) -> Result<Vec<CreativeArtifactRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_creative_artifacts())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_workflows(state: State<'_, AppState>) -> Result<Vec<WorkflowRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_workflows())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_workflow(
    state: State<'_, AppState>,
    id: Option<String>,
    name: String,
    description: Option<String>,
    trigger_kind: String,
    schedule_cron: Option<String>,
    steps: Vec<Value>,
    enabled: bool,
) -> Result<WorkflowRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.productivity.save_workflow(
            id,
            &name,
            description.as_deref().unwrap_or(""),
            &trigger_kind,
            schedule_cron,
            steps,
            enabled,
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn run_workflow(
    state: State<'_, AppState>,
    workflow_id: String,
) -> Result<WorkflowRunRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.run_workflow(&workflow_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_workflow_runs(
    state: State<'_, AppState>,
    workflow_id: String,
) -> Result<Vec<WorkflowRunRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.productivity.list_workflow_runs(&workflow_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
