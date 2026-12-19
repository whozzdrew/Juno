use super::{
    AuditEntryInput, AuditLogger, NewPermissionRule, PermissionDomain, PermissionManager,
    RuleDecision, ScopeType,
};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use chrono::{Duration, Utc};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

/// All 7 mandatory approval-by-default categories from SPEC §22.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalCategory {
    SendingMessages,
    PurchasesSpending,
    DeletingImportantData,
    UntrustedScripts,
    SecurityChanges,
    SharingPrivateInfo,
    IrreversibleOps,
}

impl ApprovalCategory {
    pub const ALL: &'static [ApprovalCategory] = &[
        Self::SendingMessages,
        Self::PurchasesSpending,
        Self::DeletingImportantData,
        Self::UntrustedScripts,
        Self::SecurityChanges,
        Self::SharingPrivateInfo,
        Self::IrreversibleOps,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SendingMessages => "sending_messages",
            Self::PurchasesSpending => "purchases_spending",
            Self::DeletingImportantData => "deleting_important_data",
            Self::UntrustedScripts => "untrusted_scripts",
            Self::SecurityChanges => "security_changes",
            Self::SharingPrivateInfo => "sharing_private_info",
            Self::IrreversibleOps => "irreversible_ops",
        }
    }

    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw {
            "sending_messages" => Ok(Self::SendingMessages),
            "purchases_spending" => Ok(Self::PurchasesSpending),
            "deleting_important_data" => Ok(Self::DeletingImportantData),
            "untrusted_scripts" => Ok(Self::UntrustedScripts),
            "security_changes" => Ok(Self::SecurityChanges),
            "sharing_private_info" => Ok(Self::SharingPrivateInfo),
            "irreversible_ops" => Ok(Self::IrreversibleOps),
            other => Err(AppError::validation(format!(
                "Unknown approval category: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    ApprovedOnce,
    ApprovedRuleCreated,
    Denied,
    Expired,
    Cancelled,
    Consumed,
}

impl ApprovalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::ApprovedOnce => "approved_once",
            Self::ApprovedRuleCreated => "approved_rule_created",
            Self::Denied => "denied",
            Self::Expired => "expired",
            Self::Cancelled => "cancelled",
            Self::Consumed => "consumed",
        }
    }

    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw {
            "pending" => Ok(Self::Pending),
            "approved_once" => Ok(Self::ApprovedOnce),
            "approved_rule_created" => Ok(Self::ApprovedRuleCreated),
            "denied" => Ok(Self::Denied),
            "expired" => Ok(Self::Expired),
            "cancelled" => Ok(Self::Cancelled),
            "consumed" => Ok(Self::Consumed),
            other => Err(AppError::validation(format!(
                "Unknown approval status: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: String,
    pub category: ApprovalCategory,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub run_id: Option<String>,
    pub domain: PermissionDomain,
    pub action: String,
    pub resource: String,
    pub payload_summary: Value,
    pub payload_sha256: String,
    pub status: ApprovalStatus,
    pub rule_id: Option<String>,
    pub decision_note: Option<String>,
    pub tainted: bool,
    pub expires_at: String,
    pub created_at: String,
    pub decided_at: Option<String>,
    pub consumed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateApprovalRequest {
    pub category: ApprovalCategory,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub run_id: Option<String>,
    pub domain: PermissionDomain,
    pub action: String,
    pub resource: String,
    pub payload_summary: Value,
    pub tainted: bool,
    pub ttl_seconds: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    ApproveOnce,
    ApproveAndCreateRule,
    Deny,
}

pub fn hash_payload(payload: &Value) -> String {
    let serialized = serde_json::to_string(payload).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(serialized.as_bytes());
    hex::encode(hasher.finalize())
}

/// Fail-closed approval queue enforcing single-use `approved_once` consumption bound to `payload_sha256`.
#[derive(Clone)]
pub struct ApprovalQueue {
    db: Database,
    permissions: PermissionManager,
    audit: AuditLogger,
    events: Arc<dyn EventBus>,
}

impl ApprovalQueue {
    pub fn new(
        db: Database,
        permissions: PermissionManager,
        audit: AuditLogger,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            db,
            permissions,
            audit,
            events,
        }
    }

    pub fn create(&self, input: CreateApprovalRequest) -> AppResult<ApprovalRequest> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now();
        let ttl = input.ttl_seconds.unwrap_or(900).clamp(30, 86_400);
        let expires_at = (now + Duration::seconds(ttl)).to_rfc3339();
        let payload_sha256 = hash_payload(&input.payload_summary);
        let payload_json = serde_json::to_string(&input.payload_summary)?;

        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO approval_requests (
                id, category, actor_type, actor_id, run_id, domain, action, resource,
                payload_summary_json, payload_sha256, status, rule_id, decision_note,
                tainted, expires_at, created_at, decided_at, consumed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'pending', NULL, NULL, ?11, ?12, ?13, NULL, NULL)",
            params![
                id,
                input.category.as_str(),
                input.actor_type,
                input.actor_id,
                input.run_id,
                input.domain.as_str(),
                input.action,
                input.resource,
                payload_json,
                payload_sha256,
                i32::from(input.tainted),
                expires_at,
                now.to_rfc3339(),
            ],
        )?;
        drop(conn);

        let _ = self.audit.append(AuditEntryInput {
            actor_type: input.actor_type,
            actor_id: input.actor_id,
            run_id: input.run_id,
            domain: input.domain.as_str().to_owned(),
            action: input.action.clone(),
            resource: input.resource.clone(),
            decision: "require_approval".to_owned(),
            approval_id: Some(id.clone()),
            rule_id: None,
            tainted: input.tainted,
            summary: format!(
                "Approval requested ({}): {} on {}",
                input.category.as_str(),
                input.action,
                input.resource
            ),
            outcome: "pending".to_owned(),
            error_code: None,
        });

        self.events.publish(DomainEvent::ApprovalUpdated {
            approval_id: id.clone(),
            status: "pending".to_owned(),
        });

        self.get(&id)?
            .ok_or_else(|| AppError::internal("Created approval request missing"))
    }

    pub fn decide(
        &self,
        approval_id: &str,
        decision: ApprovalDecision,
        note: Option<String>,
    ) -> AppResult<ApprovalRequest> {
        let existing = self
            .get(approval_id)?
            .ok_or_else(|| AppError::not_found(format!("Approval '{approval_id}' not found")))?;

        if existing.status != ApprovalStatus::Pending {
            return Err(AppError::validation(format!(
                "Approval '{approval_id}' is already {:?}",
                existing.status
            )));
        }

        let now = Utc::now().to_rfc3339();
        if existing.expires_at.as_str() <= now.as_str() {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE approval_requests SET status = 'expired', decided_at = ?1 WHERE id = ?2 AND status = 'pending'",
                params![now, approval_id],
            )?;
            drop(conn);
            return Err(AppError::timeout("Approval request has expired"));
        }

        // Security invariant: tainted requests cannot create reusable trusted rules!
        let (new_status, rule_id, audit_decision) = match decision {
            ApprovalDecision::ApproveOnce => (ApprovalStatus::ApprovedOnce, None, "approved_once"),
            ApprovalDecision::ApproveAndCreateRule => {
                if existing.tainted {
                    return Err(AppError::permission_denied(
                        "Cannot create a trusted rule from tainted untrusted context; approve once or deny instead",
                    ));
                }
                let rule = self.permissions.upsert_rule(NewPermissionRule {
                    scope_type: ScopeType::Global,
                    scope_id: None,
                    domain: existing.domain,
                    resource_pattern: existing.resource.clone(),
                    action: existing.action.clone(),
                    decision: RuleDecision::AllowRule,
                    created_by: "user_approval".to_owned(),
                    note: note.clone(),
                    expires_at: None,
                })?;
                (
                    ApprovalStatus::ApprovedRuleCreated,
                    Some(rule.id),
                    "approved_rule",
                )
            }
            ApprovalDecision::Deny => (ApprovalStatus::Denied, None, "denied"),
        };

        let conn = self.db.lock()?;
        let affected = conn.execute(
            "UPDATE approval_requests
             SET status = ?1, rule_id = ?2, decision_note = ?3, decided_at = ?4
             WHERE id = ?5 AND status = 'pending'",
            params![new_status.as_str(), rule_id, note, now, approval_id],
        )?;
        drop(conn);

        if affected != 1 {
            return Err(AppError::validation("Approval state changed concurrently"));
        }

        let _ = self.audit.append(AuditEntryInput {
            actor_type: "user".to_owned(),
            actor_id: None,
            run_id: existing.run_id.clone(),
            domain: existing.domain.as_str().to_owned(),
            action: existing.action.clone(),
            resource: existing.resource.clone(),
            decision: audit_decision.to_owned(),
            approval_id: Some(approval_id.to_owned()),
            rule_id,
            tainted: existing.tainted,
            summary: format!("Approval {approval_id} marked {}", new_status.as_str()),
            outcome: if matches!(new_status, ApprovalStatus::Denied) {
                "cancelled".to_owned()
            } else {
                "ok".to_owned()
            },
            error_code: None,
        });

        self.events.publish(DomainEvent::ApprovalUpdated {
            approval_id: approval_id.to_owned(),
            status: new_status.as_str().to_owned(),
        });

        self.get(approval_id)?
            .ok_or_else(|| AppError::internal("Approval disappeared after update"))
    }

    /// Atomically consumes a single-use approval ONLY if `payload_sha256` matches and it has not expired.
    pub fn consume_once(&self, approval_id: &str, payload: &Value) -> AppResult<()> {
        let provided_hash = hash_payload(payload);
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT status, payload_sha256, expires_at FROM approval_requests WHERE id = ?1",
                params![approval_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        let Some((status, stored_hash, expires_at)) = row else {
            return Err(AppError::not_found("Approval request not found"));
        };
        if status != "approved_once" && status != "approved_rule_created" {
            return Err(AppError::permission_denied(format!(
                "Approval cannot be consumed from status '{status}'"
            )));
        }
        if stored_hash != provided_hash {
            return Err(AppError::permission_denied(
                "Approval payload hash mismatch; replay rejected",
            ));
        }
        if expires_at.as_str() <= now.as_str() {
            conn.execute(
                "UPDATE approval_requests SET status = 'expired' WHERE id = ?1",
                params![approval_id],
            )?;
            return Err(AppError::timeout("Approval expired before consumption"));
        }

        let affected = conn.execute(
            "UPDATE approval_requests
             SET status = 'consumed', consumed_at = ?1
             WHERE id = ?2 AND status IN ('approved_once', 'approved_rule_created') AND payload_sha256 = ?3",
            params![now, approval_id, provided_hash],
        )?;
        if affected != 1 {
            return Err(AppError::permission_denied(
                "Approval was already consumed or modified",
            ));
        }
        Ok(())
    }

    /// Expires all stale `pending` approvals on boot (fail-closed — never auto-approves).
    pub fn expire_pending_on_boot(&self) -> AppResult<u64> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        let affected = conn.execute(
            "UPDATE approval_requests SET status = 'expired', decided_at = ?1 WHERE status = 'pending'",
            params![now],
        )?;
        Ok(affected as u64)
    }

    pub fn pending_count(&self) -> AppResult<u64> {
        let conn = self.db.lock()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM approval_requests WHERE status = 'pending'",
            [],
            |r| r.get(0),
        )?;
        Ok(count.max(0) as u64)
    }

    pub fn list(&self, status_filter: Option<&str>, limit: u32) -> AppResult<Vec<ApprovalRequest>> {
        let clamped = limit.clamp(1, 200) as i64;
        let conn = self.db.lock()?;
        let mut out = Vec::new();
        if let Some(status) = status_filter {
            let mut stmt = conn.prepare(
                "SELECT id, category, actor_type, actor_id, run_id, domain, action, resource,
                        payload_summary_json, payload_sha256, status, rule_id, decision_note,
                        tainted, expires_at, created_at, decided_at, consumed_at
                 FROM approval_requests WHERE status = ?1 ORDER BY created_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![status, clamped], map_approval_row)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, category, actor_type, actor_id, run_id, domain, action, resource,
                        payload_summary_json, payload_sha256, status, rule_id, decision_note,
                        tainted, expires_at, created_at, decided_at, consumed_at
                 FROM approval_requests ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![clamped], map_approval_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn get(&self, id: &str) -> AppResult<Option<ApprovalRequest>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, category, actor_type, actor_id, run_id, domain, action, resource,
                    payload_summary_json, payload_sha256, status, rule_id, decision_note,
                    tainted, expires_at, created_at, decided_at, consumed_at
             FROM approval_requests WHERE id = ?1",
            params![id],
            map_approval_row,
        )
        .optional()
        .map_err(AppError::from)
    }
}

