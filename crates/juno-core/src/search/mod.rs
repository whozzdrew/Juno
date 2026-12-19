use crate::db::Database;
use crate::error::{AppError, AppResult};
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub entity_type: String,
    pub entity_id: String,
    pub title: String,
    pub snippet: String,
    pub route_link: String,
    pub rank: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryItemInput {
    pub scope: String,
    pub project_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub content: String,
    pub is_encrypted: bool,
    pub content_enc: Option<Vec<u8>>,
}

/// Sanitizes arbitrary user input into a safe FTS5 MATCH expression by quoting each alphanumeric
/// / unicode token so operators (`"`, `*`, `NEAR`, `OR`, `AND`, `NOT`, `(`, `)`, `:`, `-`)
/// never trigger SQLite syntax errors or query injection.
pub fn sanitize_fts5_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '\'')
        .filter(|t| !t.is_empty())
        .take(16)
        .map(|t| {
            let escaped = t.replace('"', "\"\"");
            format!("\"{escaped}\"")
        })
        .collect();

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

/// Unified FTS5 search foundation across indexed local entities (`memory_items` in Phase 1;
/// later phases add `messages`, `notes`, `tasks`, and `research_sources`).
#[derive(Clone)]
pub struct SearchService {
    db: Database,
}

impl SearchService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn index_memory_item(&self, input: MemoryItemInput) -> AppResult<String> {
        if input.title.trim().is_empty() {
            return Err(AppError::validation("Memory item title cannot be empty"));
        }
        if input.is_encrypted && input.content_enc.is_none() {
            return Err(AppError::validation(
                "Encrypted memory items require ciphertext (content_enc)",
            ));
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
                id, row_id, scope, project_id, kind, title, content, is_encrypted, content_enc, enabled, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10, ?10)",
            params![
                id,
                next_row_id,
                input.scope,
                input.project_id,
                input.kind,
                input.title,
                if input.is_encrypted { "" } else { &input.content },
                i32::from(input.is_encrypted),
                input.content_enc,
                now,
            ],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Searches indexed plaintext memories via FTS5.
    ///
    /// Note: Never call FTS5 `rebuild` on `memory_items_fts` (an external-content table whose
    /// triggers intentionally skip encrypted/disabled rows, so `rebuild` would index their titles).
    pub fn search(&self, query: &str, limit: u32) -> AppResult<Vec<SearchHit>> {
        let Some(fts_query) = sanitize_fts5_query(query) else {
            return Ok(Vec::new());
        };
        let clamped = limit.clamp(1, 50) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT m.id, m.title, snippet(memory_items_fts, -1, '<mark>', '</mark>', '…', 18), bm25(memory_items_fts)
             FROM memory_items_fts
             INNER JOIN memory_items m ON m.row_id = memory_items_fts.rowid
             WHERE memory_items_fts MATCH ?1 AND m.is_encrypted = 0 AND m.enabled = 1
             ORDER BY bm25(memory_items_fts) ASC
             LIMIT ?2",
        )?;

        let rows = stmt.query_map(params![fts_query, clamped], |r| {
            Ok(SearchHit {
                entity_type: "memory".to_owned(),
                entity_id: r.get(0)?,
                title: r.get(1)?,
                snippet: r.get(2)?,
                route_link: "memory".to_owned(),
                rank: r.get(3)?,
            })
        })?;

        let mut hits = Vec::new();
        for row in rows {
            hits.push(row?);
        }

        // Also search persisted chat messages (added in Phase 2 migration 0003).
        let msg_table_exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='messages_fts')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if msg_table_exists {
            let mut msg_stmt = conn.prepare(
                "SELECT m.id, c.title, snippet(messages_fts, -1, '<mark>', '</mark>', '…', 18), bm25(messages_fts)
                 FROM messages_fts
                 INNER JOIN messages m ON m.row_id = messages_fts.rowid
                 INNER JOIN conversations c ON c.id = m.conversation_id
                 WHERE messages_fts MATCH ?1 AND c.archived_at IS NULL
                 ORDER BY bm25(messages_fts) ASC
                 LIMIT ?2",
            )?;
            let msg_rows = msg_stmt.query_map(params![fts_query, clamped], |r| {
                Ok(SearchHit {
                    entity_type: "message".to_owned(),
                    entity_id: r.get(0)?,
                    title: r.get(1)?,
                    snippet: r.get(2)?,
                    route_link: "chat".to_owned(),
                    rank: r.get(3)?,
                })
            })?;
            for row in msg_rows {
                hits.push(row?);
            }
            hits.sort_by(|a, b| {
                a.rank
                    .partial_cmp(&b.rank)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            hits.truncate(clamped as usize);
        }
        Ok(hits)
    }
}
