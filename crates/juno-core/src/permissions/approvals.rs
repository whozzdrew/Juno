use super::approvals_types::{
    ApprovalDecision, ApprovalRequest, ApprovalStatus, CreateApprovalRequest, RuleScope,
    hash_payload, map_approval_row, query_approval_tx, resolve_rule_scope,
};
use super::matcher::is_expired_rfc3339;
use super::{
    AuditEntryInput, AuditLogger, NewPermissionRule, PermissionManager, RuleDecision,
    insert_rule_tx,
};
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use chrono::{Duration, Utc};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

/// Fail-closed approval queue enforcing atomic rule creation and single-use `approved_once`
/// consumption bound to `payload_sha256`.
#[derive(Clone)]
pub struct ApprovalQueue {
    db: Database,
    _permissions: PermissionManager,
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
            _permissions: permissions,
            audit,
            events,
        }
    }

    pub fn create(&self, input: CreateApprovalRequest) -> AppResult<ApprovalRequest> {
        let id = Uuid::now_v7().to_string();
        let now = Utc::now();
        let ttl = input.ttl_seconds.unwrap_or(900).clamp(30, 86_400);
        let expires_at = (now + Duration::seconds(ttl)).to_rfc3339();
        let created_at = now.to_rfc3339();
        let payload_sha256 = hash_payload(&input.payload_summary);
        let payload_json = serde_json::to_string(&input.payload_summary)?;

        let mut conn = self.db.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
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
                created_at,
            ],
        )?;

        let audit_entry = self.audit.append_tx(
            &tx,
            AuditEntryInput {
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
            },
        )?;

        let created = query_approval_tx(&tx, &id)?
            .ok_or_else(|| AppError::internal("Created approval request missing"))?;
        tx.commit()?;
        drop(conn);

        self.audit.publish_appended(&audit_entry);
        self.events.publish(DomainEvent::ApprovalUpdated {
            approval_id: id,
            status: "pending".to_owned(),
        });
        Ok(created)
    }

    pub fn decide(
        &self,
        approval_id: &str,
        decision: ApprovalDecision,
        note: Option<String>,
    ) -> AppResult<ApprovalRequest> {
        self.decide_with_scope(approval_id, decision, note, None)
    }

    /// Atomically checks pending status & expiry, updates the approval row, optionally creates a
    /// narrowly scoped `AllowRule`, and appends audit entries inside one `BEGIN IMMEDIATE` transaction.
    pub fn decide_with_scope(
        &self,
        approval_id: &str,
        decision: ApprovalDecision,
        note: Option<String>,
        rule_scope: Option<RuleScope>,
    ) -> AppResult<ApprovalRequest> {
        let mut conn = self.db.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        let existing = query_approval_tx(&tx, approval_id)?
            .ok_or_else(|| AppError::not_found(format!("Approval '{approval_id}' not found")))?;

        if existing.status != ApprovalStatus::Pending {
            return Err(AppError::validation(format!(
                "Approval '{approval_id}' is already {:?}",
                existing.status
            )));
        }

        let now_dt = Utc::now();
        let now = now_dt.to_rfc3339();
        if is_expired_rfc3339(&existing.expires_at, now_dt) {
            tx.execute(
                "UPDATE approval_requests SET status = 'expired', decided_at = ?1 WHERE id = ?2 AND status = 'pending'",
                params![now, approval_id],
            )?;
            let exp_audit = self.audit.append_tx(
                &tx,
                AuditEntryInput {
                    actor_type: "user".to_owned(),
                    actor_id: None,
                    run_id: existing.run_id.clone(),
                    domain: existing.domain.as_str().to_owned(),
                    action: existing.action.clone(),
                    resource: existing.resource.clone(),
                    decision: "expired".to_owned(),
                    approval_id: Some(approval_id.to_owned()),
                    rule_id: None,
                    tainted: existing.tainted,
                    summary: format!("Approval {approval_id} expired before decision"),
                    outcome: "cancelled".to_owned(),
                    error_code: None,
                },
            )?;
            tx.commit()?;
            drop(conn);
            self.audit.publish_appended(&exp_audit);
            self.events.publish(DomainEvent::ApprovalUpdated {
                approval_id: approval_id.to_owned(),
                status: "expired".to_owned(),
            });
            return Err(AppError::timeout("Approval request has expired"));
        }

        let (new_status, audit_decision, resolved_scope) = match decision {
            ApprovalDecision::ApproveOnce => (ApprovalStatus::ApprovedOnce, "approved_once", None),
            ApprovalDecision::Deny => (ApprovalStatus::Denied, "denied", None),
            ApprovalDecision::ApproveAndCreateRule => {
                if existing.tainted {
                    return Err(AppError::permission_denied(
                        "Cannot create a trusted rule from tainted untrusted context; approve once or deny instead",
                    ));
                }
                if existing.resource.contains('*') || existing.action.contains('*') {
                    return Err(AppError::validation(
                        "Cannot auto-create a wildcard rule from an approval; use approve_once or add an explicit rule in Security Settings",
                    ));
                }
                let scope = resolve_rule_scope(&existing, rule_scope)?;
                (
                    ApprovalStatus::ApprovedRuleCreated,
                    "approved_rule",
                    Some(scope),
                )
            }
        };

        let affected = tx.execute(
            "UPDATE approval_requests
             SET status = ?1, decision_note = ?2, decided_at = ?3
             WHERE id = ?4 AND status = 'pending'",
            params![new_status.as_str(), note, now, approval_id],
        )?;
        if affected != 1 {
            return Err(AppError::validation("Approval state changed concurrently"));
        }

        let mut audit_entries = Vec::new();
        let mut created_rule_id = None;
        let mut permission_changed_domain = None;

        if let Some((scope_type, scope_id)) = resolved_scope {
            let (rule, rule_audit) = insert_rule_tx(
                &tx,
                &self.audit,
                NewPermissionRule {
                    scope_type,
                    scope_id,
                    domain: existing.domain,
                    resource_pattern: existing.resource.clone(),
                    action: existing.action.clone(),
                    decision: RuleDecision::AllowRule,
                    created_by: "user_approval".to_owned(),
                    note: note.clone(),
                    expires_at: None,
                },
            )?;
            tx.execute(
                "UPDATE approval_requests SET rule_id = ?1 WHERE id = ?2",
                params![rule.id, approval_id],
            )?;
            created_rule_id = Some(rule.id);
            permission_changed_domain = Some(existing.domain.as_str().to_owned());
            audit_entries.push(rule_audit);
        }

        let decision_audit = self.audit.append_tx(
            &tx,
            AuditEntryInput {
                actor_type: "user".to_owned(),
                actor_id: None,
                run_id: existing.run_id.clone(),
                domain: existing.domain.as_str().to_owned(),
                action: existing.action.clone(),
                resource: existing.resource.clone(),
                decision: audit_decision.to_owned(),
                approval_id: Some(approval_id.to_owned()),
                rule_id: created_rule_id,
                tainted: existing.tainted,
                summary: format!("Approval {approval_id} marked {}", new_status.as_str()),
                outcome: if matches!(new_status, ApprovalStatus::Denied) {
                    "cancelled".to_owned()
                } else {
                    "ok".to_owned()
                },
                error_code: None,
            },
        )?;
        audit_entries.push(decision_audit);

        let updated = query_approval_tx(&tx, approval_id)?
            .ok_or_else(|| AppError::internal("Approval disappeared after update"))?;
        tx.commit()?;
        drop(conn);

        if let Some(domain) = permission_changed_domain {
            self.events
                .publish(DomainEvent::PermissionChanged { domain });
        }
        for entry in &audit_entries {
            self.audit.publish_appended(entry);
        }
        self.events.publish(DomainEvent::ApprovalUpdated {
            approval_id: approval_id.to_owned(),
            status: new_status.as_str().to_owned(),
        });
        Ok(updated)
    }

    /// Atomically consumes a single-use approval ONLY if `payload_sha256` matches and it has not expired.
    pub fn consume_once(&self, approval_id: &str, payload: &Value) -> AppResult<()> {
        let provided_hash = hash_payload(payload);
        let now_dt = Utc::now();
        let now = now_dt.to_rfc3339();
        let mut conn = self.db.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        let existing = query_approval_tx(&tx, approval_id)?
            .ok_or_else(|| AppError::not_found("Approval request not found"))?;

        if existing.status != ApprovalStatus::ApprovedOnce
            && existing.status != ApprovalStatus::ApprovedRuleCreated
        {
            return Err(AppError::permission_denied(format!(
                "Approval cannot be consumed from status '{}'",
                existing.status.as_str()
            )));
        }
        if existing.payload_sha256 != provided_hash {
            let audit_entry = self.audit.append_tx(
                &tx,
                AuditEntryInput {
                    actor_type: existing.actor_type.clone(),
                    actor_id: existing.actor_id.clone(),
                    run_id: existing.run_id.clone(),
                    domain: existing.domain.as_str().to_owned(),
                    action: "approval_consume_rejected".to_owned(),
                    resource: existing.resource.clone(),
                    decision: "deny".to_owned(),
                    approval_id: Some(approval_id.to_owned()),
                    rule_id: existing.rule_id.clone(),
                    tainted: existing.tainted,
                    summary: format!(
                        "Approval {approval_id} consume rejected: payload hash mismatch"
                    ),
                    outcome: "error".to_owned(),
                    error_code: Some("PermissionDenied".to_owned()),
                },
            )?;
            tx.commit()?;
            drop(conn);
            self.audit.publish_appended(&audit_entry);
            return Err(AppError::permission_denied(
                "Approval payload hash mismatch; replay rejected",
            ));
        }
        if is_expired_rfc3339(&existing.expires_at, now_dt) {
            tx.execute(
                "UPDATE approval_requests SET status = 'expired', decided_at = COALESCE(decided_at, ?1)
                 WHERE id = ?2 AND status IN ('approved_once', 'approved_rule_created')",
                params![now, approval_id],
            )?;
            let audit_entry = self.audit.append_tx(
                &tx,
                AuditEntryInput {
                    actor_type: existing.actor_type.clone(),
                    actor_id: existing.actor_id.clone(),
                    run_id: existing.run_id.clone(),
                    domain: existing.domain.as_str().to_owned(),
                    action: "approval_expired".to_owned(),
                    resource: existing.resource.clone(),
                    decision: "expired".to_owned(),
                    approval_id: Some(approval_id.to_owned()),
                    rule_id: existing.rule_id.clone(),
                    tainted: existing.tainted,
                    summary: format!("Approval {approval_id} expired before consumption"),
                    outcome: "cancelled".to_owned(),
                    error_code: None,
                },
            )?;
            tx.commit()?;
            drop(conn);
            self.audit.publish_appended(&audit_entry);
            self.events.publish(DomainEvent::ApprovalUpdated {
                approval_id: approval_id.to_owned(),
                status: "expired".to_owned(),
            });
            return Err(AppError::timeout("Approval expired before consumption"));
        }

        let affected = tx.execute(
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
        let audit_entry = self.audit.append_tx(
            &tx,
            AuditEntryInput {
                actor_type: existing.actor_type,
                actor_id: existing.actor_id,
                run_id: existing.run_id,
                domain: existing.domain.as_str().to_owned(),
                action: "approval_consumed".to_owned(),
                resource: existing.resource,
                decision: "info".to_owned(),
                approval_id: Some(approval_id.to_owned()),
                rule_id: existing.rule_id,
                tainted: existing.tainted,
                summary: format!("Approval {approval_id} consumed once"),
                outcome: "ok".to_owned(),
                error_code: None,
            },
        )?;
        tx.commit()?;
        drop(conn);

        self.audit.publish_appended(&audit_entry);
        self.events.publish(DomainEvent::ApprovalUpdated {
            approval_id: approval_id.to_owned(),
            status: "consumed".to_owned(),
        });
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
