pub mod approvals;
pub mod approvals_types;
pub mod audit;
mod matcher;
pub mod types;

pub use approvals::ApprovalQueue;
pub use approvals_types::{
    ApprovalCategory, ApprovalDecision, ApprovalRequest, ApprovalStatus, CreateApprovalRequest,
    RuleScope, hash_payload,
};
pub use audit::{AuditEntry, AuditEntryInput, AuditLogger, AuditVerification};
pub use types::{
    DomainPolicySummary, NewPermissionRule, PermissionCheckRequest, PermissionDomain,
    PermissionOutcome, PermissionRule, RuleDecision, ScopeType,
};

use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use chrono::{DateTime, Utc};
use matcher::{glob_matches, matches_resource, pattern_specificity, strictly_dominates};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::sync::Arc;
use types::{insert_rule_tx, map_rule_row};

/// Central Rust-enforced policy engine.
///
/// Invariants:
/// - Unknown domain fails closed (`Deny`).
/// - Explicit `Deny` ALWAYS beats `Ask`, `Allow`, and `AllowRule` across all scopes.
/// - `Ask` beats `Allow`/`AllowRule` unless an `Allow` strictly dominates it on `(scope, resource, action)`.
/// - `browser` and `computer` are strictly isolated (never cross-match).
/// - Tainted execution context downgrades `Allow`/`AllowRule` to `RequireApproval`.
#[derive(Clone)]
pub struct PermissionManager {
    db: Database,
    audit: AuditLogger,
    events: Arc<dyn EventBus>,
}

impl PermissionManager {
    pub fn new(db: Database, audit: AuditLogger, events: Arc<dyn EventBus>) -> Self {
        Self { db, audit, events }
    }

