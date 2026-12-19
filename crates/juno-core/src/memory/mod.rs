use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::search::sanitize_fts5_query;
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VALID_SCOPES: &[&str] = &["global", "project", "agent", "conversation"];
pub const VALID_KINDS: &[&str] = &[
    "preference",
    "project_context",
    "conversation_context",
    "agent_memory",
    "decision",
    "instruction",
    "document",
    "research",
    "note",
    "contact",
    "task",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryRecord {
    pub id: String,
    pub scope: String,
    pub project_id: Option<String>,
    pub agent_id: Option<String>,
    pub conversation_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub content: String,
    pub is_encrypted: bool,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateMemoryInput {
    pub scope: String,
    pub project_id: Option<String>,
    pub agent_id: Option<String>,
    pub conversation_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub content: String,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateMemoryInput {
    pub id: String,
    pub title: Option<String>,
    pub content: Option<String>,
    pub kind: Option<String>,
    pub scope: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Clone)]
pub struct MemoryService {
    db: Database,
}

impl MemoryService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn list(
        &self,
        scope: Option<&str>,
        project_id: Option<&str>,
        search_query: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<MemoryRecord>> {
        let clamped = limit.clamp(1, 200) as i64;
        if let Some(q) = search_query.map(str::trim).filter(|s| !s.is_empty()) {
            return self.search_scoped(q, scope, project_id, clamped);
        }
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, scope, project_id, agent_id, conversation_id, kind, title, content,
                    is_encrypted, source_type, source_id, enabled, created_at, updated_at
             FROM memory_items
             WHERE (?1 IS NULL OR scope = ?1)
               AND (?2 IS NULL OR project_id = ?2)
             ORDER BY updated_at DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![scope, project_id, clamped], map_memory_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    fn search_scoped(
        &self,
        query: &str,
        scope: Option<&str>,
        project_id: Option<&str>,
        limit: i64,
    ) -> AppResult<Vec<MemoryRecord>> {
        let Some(fts_query) = sanitize_fts5_query(query) else {
            return Ok(Vec::new());
        };
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT m.id, m.scope, m.project_id, m.agent_id, m.conversation_id, m.kind, m.title, m.content,
                    m.is_encrypted, m.source_type, m.source_id, m.enabled, m.created_at, m.updated_at
             FROM memory_items_fts
             INNER JOIN memory_items m ON m.row_id = memory_items_fts.rowid
             WHERE memory_items_fts MATCH ?1
               AND m.is_encrypted = 0
               AND (?2 IS NULL OR m.scope = ?2)
               AND (?3 IS NULL OR m.project_id = ?3)
             ORDER BY bm25(memory_items_fts) ASC
             LIMIT ?4",
        )?;
        let rows = stmt.query_map(params![fts_query, scope, project_id, limit], map_memory_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Retrieves relevant enabled plaintext memories for chat/agent prompt injection (never blind dump).
    pub fn retrieve_for_context(
        &self,
        query: &str,
        project_id: Option<&str>,
        conversation_id: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<MemoryRecord>> {
        let Some(fts_query) = sanitize_fts5_query(query) else {
            return Ok(Vec::new());
        };
        let clamped = limit.clamp(1, 12) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT m.id, m.scope, m.project_id, m.agent_id, m.conversation_id, m.kind, m.title, m.content,
                    m.is_encrypted, m.source_type, m.source_id, m.enabled, m.created_at, m.updated_at
             FROM memory_items_fts
             INNER JOIN memory_items m ON m.row_id = memory_items_fts.rowid
             WHERE memory_items_fts MATCH ?1
               AND m.is_encrypted = 0
               AND m.enabled = 1
               AND (
                    m.scope = 'global'
                    OR (m.scope = 'project' AND ?2 IS NOT NULL AND m.project_id = ?2)
                    OR (m.scope = 'conversation' AND ?3 IS NOT NULL AND m.conversation_id = ?3)
               )
             ORDER BY bm25(memory_items_fts) ASC
             LIMIT ?4",
        )?;
        let rows = stmt.query_map(
            params![fts_query, project_id, conversation_id, clamped],
            map_memory_row,
        )?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get(&self, id: &str) -> AppResult<Option<MemoryRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, scope, project_id, agent_id, conversation_id, kind, title, content,
                    is_encrypted, source_type, source_id, enabled, created_at, updated_at
             FROM memory_items WHERE id = ?1",
            params![id],
            map_memory_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn create(&self, input: CreateMemoryInput) -> AppResult<MemoryRecord> {
        if !VALID_SCOPES.contains(&input.scope.as_str()) {
            return Err(AppError::validation(format!(
                "Invalid memory scope '{}'",
                input.scope
            )));
        }
        if !VALID_KINDS.contains(&input.kind.as_str()) {
            return Err(AppError::validation(format!(
                "Invalid memory kind '{}'",
                input.kind
            )));
        }
        if input.title.trim().is_empty() {
            return Err(AppError::validation("Memory title cannot be empty"));
        }
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let mut conn = self.db.lock()?;
        let tx = conn.transaction()?;
        let next_row_id: i64 = tx.query_row(
            "SELECT COALESCE(MAX(row_id), 0) + 1 FROM memory_items",
            [],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO memory_items (
                id, row_id, scope, project_id, agent_id, conversation_id, kind, title, content,
                is_encrypted, content_enc, source_type, source_id, enabled, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, NULL, ?10, ?11, 1, ?12, ?12)",
            params![
                id,
                next_row_id,
                input.scope,
                input.project_id,
                input.agent_id,
                input.conversation_id,
                input.kind,
                input.title.trim(),
                input.content,
                input.source_type,
                input.source_id,
                now,
            ],
        )?;
        tx.commit()?;
        drop(conn);
        self.get(&id)?
            .ok_or_else(|| AppError::internal("Created memory missing"))
    }

    pub fn update(&self, input: UpdateMemoryInput) -> AppResult<MemoryRecord> {
        let existing = self
            .get(&input.id)?
            .ok_or_else(|| AppError::not_found(format!("Memory '{}' not found", input.id)))?;
        let scope = input.scope.unwrap_or(existing.scope);
        let kind = input.kind.unwrap_or(existing.kind);
        if !VALID_SCOPES.contains(&scope.as_str()) {
            return Err(AppError::validation(format!(
                "Invalid memory scope '{scope}'"
            )));
        }
        if !VALID_KINDS.contains(&kind.as_str()) {
            return Err(AppError::validation(format!(
                "Invalid memory kind '{kind}'"
            )));
        }
        let title = match input.title {
            Some(ref t) => {
                let tr = t.trim();
                if tr.is_empty() {
                    return Err(AppError::validation("Memory title cannot be empty"));
                }
                tr.to_owned()
            }
            None => existing.title,
        };
        let content = input.content.unwrap_or(existing.content);
        let enabled = input.enabled.unwrap_or(existing.enabled);
        let now = Utc::now().to_rfc3339();

        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE memory_items
             SET scope = ?1, kind = ?2, title = ?3, content = ?4, enabled = ?5, updated_at = ?6
             WHERE id = ?7",
            params![
                scope,
                kind,
                title,
                content,
                i32::from(enabled),
                now,
                input.id
            ],
        )?;
        drop(conn);
        self.get(&input.id)?
            .ok_or_else(|| AppError::internal("Updated memory missing"))
    }

    pub fn delete(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        let affected = conn.execute("DELETE FROM memory_items WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::not_found(format!("Memory '{id}' not found")));
        }
        Ok(())
    }

    pub fn export_json(&self) -> AppResult<String> {
        let items = self.list(None, None, None, 200)?;
        let wrapper = serde_json::json!({
            "schema": "juno.memory.v1",
            "exported_at": Utc::now().to_rfc3339(),
            "count": items.len(),
            "items": items.into_iter().filter(|m| !m.is_encrypted).collect::<Vec<_>>(),
        });
        Ok(serde_json::to_string_pretty(&wrapper)?)
    }
}

fn map_memory_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryRecord> {
    Ok(MemoryRecord {
        id: row.get(0)?,
        scope: row.get(1)?,
        project_id: row.get(2)?,
        agent_id: row.get(3)?,
        conversation_id: row.get(4)?,
        kind: row.get(5)?,
        title: row.get(6)?,
        content: row.get(7)?,
        is_encrypted: row.get::<_, i32>(8)? != 0,
        source_type: row.get(9)?,
        source_id: row.get(10)?,
        enabled: row.get::<_, i32>(11)? != 0,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}