fn map_approval_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ApprovalRequest> {
    let cat_raw: String = row.get(1)?;
    let dom_raw: String = row.get(5)?;
    let payload_raw: String = row.get(8)?;
    let status_raw: String = row.get(10)?;
    let tainted_int: i32 = row.get(13)?;

    Ok(ApprovalRequest {
        id: row.get(0)?,
        category: ApprovalCategory::parse(&cat_raw).unwrap_or(ApprovalCategory::IrreversibleOps),
        actor_type: row.get(2)?,
        actor_id: row.get(3)?,
        run_id: row.get(4)?,
        domain: PermissionDomain::parse(&dom_raw).unwrap_or(PermissionDomain::ExecutionLimits),
        action: row.get(6)?,
        resource: row.get(7)?,
        payload_summary: serde_json::from_str(&payload_raw)
            .unwrap_or(Value::Object(Default::default())),
        payload_sha256: row.get(9)?,
        status: ApprovalStatus::parse(&status_raw).unwrap_or(ApprovalStatus::Expired),
        rule_id: row.get(11)?,
        decision_note: row.get(12)?,
        tainted: tainted_int != 0,
        expires_at: row.get(14)?,
        created_at: row.get(15)?,
        decided_at: row.get(16)?,
        consumed_at: row.get(17)?,
    })
}