    pub fn list_rules(&self, include_revoked: bool) -> AppResult<Vec<PermissionRule>> {
        let conn = self.db.lock()?;
        let sql = if include_revoked {
            "SELECT id, scope_type, scope_id, domain, resource_pattern, action, decision, created_by, note, expires_at, revoked_at, created_at
             FROM permissions ORDER BY created_at DESC"
        } else {
            "SELECT id, scope_type, scope_id, domain, resource_pattern, action, decision, created_by, note, expires_at, revoked_at, created_at
             FROM permissions WHERE revoked_at IS NULL ORDER BY created_at DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], map_rule_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_rule(&self, input: NewPermissionRule) -> AppResult<PermissionRule> {
        let mut conn = self.db.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (rule, audit_entry) = insert_rule_tx(&tx, &self.audit, input)?;
        tx.commit()?;
        drop(conn);

        self.audit.publish_appended(&audit_entry);
        self.events.publish(DomainEvent::PermissionChanged {
            domain: rule.domain.as_str().to_owned(),
        });
        Ok(rule)
    }

    pub fn set_global_domain_decision(
        &self,
        domain: PermissionDomain,
        decision: RuleDecision,
        note: Option<String>,
    ) -> AppResult<PermissionRule> {
        let now = Utc::now().to_rfc3339();
        let mut conn = self.db.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut audit_entries = Vec::new();

        let mut stmt = tx.prepare(
            "SELECT id FROM permissions
             WHERE scope_type = 'global' AND domain = ?1 AND resource_pattern = '*' AND action = '*' AND revoked_at IS NULL",
        )?;
        let old_ids: Vec<String> = stmt
            .query_map(params![domain.as_str()], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);

        for old_id in old_ids {
            tx.execute(
                "UPDATE permissions SET revoked_at = ?1 WHERE id = ?2",
                params![now, old_id],
            )?;
            let entry = self.audit.append_tx(
                &tx,
                AuditEntryInput {
                    actor_type: "user".to_owned(),
                    actor_id: None,
                    run_id: None,
                    domain: domain.as_str().to_owned(),
                    action: "permission_rule_revoked".to_owned(),
                    resource: "*".to_owned(),
                    decision: "info".to_owned(),
                    approval_id: None,
                    rule_id: Some(old_id.clone()),
                    tainted: false,
                    summary: format!(
                        "Replaced global wildcard rule {old_id} on {}",
                        domain.as_str()
                    ),
                    outcome: "ok".to_owned(),
                    error_code: None,
                },
            )?;
            audit_entries.push(entry);
        }

        let (rule, create_entry) = insert_rule_tx(
            &tx,
            &self.audit,
            NewPermissionRule {
                scope_type: ScopeType::Global,
                scope_id: None,
                domain,
                resource_pattern: "*".to_owned(),
                action: "*".to_owned(),
                decision,
                created_by: "user".to_owned(),
                note,
                expires_at: None,
            },
        )?;
        audit_entries.push(create_entry);
        tx.commit()?;
        drop(conn);

        for entry in &audit_entries {
            self.audit.publish_appended(entry);
        }
        self.events.publish(DomainEvent::PermissionChanged {
            domain: domain.as_str().to_owned(),
        });
        Ok(rule)
    }

    pub fn revoke_rule(&self, rule_id: &str) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let mut conn = self.db.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: PermissionRule = tx
            .query_row(
                "SELECT id, scope_type, scope_id, domain, resource_pattern, action, decision, created_by, note, expires_at, revoked_at, created_at
                 FROM permissions WHERE id = ?1",
                params![rule_id],
                map_rule_row,
            )
            .optional()?
            .ok_or_else(|| AppError::not_found(format!("Permission rule '{rule_id}' not found")))?;

        tx.execute(
            "UPDATE permissions SET revoked_at = ?1 WHERE id = ?2",
            params![now, rule_id],
        )?;

        let audit_entry = self.audit.append_tx(
            &tx,
            AuditEntryInput {
                actor_type: "user".to_owned(),
                actor_id: None,
                run_id: None,
                domain: existing.domain.as_str().to_owned(),
                action: "permission_rule_revoked".to_owned(),
                resource: existing.resource_pattern,
                decision: "info".to_owned(),
                approval_id: None,
                rule_id: Some(rule_id.to_owned()),
                tainted: false,
                summary: format!("Revoked rule {rule_id} on {}", existing.domain.as_str()),
                outcome: "ok".to_owned(),
                error_code: None,
            },
        )?;
        tx.commit()?;
        drop(conn);

        self.audit.publish_appended(&audit_entry);
        self.events.publish(DomainEvent::PermissionChanged {
            domain: existing.domain.as_str().to_owned(),
        });
        Ok(())
    }

