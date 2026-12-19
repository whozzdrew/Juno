use crate::state::AppState;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use juno_core::chat::{
    AttachmentRecord, ChatStreamChunk, ConversationFolder, ConversationRecord,
    CreateConversationInput, MessageRecord, SavedResponseRecord, SendMessageInput,
    SlashCommandMeta, UpdateConversationInput, slash_commands_catalog,
};
use juno_core::error::AppError;
use tauri::State;
use tauri::ipc::Channel;

#[tauri::command]
pub fn list_slash_commands() -> Vec<SlashCommandMeta> {
    slash_commands_catalog()
}

#[tauri::command]
pub async fn list_chat_folders(
    state: State<'_, AppState>,
) -> Result<Vec<ConversationFolder>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_folders())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_chat_folder(
    state: State<'_, AppState>,
    name: String,
    project_id: Option<String>,
) -> Result<ConversationFolder, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.create_folder(&name, project_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_chat_folder(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.delete_folder(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_conversations(
    state: State<'_, AppState>,
    project_id: Option<String>,
    include_archived: Option<bool>,
) -> Result<Vec<ConversationRecord>, AppError> {
    let core = state.core.clone();
    let inc = include_archived.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.list_conversations(project_id.as_deref(), inc)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_conversation(
    state: State<'_, AppState>,
    input: CreateConversationInput,
) -> Result<ConversationRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.create_conversation(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_conversation(
    state: State<'_, AppState>,
    input: UpdateConversationInput,
) -> Result<ConversationRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.update_conversation(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_conversation(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.delete_conversation(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<MessageRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_messages(&conversation_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn edit_message_content(
    state: State<'_, AppState>,
    message_id: String,
    content: String,
) -> Result<MessageRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.edit_message_content(&message_id, &content)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn branch_conversation(
    state: State<'_, AppState>,
    source_conversation_id: String,
    up_to_message_id: String,
    new_title: Option<String>,
) -> Result<ConversationRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.branch_conversation(
            &source_conversation_id,
            &up_to_message_id,
            new_title.as_deref(),
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn send_chat_message(
    state: State<'_, AppState>,
    input: SendMessageInput,
    on_chunk: Channel<ChatStreamChunk>,
) -> Result<MessageRecord, AppError> {
    state
        .core
        .chat
        .stream_reply(input, false, |chunk| {
            let _ = on_chunk.send(chunk);
        })
        .await
}

#[tauri::command]
pub async fn compare_chat_models(
    state: State<'_, AppState>,
    conversation_id: String,
    prompt: String,
    model_ids: Vec<String>,
) -> Result<Vec<MessageRecord>, AppError> {
    state
        .core
        .chat
        .compare_models(&conversation_id, &prompt, model_ids)
        .await
}

#[tauri::command]
pub async fn regenerate_chat_reply(
    state: State<'_, AppState>,
    input: SendMessageInput,
    on_chunk: Channel<ChatStreamChunk>,
) -> Result<MessageRecord, AppError> {
    state
        .core
        .chat
        .stream_reply(input, true, |chunk| {
            let _ = on_chunk.send(chunk);
        })
        .await
}

#[tauri::command]
pub fn stop_chat_stream(state: State<'_, AppState>, message_id: String) -> bool {
    state.core.chat.stop_stream(&message_id)
}

#[tauri::command]
pub async fn add_chat_attachment(
    state: State<'_, AppState>,
    conversation_id: String,
    filename: String,
    mime_type: String,
    data_base64: String,
) -> Result<AttachmentRecord, AppError> {
    let bytes = BASE64
        .decode(data_base64.trim())
        .map_err(|e| AppError::validation(format!("Invalid base64 attachment payload: {e}")))?;
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat
            .add_attachment(&conversation_id, &filename, &mime_type, &bytes)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_chat_attachments(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<AttachmentRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_attachments(&conversation_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_saved_responses(
    state: State<'_, AppState>,
) -> Result<Vec<SavedResponseRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_saved_responses())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_chat_response(
    state: State<'_, AppState>,
    conversation_id: Option<String>,
    message_id: Option<String>,
    title: String,
    content: String,
    tags: Vec<String>,
) -> Result<SavedResponseRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat
            .save_response(conversation_id, message_id, &title, &content, tags)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_saved_response(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.delete_saved_response(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn export_conversation_markdown(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<String, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.export_conversation_markdown(&conversation_id)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn export_conversation_json(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<String, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.export_conversation_json(&conversation_id)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
