pub mod migrations;

use crate::error::{AppError, AppResult};
use chrono::Utc;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbStatus {
    pub path: String,
    pub schema_version: i64,
    pub journal_mode: String,
    pub foreign_keys: bool,
    pub integrity_ok: bool,
    pub size_bytes: u64,
}

/// Thread-safe bundled SQLite handle enforcing WAL, foreign keys, busy timeout, and MEMORY temp store.
#[derive(Clone)]
pub struct Database {
    path: PathBuf,
    backups_dir: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: impl Into<PathBuf>, backups_dir: impl Into<PathBuf>) -> AppResult<Self> {
        let path = path.into();
        let backups_dir = backups_dir.into();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir_all(&backups_dir)?;

        let mut conn = Connection::open(&path)?;
        apply_pragmas(&conn)?;
        migrations::run_migrations(&mut conn, Some(&backups_dir))?;

        Ok(Self {
            path,
            backups_dir,
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn open_in_memory() -> AppResult<Self> {
        let mut conn = Connection::open_in_memory()?;
        apply_pragmas(&conn)?;
        migrations::run_migrations(&mut conn, None)?;
        Ok(Self {
            path: PathBuf::from(":memory:"),
            backups_dir: PathBuf::new(),
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn backups_dir(&self) -> &Path {
        &self.backups_dir
    }

    pub fn lock(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::internal("Database mutex poisoned"))
    }

    pub fn status(&self) -> AppResult<DbStatus> {
        let conn = self.lock()?;
        let schema_version = migrations::current_schema_version(&conn)?;
        let journal_mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
        let fk_val: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        let integrity: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        let size_bytes = if self.path == Path::new(":memory:") {
            0
        } else {
            std::fs::metadata(&self.path)?.len()
        };
        Ok(DbStatus {
            path: self.path.to_string_lossy().into_owned(),
            schema_version,
            journal_mode,
            foreign_keys: fk_val == 1,
            integrity_ok: integrity.eq_ignore_ascii_case("ok"),
            size_bytes,
        })
    }

    pub fn backup_now(&self) -> AppResult<BackupInfo> {
        if self.path == Path::new(":memory:") {
            return Err(AppError::validation("Cannot back up an in-memory database"));
        }
        std::fs::create_dir_all(&self.backups_dir)?;
        let ts = Utc::now().format("%Y%m%dT%H%M%S_%3fZ");
        let suffix = uuid::Uuid::now_v7().simple().to_string();
        let short_suffix = &suffix[suffix.len() - 8..];
        let filename = format!("juno_backup_{ts}_{short_suffix}.db");
        let dest = self.backups_dir.join(&filename);
        let conn = self.lock()?;
        migrations::vacuum_into(&conn, &dest)?;
        let size_bytes = std::fs::metadata(&dest)?.len();
        Ok(BackupInfo {
            filename,
            path: dest.to_string_lossy().into_owned(),
            size_bytes,
            created_at: Utc::now().to_rfc3339(),
        })
    }

    pub fn list_backups(&self) -> AppResult<Vec<BackupInfo>> {
        if self.backups_dir.as_os_str().is_empty() || !self.backups_dir.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&self.backups_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("db") {
                continue;
            }
            let meta = entry.metadata()?;
            let created_at = meta
                .modified()
                .ok()
                .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
                .unwrap_or_default();
            out.push(BackupInfo {
                filename: entry.file_name().to_string_lossy().into_owned(),
                path: path.to_string_lossy().into_owned(),
                size_bytes: meta.len(),
                created_at,
            });
        }
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(out)
    }

    pub fn vacuum(&self) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute_batch("VACUUM;")?;
        Ok(())
    }

    /// Checkpoints WAL cleanly on graceful shutdown.
    pub fn flush_wal(&self) -> AppResult<()> {
        let conn = self.lock()?;
        let (busy, log, checkpointed): (i64, i64, i64) =
            conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
        if busy != 0 {
            return Err(AppError::storage(format!(
                "SQLite WAL checkpoint busy (busy={busy}, log={log}, checkpointed={checkpointed})"
            )));
        }
        Ok(())
    }
}

fn apply_pragmas(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;",
    )?;
    Ok(())
}