    pub fn get_rule(&self, rule_id: &str) -> AppResult<Option<PermissionRule>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, scope_type, scope_id, domain, resource_pattern, action, decision, created_by, note, expires_at, revoked_at, created_at
             FROM permissions WHERE id = ?1",
            params![rule_id],
            map_rule_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    /// Evaluates policy fail-closed. Never allows cross-domain implication (e.g., browser != computer).
    pub fn check(&self, req: &PermissionCheckRequest) -> PermissionOutcome {
        let Some(domain) = PermissionDomain::parse(&req.domain) else {
            return PermissionOutcome::Deny {
                rule_id: None,
                reason: format!(
                    "Unknown permission domain '{}' (fail-closed deny)",
                    req.domain
                ),
            };
        };

        let rules = match self.list_rules(false) {
            Ok(list) => list,
            Err(err) => {
                return PermissionOutcome::Deny {
                    rule_id: None,
                    reason: format!("Permission store error (fail-closed deny): {}", err.message),
                };
            }
        };

        let now_dt = Utc::now();
        let mut asks = Vec::new();
        let mut allows = Vec::new();

        for rule in &rules {
            if rule.domain != domain {
                continue;
            }
            if let Some(exp) = &rule.expires_at {
                match DateTime::parse_from_rfc3339(exp.trim()) {
                    Ok(dt) if dt.with_timezone(&Utc) <= now_dt => continue,
                    Ok(_) => {}
                    Err(_) => {
                        // Fail closed: skip unparseable Allow/AllowRule, KEEP unparseable Deny/Ask active!
                        if matches!(rule.decision, RuleDecision::Allow | RuleDecision::AllowRule) {
                            continue;
                        }
                    }
                }
            }
            let scope_rank = match rule.scope_type {
                ScopeType::Agent => {
                    if rule.scope_id.is_some() && rule.scope_id == req.agent_id {
                        3u8
                    } else {
                        continue;
                    }
                }
                ScopeType::Project => {
                    if rule.scope_id.is_some() && rule.scope_id == req.project_id {
                        2u8
                    } else {
                        continue;
                    }
                }
                ScopeType::Global => 1u8,
            };

            if !matches_resource(&rule.resource_pattern, &req.resource)
                || !glob_matches(&rule.action, &req.action)
            {
                continue;
            }

            if rule.decision == RuleDecision::Deny {
                return PermissionOutcome::Deny {
                    rule_id: Some(rule.id.clone()),
                    reason: format!(
                        "Explicit deny rule ({}) on domain '{}'",
                        rule.scope_type.as_str(),
                        domain.as_str()
                    ),
                };
            }
            let res_spec = pattern_specificity(&rule.resource_pattern);
            let act_spec = pattern_specificity(&rule.action);
            if rule.decision == RuleDecision::Ask {
                asks.push((scope_rank, res_spec, act_spec));
            } else if matches!(rule.decision, RuleDecision::Allow | RuleDecision::AllowRule) {
                allows.push((scope_rank, res_spec, act_spec, rule));
            }
        }

        // An Allow only survives if it strictly dominates every matching Ask rule.
        let winning_allow = allows
            .into_iter()
            .filter(|&(sr, rs, acs, _)| {
                asks.iter()
                    .all(|&ask| strictly_dominates((sr, rs, acs), ask))
            })
            .max_by_key(|&(sr, rs, acs, _)| (sr, rs, acs));

        if let Some((_, _, _, rule)) = winning_allow {
            if req.tainted {
                return PermissionOutcome::RequireApproval {
                    reason: format!(
                        "Execution context is tainted by untrusted data; approval required on '{}'",
                        domain.as_str()
                    ),
                };
            }
            return PermissionOutcome::Allow {
                rule_id: rule.id.clone(),
                reason: format!(
                    "Matched {} {} rule on '{}'",
                    rule.scope_type.as_str(),
                    rule.decision.as_str(),
                    domain.as_str()
                ),
            };
        }

        if !asks.is_empty() || domain.default_decision() == RuleDecision::Ask {
            return PermissionOutcome::RequireApproval {
                reason: format!("Approval policy applies to '{}'", domain.as_str()),
            };
        }

        PermissionOutcome::Deny {
            rule_id: None,
            reason: format!("No matching allow rule for '{}'", domain.as_str()),
        }
    }

    /// Returns effective global summary for all 13 domains for the Security Settings UI.
    pub fn domain_summaries(&self) -> AppResult<Vec<DomainPolicySummary>> {
        let rules = self.list_rules(false)?;
        let mut out = Vec::with_capacity(PermissionDomain::ALL.len());
        for &domain in PermissionDomain::ALL {
            let global_wildcard = rules.iter().find(|r| {
                r.domain == domain
                    && r.scope_type == ScopeType::Global
                    && r.resource_pattern == "*"
                    && r.action == "*"
            });
            let active_rule_count = rules.iter().filter(|r| r.domain == domain).count() as u64;
            out.push(DomainPolicySummary {
                domain,
                label: domain.label().to_owned(),
                default_decision: global_wildcard
                    .map(|r| r.decision)
                    .unwrap_or_else(|| domain.default_decision()),
                active_rule_count,
                isolated_note: match domain {
                    PermissionDomain::Browser => {
                        Some("Isolated from Computer Control — granting one never grants the other.".to_owned())
                    }
                    PermissionDomain::Computer => {
                        Some("Isolated from Browser — requires macOS Accessibility & Screen Recording TCC.".to_owned())
                    }
                    _ => None,
                },
            });
        }
        Ok(out)
    }
}
