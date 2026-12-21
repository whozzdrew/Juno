use crate::error::{AppError, AppResult};
use chrono::Utc;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Compile-time embedded forward-only migration list (zero runtime path issues inside `.app` bundles).
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_p1_foundation",
        sql: include_str!("../../migrations/0001_p1_foundation.sql"),
    },
    Migration {
        version: 2,
        name: "0002_p1_audit_integrity",
        sql: include_str!("../../migrations/0002_p1_audit_integrity.sql"),
    },
    Migration {
        version: 3,
        name: "0003_p2_chat_providers",
        sql: include_str!("../../migrations/0003_p2_chat_providers.sql"),
    },
    Migration {
        version: 4,
        name: "0004_p3_voice",
        sql: include_str!("../../migrations/0004_p3_voice.sql"),
    },
    Migration {
        version: 5,
        name: "0005_p4_agents",
        sql: include_str!("../../migrations/0005_p4_agents.sql"),
    },
    Migration {
        version: 6,
        name: "0006_p5_orchestration",
        sql: include_str!("../../migrations/0006_p5_orchestration.sql"),
    },
    Migration {
        version: 7,
        name: "0007_p6_computer",
        sql: include_str!("../../migrations/0007_p6_computer.sql"),
    },
    Migration {
        version: 8,
        name: "0008_p7_browser",
        sql: include_str!("../../migrations/0008_p7_browser.sql"),
    },
    Migration {
        version: 9,
        name: "0009_p8_ecosystem_devenv",
        sql: include_str!("../../migrations/0009_p8_ecosystem_devenv.sql"),
    },
    Migration {
        version: 10,
        name: "0010_p9_productivity",
        sql: include_str!("../../migrations/0010_p9_productivity.sql"),
    },
    Migration {
        version: 11,
        name: "0011_p10_indexes_hardening",
        sql: include_str!("../../migrations/0011_p10_indexes_hardening.sql"),
    },
    Migration {
        version: 12,
        name: "0012_message_agent_key",
        sql: include_str!("../../migrations/0012_message_agent_key.sql"),
    },
];

pub fn migration_checksum(sql: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(sql.as_bytes());
    hex::encode(hasher.finalize())
}

/// Runs pending forward-only migrations with checksum verification, pre-migration `VACUUM INTO`
/// backup on non-empty DBs, transactional application, and post-migrate `PRAGMA foreign_key_check`.
///
/// Returns `(applied_count, backup_path_if_created)`.
pub fn run_migrations(
    conn: &mut Connection,
    backups_dir: Option<&Path>,
) -> AppResult<(usize, Option<String>)> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version         INTEGER PRIMARY KEY,
            name            TEXT NOT NULL,
            checksum_sha256 TEXT NOT NULL,
            applied_at      TEXT NOT NULL
        );",
    )?;

    let mut applied_versions = std::collections::HashMap::<i64, String>::new();
    {
        let mut stmt = conn.prepare("SELECT version, checksum_sha256 FROM schema_migrations")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (ver, sum) = row?;
            applied_versions.insert(ver, sum);
        }
    }

    let max_known = MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0);
    for ver in applied_versions.keys() {
        if *ver > max_known {
            tracing::warn!(
                applied_version = ver,
                max_known_version = max_known,
                "Database contains a migration version newer than this Juno build"
            );
        }
    }

    let mut pending: Vec<&Migration> = Vec::new();
    for m in MIGRATIONS {
        let expected_sum = migration_checksum(m.sql);
        if let Some(recorded) = applied_versions.get(&m.version) {
            if recorded != &expected_sum {
                return Err(AppError::storage(format!(
                    "Migration {} ({}) checksum mismatch: recorded={}, current={}",
                    m.version, m.name, recorded, expected_sum
                )));
            }
        } else {
            pending.push(m);
        }
    }

    if pending.is_empty() {
        return Ok((0, None));
    }

    // Create pre-migration backup when upgrading a non-empty database.
    let mut backup_created = None;
    let is_non_empty = has_user_tables(conn)?;
    if is_non_empty && let Some(dir) = backups_dir {
        std::fs::create_dir_all(dir)?;
        let next_ver = pending[0].version;
        let ts = Utc::now().format("%Y%m%dT%H%M%SZ");
        let backup_path = dir.join(format!("pre_v{next_ver:04}_{ts}.db"));
        vacuum_into(conn, &backup_path)?;
        backup_created = Some(backup_path.to_string_lossy().into_owned());
    }

    let mut applied = 0usize;
    for m in pending {
        let sum = migration_checksum(m.sql);
        let tx = conn.transaction()?;
        tx.execute_batch(m.sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, checksum_sha256, applied_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![m.version, m.name, sum, Utc::now().to_rfc3339()],
        )?;
        tx.commit()?;
        applied += 1;
    }

    // Post-migration foreign key integrity check.
    let mut fk_stmt = conn.prepare("PRAGMA foreign_key_check")?;
    let mut fk_rows = fk_stmt.query([])?;
    if let Some(row) = fk_rows.next()? {
        let table: String = row.get(0)?;
        return Err(AppError::storage(format!(
            "Foreign key integrity check failed after migration on table '{table}'"
        )));
    }

    Ok((applied, backup_created))
}

fn has_user_tables(conn: &Connection) -> AppResult<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name != 'schema_migrations'",
        [],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// Writes `VACUUM INTO` to a unique sibling temp file and renames atomically into `dest`,
/// never destroying an existing backup if `VACUUM INTO` fails.
pub fn vacuum_into(conn: &Connection, dest: &Path) -> AppResult<()> {
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::validation("Backup destination must include a file name"))?;
    let tmp_path = dest.with_file_name(format!(".{file_name}.tmp_{}", Uuid::now_v7()));
    let escaped = tmp_path.to_string_lossy().replace('\'', "''");

    let vacuum_res = conn.execute_batch(&format!("VACUUM INTO '{escaped}';"));
    if let Err(err) = vacuum_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AppError::from(err));
    }
    if let Err(err) = std::fs::rename(&tmp_path, dest) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AppError::from(err));
    }
    Ok(())
}

pub fn current_schema_version(conn: &Connection) -> AppResult<i64> {
    let ver: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
    Ok(ver)
}
