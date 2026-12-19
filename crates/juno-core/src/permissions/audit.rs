use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use crate::security::SecretRedactor;
use chrono::Utc;
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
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

/// Append-only, secret-redacted, SHA-256 hash-chained audit trail anchored by `audit_chain_head`.
///
/// Threat-model note: In-DB `audit_chain_head` + append-only triggers detect casual edits,
/// tail truncation, full deletion, and `seq` shifting. An OS-level attacker who drops triggers
/// and rewrites both tables consistently can still forge local history.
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
        let mut conn = self.db.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let entry = self.append_tx(&tx, input)?;
        tx.commit()?;
        drop(conn);
        self.publish_appended(&entry);
        Ok(entry)
    }

    /// Appends an audit entry inside an existing SQLite transaction so mutation + audit commit atomically.
    /// Call `publish_appended` only after `tx.commit()` succeeds.
    pub(crate) fn append_tx(
        &self,
        tx: &Transaction<'_>,
        input: AuditEntryInput,
    ) -> AppResult<AuditEntry> {
        let anchor: Option<(i64, String, i64)> = tx
            .query_row(
                "SELECT head_seq, head_hash, entry_count FROM audit_chain_head WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((head_seq, head_hash, head_count)) = anchor else {
            return Err(AppError::storage(
                "Audit chain head anchor missing; refusing to append",
            ));
        };

        let tail: Option<(i64, String)> = tx
            .query_row(
                "SELECT seq, entry_hash FROM audit_logs ORDER BY seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let actual_count: i64 =
            tx.query_row("SELECT COUNT(*) FROM audit_logs", [], |r| r.get(0))?;
        let (actual_seq, actual_hash) = tail.unwrap_or_else(|| (0, GENESIS_HASH.to_owned()));

        if actual_seq != head_seq || actual_hash != head_hash || actual_count != head_count {
            return Err(AppError::storage(
                "Audit log chain anchor mismatch; refusing to append",
            ));
        }

        let id = Uuid::now_v7().to_string();
        let ts = Utc::now().to_rfc3339();
        let actor_id = input.actor_id.map(|v| self.redactor.redact(&v));
        let run_id = input.run_id.map(|v| self.redactor.redact(&v));
        let action = self.redactor.redact(&input.action);
        let redacted_resource = self.redactor.redact(&input.resource);
        let redacted_summary = self.redactor.redact(&input.summary);
        let error_code = input.error_code.map(|v| self.redactor.redact(&v));

        let next_seq = head_seq + 1;
        let prev_hash = head_hash;
        let entry_hash = compute_entry_hash(
            next_seq,
            &prev_hash,
            &id,
            &ts,
            &input.actor_type,
            actor_id.as_deref(),
            run_id.as_deref(),
            &input.domain,
            &action,
            &redacted_resource,
            &input.decision,
            input.approval_id.as_deref(),
            input.rule_id.as_deref(),
            input.tainted,
            &redacted_summary,
            &input.outcome,
            error_code.as_deref(),
        );

        tx.execute(
            "INSERT INTO audit_logs (
                seq, id, ts, actor_type, actor_id, run_id, domain, action, resource, decision,
                approval_id, rule_id, tainted, redacted_summary, outcome, error_code, prev_hash, entry_hash
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                next_seq,
                id,
                ts,
                input.actor_type,
                actor_id,
                run_id,
                input.domain,
                action,
                redacted_resource,
                input.decision,
                input.approval_id,
                input.rule_id,
                i32::from(input.tainted),
                redacted_summary,
                input.outcome,
                error_code,
                prev_hash,
                entry_hash,
            ],
        )?;

        let updated = tx.execute(
            "UPDATE audit_chain_head SET head_seq = ?1, head_hash = ?2, entry_count = ?3, updated_at = ?4 WHERE id = 1",
            params![next_seq, entry_hash, actual_count + 1, ts],
        )?;
        if updated != 1 {
            return Err(AppError::storage(
                "Failed to advance audit chain head anchor",
            ));
        }

        Ok(AuditEntry {
            seq: next_seq,
            id,
            ts,
            actor_type: input.actor_type,
            actor_id,
            run_id,
            domain: input.domain,
            action,
            resource: redacted_resource,
            decision: input.decision,
            approval_id: input.approval_id,
            rule_id: input.rule_id,
            tainted: input.tainted,
            redacted_summary,
            outcome: input.outcome,
            error_code,
            prev_hash,
            entry_hash,
        })
    }

    pub(crate) fn publish_appended(&self, entry: &AuditEntry) {
        self.events.publish(DomainEvent::AuditAppended {
            audit_id: entry.id.clone(),
            domain: entry.domain.clone(),
            decision: entry.decision.clone(),
        });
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

    /// Recomputes every entry hash sequentially from genesis and verifies against `audit_chain_head`.
    pub fn verify_chain(&self) -> AppResult<AuditVerification> {
        let conn = self.db.lock()?;
        let anchor: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT head_seq, head_hash, entry_count FROM audit_chain_head WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((head_seq, head_hash, head_count)) = anchor else {
            return Ok(AuditVerification {
                valid: false,
                entries_checked: 0,
                broken_at_seq: None,
                reason: Some("Audit chain head anchor missing".to_owned()),
            });
        };

        let mut stmt = conn.prepare(
            "SELECT seq, id, ts, actor_type, actor_id, run_id, domain, action, resource, decision,
                    approval_id, rule_id, tainted, redacted_summary, outcome, error_code, prev_hash, entry_hash
             FROM audit_logs ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map([], map_audit_row)?;
        let mut expected_prev = GENESIS_HASH.to_owned();
        let mut checked = 0u64;
        let mut last_seq = 0i64;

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
                entry.seq,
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
            last_seq = entry.seq;
            checked += 1;
        }

        if checked as i64 != head_count || last_seq != head_seq || expected_prev != head_hash {
            return Ok(AuditVerification {
                valid: false,
                entries_checked: checked,
                broken_at_seq: Some(head_seq),
                reason: Some(format!(
                    "Audit chain head mismatch: expected (count={head_count}, seq={head_seq}), found (count={checked}, seq={last_seq})"
                )),
            });
        }

        Ok(AuditVerification {
            valid: true,
            entries_checked: checked,
            broken_at_seq: None,
            reason: None,
        })
    }

    pub fn count(&self) -> AppResult<u64> {
        let conn = self.db.lock()?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM audit_logs", [], |r| r.get(0))?;
        Ok(count.max(0) as u64)
    }

    pub fn last_error_safe(err: &AppError) -> String {
        format!("{:?}", err.code)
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

fn hash_req(hasher: &mut Sha256, field: &str) {
    hasher.update((field.len() as u64).to_be_bytes());
    hasher.update(field.as_bytes());
}

fn hash_opt(hasher: &mut Sha256, field: Option<&str>) {
    match field {
        None => hasher.update([0u8]),
        Some(val) => {
            hasher.update([1u8]);
            hash_req(hasher, val);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_entry_hash(
    seq: i64,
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
    hash_req(&mut hasher, &seq.to_string());
    hash_req(&mut hasher, prev_hash);
    hash_req(&mut hasher, id);
    hash_req(&mut hasher, ts);
    hash_req(&mut hasher, actor_type);
    hash_opt(&mut hasher, actor_id);
    hash_opt(&mut hasher, run_id);
    hash_req(&mut hasher, domain);
    hash_req(&mut hasher, action);
    hash_req(&mut hasher, resource);
    hash_req(&mut hasher, decision);
    hash_opt(&mut hasher, approval_id);
    hash_opt(&mut hasher, rule_id);
    hash_req(&mut hasher, if tainted { "1" } else { "0" });
    hash_req(&mut hasher, redacted_summary);
    hash_req(&mut hasher, outcome);
    hash_opt(&mut hasher, error_code);
    hex::encode(hasher.finalize())
}
