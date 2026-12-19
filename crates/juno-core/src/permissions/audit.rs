use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::security::SecretRedactor;
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

pub const GENESIS_HASH: &str = "GENESIS";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntryInput {
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub run_id: Option<String>,
    pub domain: String,
    pub action: String,
    pub resource: String,
    pub decision: String,
    pub approval_id: Option<String>,
    pub rule_id: Option<String>,
    pub tainted: bool,
    pub summary: String,
    pub outcome: String,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub seq: i64,
    pub id: String,
    pub ts: String,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub run_id: Option<String>,
    pub domain: String,
    pub action: String,
    pub resource: String,
    pub decision: String,
    pub approval_id: Option<String>,
    pub rule_id: Option<String>,
    pub tainted: bool,
    pub redacted_summary: String,
    pub outcome: String,
    pub error_code: Option<String>,
    pub prev_hash: String,
    pub entry_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditVerification {
    pub valid: bool,
    pub entries_checked: u64,
    pub broken_at_seq: Option<i64>,
    pub reason: Option<String>,
}

/// Append-only, secret-redacted, SHA-256 hash-chained audit trail.
#[derive(Clone)]
pub struct AuditLogger {
    db: Database,
    redactor: Arc<SecretRedactor>,
    events: Arc<dyn EventBus>,
}

impl AuditLogger {
    pub fn new(db: Database, redactor: Arc<SecretRedactor>, events: Arc<dyn EventBus>) -> Self {
        Self {
            db,
            redactor,
            events,
        }
    }

    pub fn append(&self, input: AuditEntryInput) -> AppResult<AuditEntry> {
        let id = Uuid::now_v7().to_string();
        let ts = Utc::now().to_rfc3339();
        let redacted_summary = self.redactor.redact(&input.summary);
        let redacted_resource = self.redactor.redact(&input.resource);

        let conn = self.db.lock()?;
        let prev_hash: String = conn
            .query_row(
                "SELECT entry_hash FROM audit_logs ORDER BY seq DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or_else(|_| GENESIS_HASH.to_owned());

        let entry_hash = compute_entry_hash(
            &prev_hash,
            &id,
            &ts,
            &input.actor_type,
            input.actor_id.as_deref(),
            input.run_id.as_deref(),
            &input.domain,
            &input.action,
            &redacted_resource,
            &input.decision,
            input.approval_id.as_deref(),
            input.rule_id.as_deref(),
            input.tainted,
            &redacted_summary,
            &input.outcome,
            input.error_code.as_deref(),
        );

        conn.execute(
            "INSERT INTO audit_logs (
                id, ts, actor_type, actor_id, run_id, domain, action, resource, decision,
                approval_id, rule_id, tainted, redacted_summary, outcome, error_code, prev_hash, entry_hash
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                id,
                ts,
                input.actor_type,
                input.actor_id,
                input.run_id,
                input.domain,
                input.action,
                redacted_resource,
                input.decision,
                input.approval_id,
                input.rule_id,
                i32::from(input.tainted),
                redacted_summary,
                input.outcome,
                input.error_code,
                prev_hash,
                entry_hash,
            ],
        )?;
        let seq = conn.last_insert_rowid();
        drop(conn);

        self.events.publish(DomainEvent::AuditAppended {
            audit_id: id.clone(),
            domain: input.domain.clone(),
            decision: input.decision.clone(),
        });

        Ok(AuditEntry {
            seq,
            id,
            ts,
            actor_type: input.actor_type,
            actor_id: input.actor_id,
            run_id: input.run_id,
            domain: input.domain,
            action: input.action,
            resource: redacted_resource,
            decision: input.decision,
            approval_id: input.approval_id,
            rule_id: input.rule_id,
            tainted: input.tainted,
            redacted_summary,
            outcome: input.outcome,
            error_code: input.error_code,
            prev_hash,
            entry_hash,
        })
    }

    pub fn list(&self, limit: u32, domain: Option<&str>) -> AppResult<Vec<AuditEntry>> {
        let clamped = limit.clamp(1, 500) as i64;
        let conn = self.db.lock()?;
        let mut out = Vec::new();
        if let Some(dom) = domain {
            let mut stmt = conn.prepare(
                "SELECT seq, id, ts, actor_type, actor_id, run_id, domain, action, resource, decision,
                        approval_id, rule_id, tainted, redacted_summary, outcome, error_code, prev_hash, entry_hash
                 FROM audit_logs WHERE domain = ?1 ORDER BY seq DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![dom, clamped], map_audit_row)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT seq, id, ts, actor_type, actor_id, run_id, domain, action, resource, decision,
                        approval_id, rule_id, tainted, redacted_summary, outcome, error_code, prev_hash, entry_hash
                 FROM audit_logs ORDER BY seq DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![clamped], map_audit_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    /// Recomputes every entry hash sequentially from genesis to detect tampering.
    pub fn verify_chain(&self) -> AppResult<AuditVerification> {
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT seq, id, ts, actor_type, actor_id, run_id, domain, action, resource, decision,
                    approval_id, rule_id, tainted, redacted_summary, outcome, error_code, prev_hash, entry_hash
             FROM audit_logs ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map([], map_audit_row)?;
        let mut expected_prev = GENESIS_HASH.to_owned();
        let mut checked = 0u64;

        for row in rows {
            let entry = row?;
            if entry.prev_hash != expected_prev {
                return Ok(AuditVerification {
                    valid: false,
                    entries_checked: checked,
                    broken_at_seq: Some(entry.seq),
                    reason: Some(format!(
                        "prev_hash mismatch at seq {}: expected {}, found {}",
                        entry.seq, expected_prev, entry.prev_hash
                    )),
                });
            }
            let recomputed = compute_entry_hash(
                &entry.prev_hash,
                &entry.id,
                &entry.ts,
                &entry.actor_type,
                entry.actor_id.as_deref(),
                entry.run_id.as_deref(),
                &entry.domain,
                &entry.action,
                &entry.resource,
                &entry.decision,
                entry.approval_id.as_deref(),
                entry.rule_id.as_deref(),
                entry.tainted,
                &entry.redacted_summary,
                &entry.outcome,
                entry.error_code.as_deref(),
            );
            if entry.entry_hash != recomputed {
                return Ok(AuditVerification {
                    valid: false,
                    entries_checked: checked,
                    broken_at_seq: Some(entry.seq),
                    reason: Some(format!("entry_hash mismatch at seq {}", entry.seq)),
                });
            }
            expected_prev = entry.entry_hash;
            checked += 1;
        }

        Ok(AuditVerification {
            valid: true,
            entries_checked: checked,
            broken_at_seq: None,
            reason: None,
        })
    }
}

fn map_audit_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AuditEntry> {
    let tainted_int: i32 = row.get(12)?;
    Ok(AuditEntry {
        seq: row.get(0)?,
        id: row.get(1)?,
        ts: row.get(2)?,
        actor_type: row.get(3)?,
        actor_id: row.get(4)?,
        run_id: row.get(5)?,
        domain: row.get(6)?,
        action: row.get(7)?,
        resource: row.get(8)?,
        decision: row.get(9)?,
        approval_id: row.get(10)?,
        rule_id: row.get(11)?,
        tainted: tainted_int != 0,
        redacted_summary: row.get(13)?,
        outcome: row.get(14)?,
        error_code: row.get(15)?,
        prev_hash: row.get(16)?,
        entry_hash: row.get(17)?,
    })
}

#[allow(clippy::too_many_arguments)]
fn compute_entry_hash(
    prev_hash: &str,
    id: &str,
    ts: &str,
    actor_type: &str,
    actor_id: Option<&str>,
    run_id: Option<&str>,
    domain: &str,
    action: &str,
    resource: &str,
    decision: &str,
    approval_id: Option<&str>,
    rule_id: Option<&str>,
    tainted: bool,
    redacted_summary: &str,
    outcome: &str,
    error_code: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    for field in [
        prev_hash,
        id,
        ts,
        actor_type,
        actor_id.unwrap_or(""),
        run_id.unwrap_or(""),
        domain,
        action,
        resource,
        decision,
        approval_id.unwrap_or(""),
        rule_id.unwrap_or(""),
        if tainted { "1" } else { "0" },
        redacted_summary,
        outcome,
        error_code.unwrap_or(""),
    ] {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    hex::encode(hasher.finalize())
}

impl AuditLogger {
    pub fn count(&self) -> AppResult<u64> {
        let conn = self.db.lock()?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM audit_logs", [], |r| r.get(0))?;
        Ok(count.max(0) as u64)
    }

    pub fn last_error_safe(err: &AppError) -> String {
        format!("{:?}", err.code)
    }
}
