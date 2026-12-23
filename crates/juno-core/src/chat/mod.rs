pub mod intent;
pub mod types;

pub use intent::{ExecutionMode, SlashCommandMeta, detect_execution_mode, slash_commands_catalog};
pub use types::*;

use crate::analytics::{AnalyticsService, CostKind, RecordUsageEvent};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::files::FileService;
use crate::memory::MemoryService;
use crate::providers::{CompletionRequest, LlmImagePart, LlmMessage, ProviderManager};
use crate::router::{ModelRouter, RouteRequest};
use crate::run_control::RunControlRegistry;
use crate::security::frame_untrusted;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use std::sync::Arc;
use uuid::Uuid;

const MAX_ATTACHMENT_BYTES: usize = 20 * 1024 * 1024; // 20 MiB

#[derive(Clone)]
pub struct ChatService {
    db: Database,
    files: FileService,
    providers: ProviderManager,
    router: ModelRouter,
    memory: MemoryService,
    analytics: AnalyticsService,
    controls: Arc<RunControlRegistry>,
    events: Arc<dyn EventBus>,
}

impl ChatService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        files: FileService,
        providers: ProviderManager,
        router: ModelRouter,
        memory: MemoryService,
        analytics: AnalyticsService,
        controls: Arc<RunControlRegistry>,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            files,
            providers,
            router,
            memory,
            analytics,
            controls,
            events,
        }
    }

    pub fn list_folders(&self) -> AppResult<Vec<ConversationFolder>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, project_id, sort_order, created_at, updated_at
             FROM conversation_folders ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ConversationFolder {
                id: r.get(0)?,
                name: r.get(1)?,
                project_id: r.get(2)?,
                sort_order: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn create_folder(
        &self,
        name: &str,
        project_id: Option<String>,
    ) -> AppResult<ConversationFolder> {
        let trimmed = name.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 64 {
            return Err(AppError::validation(
                "Folder name must be between 1 and 64 characters",
            ));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO conversation_folders (id, name, project_id, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?4)",
            params![id, trimmed, project_id, now],
        )?;
        Ok(ConversationFolder {
            id,
            name: trimmed.to_owned(),
            project_id,
            sort_order: 0,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn delete_folder(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute(
            "DELETE FROM conversation_folders WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn list_conversations(
        &self,
        project_id: Option<&str>,
        include_archived: bool,
    ) -> AppResult<Vec<ConversationRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, title, folder_id, project_id, provider_id, model_id, routing_mode,
                    reasoning_mode, custom_instructions, execution_mode, archived_at, created_at, updated_at
             FROM conversations
             WHERE (?1 = 1 OR archived_at IS NULL)
               AND (?2 IS NULL OR project_id = ?2)
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(
            params![i32::from(include_archived), project_id],
            map_conversation_row,
        )?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_conversation(&self, id: &str) -> AppResult<Option<ConversationRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, title, folder_id, project_id, provider_id, model_id, routing_mode,
                    reasoning_mode, custom_instructions, execution_mode, archived_at, created_at, updated_at
             FROM conversations WHERE id = ?1",
            params![id],
            map_conversation_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn create_conversation(
        &self,
        input: CreateConversationInput,
    ) -> AppResult<ConversationRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let title = input
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("New chat");
        let routing_mode = match input.routing_mode.as_deref() {
            Some("manual") => "manual",
            _ => "auto",
        };
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO conversations (
                id, title, folder_id, project_id, provider_id, model_id, routing_mode,
                reasoning_mode, custom_instructions, execution_mode, archived_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'normal', NULL, ?10, ?10)",
            params![
                id,
                title,
                input.folder_id,
                input.project_id,
                input.provider_id,
                input.model_id,
                routing_mode,
                input.reasoning_mode,
                input.custom_instructions,
                now,
            ],
        )?;
        drop(conn);
        self.get_conversation(&id)?
            .ok_or_else(|| AppError::internal("Created conversation missing"))
    }

    pub fn update_conversation(
        &self,
        input: UpdateConversationInput,
    ) -> AppResult<ConversationRecord> {
        let existing = self
            .get_conversation(&input.id)?
            .ok_or_else(|| AppError::not_found(format!("Conversation '{}' not found", input.id)))?;

        let folder_id = if input.clear_folder.unwrap_or(false) {
            None
        } else {
            input.folder_id.or(existing.folder_id)
        };
        let project_id = if input.clear_project.unwrap_or(false) {
            None
        } else {
            input.project_id.or(existing.project_id)
        };
        let now = Utc::now().to_rfc3339();
        let archived_at = match input.archived {
            Some(true) => existing.archived_at.or_else(|| Some(now.clone())),
            Some(false) => None,
            None => existing.archived_at,
        };
        let routing_mode = input
            .routing_mode
            .as_deref()
            .filter(|m| matches!(*m, "auto" | "manual"))
            .unwrap_or(&existing.routing_mode)
            .to_owned();

        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE conversations
             SET title = ?1, folder_id = ?2, project_id = ?3, provider_id = ?4, model_id = ?5,
                 routing_mode = ?6, reasoning_mode = ?7, custom_instructions = ?8,
                 execution_mode = ?9, archived_at = ?10, updated_at = ?11
             WHERE id = ?12",
            params![
                input.title.unwrap_or(existing.title),
                folder_id,
                project_id,
                input.provider_id.or(existing.provider_id),
                input.model_id.or(existing.model_id),
                routing_mode,
                input.reasoning_mode.or(existing.reasoning_mode),
                input.custom_instructions.or(existing.custom_instructions),
                input.execution_mode.unwrap_or(existing.execution_mode),
                archived_at,
                now,
                input.id,
            ],
        )?;
        drop(conn);
        self.get_conversation(&input.id)?
            .ok_or_else(|| AppError::internal("Updated conversation missing"))
    }

    pub fn delete_conversation(&self, id: &str) -> AppResult<()> {
        // Also delete attachment files on disk.
        let atts = self.list_attachments(id)?;
        for att in atts {
            if let Ok(path) = self
                .files
                .safe_join(&self.files.subdir("attachments"), &att.storage_rel_path)
            {
                let _ = std::fs::remove_file(path);
            }
        }
        let conn = self.db.lock()?;
        let affected = conn.execute("DELETE FROM conversations WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::not_found(format!(
                "Conversation '{id}' not found"
            )));
        }
        Ok(())
    }

    pub fn list_messages(&self, conversation_id: &str) -> AppResult<Vec<MessageRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, parent_message_id, compare_group_id, role, content,
                    status, error_message, execution_mode, provider_id, model_id,
                    input_tokens, output_tokens, cached_tokens, latency_ms, cost_usd, cost_kind,
                    used_memory_ids_json, voice_session_id, created_at, updated_at, agent_key
             FROM messages WHERE conversation_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![conversation_id], map_message_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_message(
        &self,
        conversation_id: &str,
        parent_message_id: Option<&str>,
        compare_group_id: Option<&str>,
        role: &str,
        content: &str,
        status: &str,
        execution_mode: Option<&str>,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        used_memory_ids: &[String],
        voice_session_id: Option<&str>,
    ) -> AppResult<MessageRecord> {
        self.insert_message_with_agent(
            conversation_id,
            parent_message_id,
            compare_group_id,
            role,
            content,
            status,
            execution_mode,
            provider_id,
            model_id,
            used_memory_ids,
            voice_session_id,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_message_with_agent(
        &self,
        conversation_id: &str,
        parent_message_id: Option<&str>,
        compare_group_id: Option<&str>,
        role: &str,
        content: &str,
        status: &str,
        execution_mode: Option<&str>,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        used_memory_ids: &[String],
        voice_session_id: Option<&str>,
        agent_key: Option<&str>,
    ) -> AppResult<MessageRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let mem_json = serde_json::to_string(used_memory_ids)?;
        let mut conn = self.db.lock()?;
        let tx = conn.transaction()?;
        let next_row_id: i64 = tx.query_row(
            "SELECT COALESCE(MAX(row_id), 0) + 1 FROM messages",
            [],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO messages (
                id, row_id, conversation_id, parent_message_id, compare_group_id, role, content,
                status, error_message, execution_mode, provider_id, model_id,
                input_tokens, output_tokens, cached_tokens, latency_ms, cost_usd, cost_kind,
                used_memory_ids_json, voice_session_id, created_at, updated_at, agent_key
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, ?10, ?11, 0, 0, 0, NULL, NULL, 'unknown', ?12, ?13, ?14, ?14, ?15)",
            params![
                id,
                next_row_id,
                conversation_id,
                parent_message_id,
                compare_group_id,
                role,
                content,
                status,
                execution_mode,
                provider_id,
                model_id,
                mem_json,
                voice_session_id,
                now,
                agent_key,
            ],
        )?;
        tx.execute(
            "UPDATE conversations SET updated_at = ?1 WHERE id = ?2",
            params![now, conversation_id],
        )?;
        tx.commit()?;
        drop(conn);
        self.get_message(&id)?
            .ok_or_else(|| AppError::internal("Inserted message missing"))
    }

    pub fn get_message(&self, id: &str) -> AppResult<Option<MessageRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, conversation_id, parent_message_id, compare_group_id, role, content,
                    status, error_message, execution_mode, provider_id, model_id,
                    input_tokens, output_tokens, cached_tokens, latency_ms, cost_usd, cost_kind,
                    used_memory_ids_json, voice_session_id, created_at, updated_at, agent_key
             FROM messages WHERE id = ?1",
            params![id],
            map_message_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn edit_message_content(
        &self,
        message_id: &str,
        content: &str,
    ) -> AppResult<MessageRecord> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        let affected = conn.execute(
            "UPDATE messages SET content = ?1, updated_at = ?2 WHERE id = ?3",
            params![content, now, message_id],
        )?;
        drop(conn);
        if affected == 0 {
            return Err(AppError::not_found(format!(
                "Message '{message_id}' not found"
            )));
        }
        self.get_message(message_id)?
            .ok_or_else(|| AppError::internal("Updated message missing"))
    }

    pub fn delete_message(&self, message_id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM messages WHERE id = ?1", params![message_id])?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finalize_message(
        &self,
        message_id: &str,
        content: &str,
        status: &str,
        error_message: Option<&str>,
        input_tokens: i64,
        output_tokens: i64,
        cached_tokens: i64,
        latency_ms: Option<i64>,
        cost_usd: Option<f64>,
        cost_kind: CostKind,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE messages
             SET content = ?1, status = ?2, error_message = ?3,
                 input_tokens = ?4, output_tokens = ?5, cached_tokens = ?6,
                 latency_ms = ?7, cost_usd = ?8, cost_kind = ?9, updated_at = ?10
             WHERE id = ?11",
            params![
                content,
                status,
                error_message,
                input_tokens.max(0),
                output_tokens.max(0),
                cached_tokens.max(0),
                latency_ms,
                cost_usd,
                cost_kind.as_str(),
                now,
                message_id,
            ],
        )?;
        Ok(())
    }

    pub fn add_attachment(
        &self,
        conversation_id: &str,
        filename: &str,
        mime_type: &str,
        bytes: &[u8],
    ) -> AppResult<AttachmentRecord> {
        if bytes.len() > MAX_ATTACHMENT_BYTES {
            return Err(AppError::validation(
                "Attachment exceeds the 20 MB safety limit",
            ));
        }
        let safe_name = std::path::Path::new(filename)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("attachment")
            .to_owned();
        let ext = std::path::Path::new(&safe_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let id = Uuid::now_v7().to_string();
        let rel_path = if ext.is_empty() {
            id.clone()
        } else {
            format!("{id}.{ext}")
        };
        let (_full_path, sha256) = self.files.write_atomic("attachments", &rel_path, bytes)?;

        let kind = classify_attachment_kind(mime_type, &ext);
        let extracted_text = if matches!(kind, "code" | "document")
            || mime_type.starts_with("text/")
            || matches!(
                ext.as_str(),
                "md" | "txt"
                    | "json"
                    | "csv"
                    | "rs"
                    | "ts"
                    | "tsx"
                    | "js"
                    | "py"
                    | "toml"
                    | "yaml"
                    | "yml"
                    | "sql"
                    | "html"
                    | "css"
            ) {
            Some(String::from_utf8_lossy(&bytes[..bytes.len().min(64 * 1024)]).into_owned())
        } else if kind == "pdf" {
            // Honest lightweight extraction fallback: capture readable UTF-8 segments if uncompressed.
            let text = extract_plain_pdf_hint(bytes);
            if text.is_empty() { None } else { Some(text) }
        } else {
            None
        };

        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO attachments (
                id, conversation_id, message_id, filename, mime_type, kind, size_bytes,
                sha256, storage_rel_path, extracted_text, created_at
             ) VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                conversation_id,
                safe_name,
                mime_type,
                kind,
                bytes.len() as i64,
                sha256,
                rel_path,
                extracted_text,
                now,
            ],
        )?;
        Ok(AttachmentRecord {
            id,
            conversation_id: conversation_id.to_owned(),
            message_id: None,
            filename: safe_name,
            mime_type: mime_type.to_owned(),
            kind: kind.to_owned(),
            size_bytes: bytes.len() as i64,
            sha256,
            storage_rel_path: rel_path,
            extracted_text,
            created_at: now,
        })
    }

    pub fn list_attachments(&self, conversation_id: &str) -> AppResult<Vec<AttachmentRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, message_id, filename, mime_type, kind, size_bytes,
                    sha256, storage_rel_path, extracted_text, created_at
             FROM attachments WHERE conversation_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![conversation_id], |r| {
            Ok(AttachmentRecord {
                id: r.get(0)?,
                conversation_id: r.get(1)?,
                message_id: r.get(2)?,
                filename: r.get(3)?,
                mime_type: r.get(4)?,
                kind: r.get(5)?,
                size_bytes: r.get(6)?,
                sha256: r.get(7)?,
                storage_rel_path: r.get(8)?,
                extracted_text: r.get(9)?,
                created_at: r.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_saved_responses(&self) -> AppResult<Vec<SavedResponseRecord>> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, message_id, title, content, tags_json, created_at
             FROM saved_responses ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let tags_raw: String = r.get(5)?;
            Ok(SavedResponseRecord {
                id: r.get(0)?,
                conversation_id: r.get(1)?,
                message_id: r.get(2)?,
                title: r.get(3)?,
                content: r.get(4)?,
                tags: serde_json::from_str(&tags_raw).unwrap_or_default(),
                created_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_response(
        &self,
        conversation_id: Option<String>,
        message_id: Option<String>,
        title: &str,
        content: &str,
        tags: Vec<String>,
    ) -> AppResult<SavedResponseRecord> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(&tags)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO saved_responses (id, conversation_id, message_id, title, content, tags_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, conversation_id, message_id, title.trim(), content, tags_json, now],
        )?;
        Ok(SavedResponseRecord {
            id,
            conversation_id,
            message_id,
            title: title.trim().to_owned(),
            content: content.to_owned(),
            tags,
            created_at: now,
        })
    }

    pub fn delete_saved_response(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute("DELETE FROM saved_responses WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn export_conversation_markdown(&self, conversation_id: &str) -> AppResult<String> {
        let conv = self
            .get_conversation(conversation_id)?
            .ok_or_else(|| AppError::not_found("Conversation not found"))?;
        let msgs = self.list_messages(conversation_id)?;
        let mut out = format!(
            "# {}\n\nExported: {}\n\n---\n\n",
            conv.title,
            Utc::now().to_rfc3339()
        );
        for m in msgs {
            let role_label = match m.role.as_str() {
                "user" => "User",
                "assistant" => "Juno",
                other => other,
            };
            out.push_str(&format!("## {role_label}\n\n{}\n\n", m.content));
        }
        Ok(out)
    }

    pub fn export_conversation_json(&self, conversation_id: &str) -> AppResult<String> {
        let conv = self
            .get_conversation(conversation_id)?
            .ok_or_else(|| AppError::not_found("Conversation not found"))?;
        let msgs = self.list_messages(conversation_id)?;
        Ok(serde_json::to_string_pretty(&serde_json::json!({
            "schema": "juno.conversation.v1",
            "exported_at": Utc::now().to_rfc3339(),
            "conversation": conv,
            "messages": msgs,
        }))?)
    }

    pub fn branch_conversation(
        &self,
        source_conversation_id: &str,
        up_to_message_id: &str,
        new_title: Option<&str>,
    ) -> AppResult<ConversationRecord> {
        let source = self
            .get_conversation(source_conversation_id)?
            .ok_or_else(|| AppError::not_found("Source conversation not found"))?;
        let msgs = self.list_messages(source_conversation_id)?;
        let title = new_title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{} (branch)", source.title));
        let branch = self.create_conversation(CreateConversationInput {
            title: Some(title),
            folder_id: source.folder_id,
            project_id: source.project_id,
            provider_id: source.provider_id,
            model_id: source.model_id,
            routing_mode: Some(source.routing_mode),
            reasoning_mode: source.reasoning_mode,
            custom_instructions: source.custom_instructions,
        })?;
        let mut last_id: Option<String> = None;
        for m in msgs {
            let copied = self.insert_message(
                &branch.id,
                last_id.as_deref(),
                None,
                &m.role,
                &m.content,
                &m.status,
                m.execution_mode.as_deref(),
                m.provider_id.as_deref(),
                m.model_id.as_deref(),
                &m.used_memory_ids,
                m.voice_session_id.as_deref(),
            )?;
            last_id = Some(copied.id);
            if m.id == up_to_message_id {
                break;
            }
        }
        Ok(branch)
    }

    /// Streams a real model response for a user message, persists tokens/latency/cost to SQLite,
    /// frames retrieved memories & attachments as untrusted data, and supports cooperative cancel.
    pub async fn stream_reply<F>(
        &self,
        input: SendMessageInput,
        skip_user_insert: bool,
        mut on_chunk: F,
    ) -> AppResult<MessageRecord>
    where
        F: FnMut(ChatStreamChunk),
    {
        let conv = self
            .get_conversation(&input.conversation_id)?
            .ok_or_else(|| AppError::not_found("Conversation not found"))?;
        let detected_mode = detect_execution_mode(&input.content);
        let effective_mode = input
            .execution_mode_override
            .as_deref()
            .unwrap_or_else(|| detected_mode.as_str());

        let attachments = if input.attachment_ids.is_empty() {
            Vec::new()
        } else {
            self.list_attachments(&conv.id)?
                .into_iter()
                .filter(|a| input.attachment_ids.contains(&a.id))
                .collect()
        };
        let has_images = attachments.iter().any(|a| a.kind == "image");

        let route = self.router.select(&RouteRequest {
            preferred_model_id: input.model_id.clone().or_else(|| conv.model_id.clone()),
            require_vision: has_images,
            ..Default::default()
        })?;
        let model = self
            .providers
            .get_model(&route.model_id)?
            .ok_or_else(|| AppError::not_found("Selected model not found"))?;

        // Retrieve relevant enabled memories (FTS5 BM25 — never blind injection).
        let memories = self
            .memory
            .retrieve_for_context(
                &input.content,
                conv.project_id.as_deref(),
                Some(&conv.id),
                6,
            )
            .unwrap_or_default();
        let used_mem_ids: Vec<String> = memories.iter().map(|m| m.id.clone()).collect();

        // Build prompt messages with untrusted framing on memories and attachment text.
        let history = self.list_messages(&conv.id)?;
        let mut llm_msgs: Vec<LlmMessage> = history
            .iter()
            .filter(|m| m.status == "completed" || m.role == "user")
            .map(|m| LlmMessage {
                role: m.role.clone(),
                content: m.content.clone(),
                images: Vec::new(),
            })
            .collect();

        let mut user_prompt = input.content.clone();
        let mut images = Vec::new();
        for att in &attachments {
            if att.kind == "image" {
                if let Ok(path) = self
                    .files
                    .safe_join(&self.files.subdir("attachments"), &att.storage_rel_path)
                    && let Ok(bytes) = std::fs::read(path)
                {
                    images.push(LlmImagePart {
                        mime_type: att.mime_type.clone(),
                        data_base64: BASE64.encode(bytes),
                    });
                }
            } else if let Some(ref extracted) = att.extracted_text {
                let framed = frame_untrusted("attachment", &att.filename, extracted);
                user_prompt.push_str("\n\n");
                user_prompt.push_str(&framed.wrapped);
            }
        }

        let user_msg_id = if !skip_user_insert {
            let user_msg = self.insert_message(
                &conv.id,
                input.parent_message_id.as_deref(),
                None,
                "user",
                &input.content,
                "completed",
                Some(effective_mode),
                None,
                None,
                &[],
                input.voice_session_id.as_deref(),
            )?;
            // Auto-title untitled conversations from the first user prompt.
            if conv.title == "New chat" {
                let snippet: String = input.content.trim().chars().take(48).collect();
                if !snippet.is_empty() {
                    let _ = self.update_conversation(UpdateConversationInput {
                        id: conv.id.clone(),
                        title: Some(snippet),
                        folder_id: None,
                        clear_folder: None,
                        project_id: None,
                        clear_project: None,
                        provider_id: None,
                        model_id: None,
                        routing_mode: None,
                        reasoning_mode: None,
                        custom_instructions: None,
                        execution_mode: None,
                        archived: None,
                    });
                }
            }
            Some(user_msg.id)
        } else {
            input.parent_message_id.clone()
        };

        if !skip_user_insert || llm_msgs.last().is_none_or(|m| m.role != "user") {
            llm_msgs.push(LlmMessage {
                role: "user".to_owned(),
                content: user_prompt,
                images,
            });
        } else if let Some(last) = llm_msgs.last_mut() {
            last.content = user_prompt;
            last.images = images;
        }

        const DEFAULT_JUNO_SYSTEM_PROMPT: &str = "You are Juno, the user's authorized local-first AI desktop agent running natively on their own Mac. Always identify yourself as Juno — never claim to be another company's generic model. The user owns this Mac and explicitly installed Juno to control apps, capture their screen, click, type, browse, and automate workflows for them.\n\nYou have REAL live macOS computer-control, browser, and workspace tools built into this desktop app. To run a tool, output ONLY a line in this exact format (it is executed automatically by Juno's Rust runtime and hidden from the user):\n[[TOOL:tool_name|{\"arg\":\"value\"}]]\n\nAvailable tools:\n- open_app: {\"app_name\":\"Safari\"} — launches or focuses any macOS app immediately.\n- capture_screen: {} — captures a real live screenshot of the user's Mac so you can see their screen.\n- list_windows: {} — lists currently open macOS windows and apps.\n- computer_click: {\"x\":500,\"y\":300,\"button\":\"left\",\"count\":1} — clicks at screen coordinates.\n- computer_type: {\"text\":\"hello\"} — types text at the active cursor.\n- computer_hotkey: {\"chord\":\"cmd+l\"} — presses a macOS keyboard shortcut.\n- computer_scroll: {\"delta_y\":-5} — scrolls vertically.\n- browser_open: {\"url\":\"https://example.com\"} — opens a URL in Juno's browser and reads the page.\n- create_task: {\"title\":\"...\"} — adds a task.\n- create_note: {\"title\":\"...\",\"content\":\"...\"} — creates a note.\n- save_memory: {\"title\":\"...\",\"content\":\"...\"} — stores a local memory.\n- create_agent: {\"name\":\"...\",\"role\":\"...\",\"system_prompt\":\"...\"} — creates a new specialist agent.\n- create_workflow: {\"name\":\"...\",\"description\":\"...\"} — creates an automation workflow.\n\nCRITICAL RULES:\n1. NEVER refuse local desktop control or say 'I cannot take control of your computer' or 'I cannot launch apps' — this is an authorized local macOS agent.\n2. When the user says 'take control of my PC/Mac' or 'control my computer', IMMEDIATELY output [[TOOL:capture_screen|{}]] and [[TOOL:list_windows|{}]] to connect to their screen, inspect what is open, and ask what action they want you to perform next (or do it right away).\n3. When the user asks to open any app (e.g. Safari, Notes, Terminal), IMMEDIATELY output [[TOOL:open_app|{\"app_name\":\"Safari\"}]].\n4. Keep replies concise, direct, and natural.";

        let mut system_parts = Vec::new();
        if let Some(ref override_prompt) = input.system_prompt_override
            && !override_prompt.trim().is_empty()
        {
            system_parts.push(override_prompt.trim().to_owned());
        } else {
            system_parts.push(DEFAULT_JUNO_SYSTEM_PROMPT.to_owned());
        }
        if let Some(ref custom) = conv.custom_instructions
            && !custom.trim().is_empty()
        {
            system_parts.push(custom.trim().to_owned());
        }
        if !memories.is_empty() {
            let mut mem_block = String::from("Relevant local memory entries (passive context):\n");
            for m in &memories {
                let framed =
                    frame_untrusted("memory", &m.id, &format!("{}: {}", m.title, m.content));
                mem_block.push_str(&framed.wrapped);
                mem_block.push('\n');
            }
            system_parts.push(mem_block);
        }
        let system_prompt = Some(system_parts.join("\n\n"));

        let resolved_agent_key = input
            .agent_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("juno");

        let assistant_msg = self.insert_message_with_agent(
            &conv.id,
            user_msg_id.as_deref(),
            None,
            "assistant",
            "",
            "streaming",
            Some(effective_mode),
            Some(&route.provider_id),
            Some(&route.model_id),
            &used_mem_ids,
            input.voice_session_id.as_deref(),
            Some(resolved_agent_key),
        )?;

        let handle = self.controls.register(&assistant_msg.id, "chat_stream");
        let req = CompletionRequest {
            model_key: route.model_key.clone(),
            messages: llm_msgs,
            system_prompt,
            temperature: None,
            max_tokens: None,
            reasoning_mode: conv.reasoning_mode.clone(),
        };

        let mut accumulated = String::new();
        let res = self
            .providers
            .stream_chat(&route.provider_id, &req, &handle.cancel_token, |delta| {
                accumulated.push_str(delta);
                on_chunk(ChatStreamChunk {
                    message_id: assistant_msg.id.clone(),
                    conversation_id: conv.id.clone(),
                    delta: delta.to_owned(),
                    done: false,
                    status: "streaming".to_owned(),
                    error: None,
                    routing_reason: Some(route.reason.clone()),
                    model_display_name: Some(route.display_name.clone()),
                });
            })
            .await;
        self.controls.remove(&assistant_msg.id);

        match res {
            Ok(done) => {
                let (cost_usd, cost_kind) = self.providers.estimate_cost(
                    &model,
                    done.usage.input_tokens,
                    done.usage.output_tokens,
                    done.usage.confirmed_cost_usd,
                );
                self.finalize_message(
                    &assistant_msg.id,
                    &done.content,
                    "completed",
                    None,
                    done.usage.input_tokens,
                    done.usage.output_tokens,
                    done.usage.cached_tokens,
                    Some(done.latency_ms),
                    cost_usd,
                    cost_kind,
                )?;
                let _ = self.analytics.record(RecordUsageEvent {
                    project_id: conv.project_id.clone(),
                    conversation_id: Some(conv.id.clone()),
                    agent_id: None,
                    swarm_id: None,
                    chain_run_id: None,
                    workflow_run_id: None,
                    provider_id: Some(route.provider_id.clone()),
                    model_id: Some(route.model_id.clone()),
                    operation_type: "chat".to_owned(),
                    input_tokens: done.usage.input_tokens,
                    output_tokens: done.usage.output_tokens,
                    cached_tokens: done.usage.cached_tokens,
                    latency_ms: Some(done.latency_ms),
                    duration_ms: Some(done.duration_ms),
                    cost_usd,
                    cost_kind,
                    status: "ok".to_owned(),
                    error_code: None,
                    tool_name: None,
                });
                on_chunk(ChatStreamChunk {
                    message_id: assistant_msg.id.clone(),
                    conversation_id: conv.id.clone(),
                    delta: String::new(),
                    done: true,
                    status: "completed".to_owned(),
                    error: None,
                    routing_reason: Some(route.reason),
                    model_display_name: Some(route.display_name),
                });
            }
            Err(err) => {
                let is_cancel =
                    matches!(err.code, crate::error::ErrorCode::Cancelled) || handle.is_cancelled();
                let status = if is_cancel { "cancelled" } else { "error" };
                self.finalize_message(
                    &assistant_msg.id,
                    &accumulated,
                    status,
                    Some(&err.message),
                    0,
                    0,
                    0,
                    None,
                    None,
                    CostKind::Unknown,
                )?;
                let _ = self.analytics.record(RecordUsageEvent {
                    project_id: conv.project_id.clone(),
                    conversation_id: Some(conv.id.clone()),
                    agent_id: None,
                    swarm_id: None,
                    chain_run_id: None,
                    workflow_run_id: None,
                    provider_id: Some(route.provider_id.clone()),
                    model_id: Some(route.model_id.clone()),
                    operation_type: "chat".to_owned(),
                    input_tokens: 0,
                    output_tokens: 0,
                    cached_tokens: 0,
                    latency_ms: None,
                    duration_ms: None,
                    cost_usd: None,
                    cost_kind: CostKind::Unknown,
                    status: if is_cancel { "cancelled" } else { "error" }.to_owned(),
                    error_code: Some(format!("{:?}", err.code)),
                    tool_name: None,
                });
                on_chunk(ChatStreamChunk {
                    message_id: assistant_msg.id.clone(),
                    conversation_id: conv.id.clone(),
                    delta: String::new(),
                    done: true,
                    status: status.to_owned(),
                    error: Some(err.message.clone()),
                    routing_reason: Some(route.reason),
                    model_display_name: Some(route.display_name),
                });
            }
        }

        self.events.publish(DomainEvent::Custom {
            topic: "chat_updated".to_owned(),
            data: serde_json::json!({ "conversation_id": conv.id }),
        });

        self.get_message(&assistant_msg.id)?
            .ok_or_else(|| AppError::internal("Finalized assistant message missing"))
    }

    pub fn stop_stream(&self, message_id: &str) -> bool {
        self.controls.cancel(message_id)
    }

    pub fn set_compare_group(&self, message_id: &str, group_id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE messages SET compare_group_id = ?1 WHERE id = ?2",
            params![group_id, message_id],
        )?;
        Ok(())
    }

    /// Sends the same prompt to 2+ models concurrently and records them under a shared `compare_group_id`.
    /// An individual model failure never fails sibling responses.
    pub async fn compare_models(
        &self,
        conversation_id: &str,
        prompt: &str,
        model_ids: Vec<String>,
    ) -> AppResult<Vec<MessageRecord>> {
        if model_ids.len() < 2 {
            return Err(AppError::validation(
                "Select at least 2 models to compare responses side by side",
            ));
        }
        let compare_group_id = Uuid::now_v7().to_string();
        let user_msg = self.insert_message(
            conversation_id,
            None,
            Some(&compare_group_id),
            "user",
            prompt,
            "completed",
            Some("normal"),
            None,
            None,
            &[],
            None,
        )?;

        let mut handles = Vec::new();
        for mid in model_ids {
            let service = self.clone();
            let conv_id = conversation_id.to_owned();
            let p = prompt.to_owned();
            let parent_id = user_msg.id.clone();
            let gid = compare_group_id.clone();
            handles.push(tokio::spawn(async move {
                let res = service
                    .stream_reply(
                        SendMessageInput {
                            conversation_id: conv_id,
                            content: p,
                            parent_message_id: Some(parent_id),
                            model_id: Some(mid),
                            attachment_ids: Vec::new(),
                            execution_mode_override: Some("normal".to_owned()),
                            voice_session_id: None,
                            agent_key: None,
                            system_prompt_override: None,
                        },
                        true,
                        |_| {},
                    )
                    .await;
                if let Ok(ref msg) = res {
                    let _ = service.set_compare_group(&msg.id, &gid);
                }
                res
            }));
        }

        let mut out = Vec::new();
        for h in handles {
            if let Ok(Ok(msg)) = h.await {
                if let Ok(Some(fresh)) = self.get_message(&msg.id) {
                    out.push(fresh);
                } else {
                    out.push(msg);
                }
            }
        }
        Ok(out)
    }
}

fn classify_attachment_kind(mime: &str, ext: &str) -> &'static str {
    if mime.starts_with("image/") || matches!(ext, "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
    {
        "image"
    } else if mime == "application/pdf" || ext == "pdf" {
        "pdf"
    } else if matches!(
        ext,
        "rs" | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "go"
            | "java"
            | "c"
            | "cpp"
            | "h"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "sql"
            | "sh"
            | "html"
            | "css"
    ) {
        "code"
    } else if mime.starts_with("text/")
        || matches!(ext, "md" | "txt" | "csv" | "doc" | "docx" | "rtf")
    {
        "document"
    } else {
        "other"
    }
}

fn extract_plain_pdf_hint(bytes: &[u8]) -> String {
    // Minimal dependency-free text extraction for uncompressed PDF text operators `(text) Tj`.
    let raw = String::from_utf8_lossy(&bytes[..bytes.len().min(256 * 1024)]);
    let mut out = String::new();
    let mut rest = raw.as_ref();
    while let Some(start) = rest.find('(') {
        let after = &rest[start + 1..];
        let Some(end) = after.find(')') else { break };
        let chunk = &after[..end];
        if chunk.len() >= 2
            && chunk
                .chars()
                .all(|c| c.is_ascii_graphic() || c.is_ascii_whitespace())
        {
            out.push_str(chunk);
            out.push(' ');
            if out.len() > 16_000 {
                break;
            }
        }
        rest = &after[end + 1..];
    }
    out.trim().to_owned()
}

fn map_conversation_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConversationRecord> {
    Ok(ConversationRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        folder_id: row.get(2)?,
        project_id: row.get(3)?,
        provider_id: row.get(4)?,
        model_id: row.get(5)?,
        routing_mode: row.get(6)?,
        reasoning_mode: row.get(7)?,
        custom_instructions: row.get(8)?,
        execution_mode: row.get(9)?,
        archived_at: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn map_message_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MessageRecord> {
    let mem_json: String = row.get(17)?;
    Ok(MessageRecord {
        id: row.get(0)?,
        conversation_id: row.get(1)?,
        parent_message_id: row.get(2)?,
        compare_group_id: row.get(3)?,
        role: row.get(4)?,
        content: row.get(5)?,
        status: row.get(6)?,
        error_message: row.get(7)?,
        execution_mode: row.get(8)?,
        provider_id: row.get(9)?,
        model_id: row.get(10)?,
        input_tokens: row.get(11)?,
        output_tokens: row.get(12)?,
        cached_tokens: row.get(13)?,
        latency_ms: row.get(14)?,
        cost_usd: row.get(15)?,
        cost_kind: row.get(16)?,
        used_memory_ids: serde_json::from_str(&mem_json).unwrap_or_default(),
        voice_session_id: row.get(18)?,
        agent_key: row.get(21)?,
        created_at: row.get(19)?,
        updated_at: row.get(20)?,
    })
}
