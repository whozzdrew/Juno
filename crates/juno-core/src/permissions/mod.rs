pub mod approvals;
pub mod audit;

pub use approvals::{
    ApprovalCategory, ApprovalDecision, ApprovalQueue, ApprovalRequest, ApprovalStatus,
    CreateApprovalRequest,
};
pub use audit::{AuditEntry, AuditEntryInput, AuditLogger, AuditVerification};

use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

/// All 13 mandatory permission domains from SPEC §22.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDomain {
    Agents,
    Browser,
    Computer,
    Files,
    Terminal,
    Mcp,
    Api,
    Network,
    Microphone,
    MessageSending,
    Integrations,
    Spending,
    ExecutionLimits,
}

impl PermissionDomain {
    pub const ALL: &'static [PermissionDomain] = &[
        Self::Agents,
        Self::Browser,
        Self::Computer,
        Self::Files,
        Self::Terminal,
        Self::Mcp,
        Self::Api,
        Self::Network,
        Self::Microphone,
        Self::MessageSending,
        Self::Integrations,
        Self::Spending,
        Self::ExecutionLimits,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::Browser => "browser",
            Self::Computer => "computer",
            Self::Files => "files",
            Self::Terminal => "terminal",
            Self::Mcp => "mcp",
            Self::Api => "api",
            Self::Network => "network",
            Self::Microphone => "microphone",
            Self::MessageSending => "message_sending",
            Self::Integrations => "integrations",
            Self::Spending => "spending",
            Self::ExecutionLimits => "execution_limits",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "agents" => Some(Self::Agents),
            "browser" => Some(Self::Browser),
            "computer" => Some(Self::Computer),
            "files" => Some(Self::Files),
            "terminal" => Some(Self::Terminal),
            "mcp" => Some(Self::Mcp),
            "api" => Some(Self::Api),
            "network" => Some(Self::Network),
            "microphone" => Some(Self::Microphone),
            "message_sending" => Some(Self::MessageSending),
            "integrations" => Some(Self::Integrations),
            "spending" => Some(Self::Spending),
            "execution_limits" => Some(Self::ExecutionLimits),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Agents => "Agents",
            Self::Browser => "Browser",
            Self::Computer => "Computer Control",
            Self::Files => "Files",
            Self::Terminal => "Terminal",
            Self::Mcp => "MCP Servers",
            Self::Api => "API Requests",
            Self::Network => "Network Egress",
            Self::Microphone => "Microphone",
            Self::MessageSending => "Message Sending",
            Self::Integrations => "Integrations",
            Self::Spending => "Spending",
            Self::ExecutionLimits => "Execution Limits",
        }
    }

    /// Default fail-closed posture when no explicit rule matches.
    pub fn default_decision(&self) -> RuleDecision {
        match self {
            Self::Computer
            | Self::Browser
            | Self::Terminal
            | Self::Microphone
            | Self::MessageSending
            | Self::Spending => RuleDecision::Ask,
            Self::Agents
            | Self::Files
            | Self::Mcp
            | Self::Api
            | Self::Network
            | Self::Integrations
            | Self::ExecutionLimits => RuleDecision::Ask,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeType {
    Global,
    Project,
    Agent,
}

impl ScopeType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Project => "project",
            Self::Agent => "agent",
        }
    }

    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw {
            "global" => Ok(Self::Global),
            "project" => Ok(Self::Project),
            "agent" => Ok(Self::Agent),
            other => Err(AppError::validation(format!("Unknown scope_type: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleDecision {
    Allow,
    Deny,
    Ask,
    AllowRule,
}

impl RuleDecision {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::Ask => "ask",
            Self::AllowRule => "allow_rule",
        }
    }

    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw {
            "allow" => Ok(Self::Allow),
            "deny" => Ok(Self::Deny),
            "ask" => Ok(Self::Ask),
            "allow_rule" => Ok(Self::AllowRule),
            other => Err(AppError::validation(format!("Unknown decision: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRule {
    pub id: String,
    pub scope_type: ScopeType,
    pub scope_id: Option<String>,
    pub domain: PermissionDomain,
    pub resource_pattern: String,
    pub action: String,
    pub decision: RuleDecision,
    pub created_by: String,
    pub note: Option<String>,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewPermissionRule {
    pub scope_type: ScopeType,
    pub scope_id: Option<String>,
    pub domain: PermissionDomain,
    pub resource_pattern: String,
    pub action: String,
    pub decision: RuleDecision,
    pub created_by: String,
    pub note: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionCheckRequest {
    pub domain: String,
    pub project_id: Option<String>,
    pub agent_id: Option<String>,
    pub resource: String,
    pub action: String,
    pub tainted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PermissionOutcome {
    Allow {
        rule_id: String,
        reason: String,
    },
    Deny {
        rule_id: Option<String>,
        reason: String,
    },
    RequireApproval {
        reason: String,
    },
}

/// Central Rust-enforced policy engine.
///
/// Invariants:
/// - Unknown domain fails closed (`Deny`).
/// - Explicit `Deny` ALWAYS beats `Allow` / `AllowRule` (across global, project, and agent scopes).
/// - `browser` and `computer` are strictly isolated (never cross-match).
/// - Tainted execution context downgrades `Allow`/`AllowRule` heuristics to `RequireApproval`.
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
        let resource_pattern = if input.resource_pattern.trim().is_empty() {
            "*".to_owned()
        } else {
            input.resource_pattern.trim().to_owned()
        };
        let action = if input.action.trim().is_empty() {
            "*".to_owned()
        } else {
            input.action.trim().to_owned()
        };
        if input.scope_type != ScopeType::Global
            && input.scope_id.as_deref().unwrap_or("").is_empty()
        {
            return Err(AppError::validation(
                "Project/agent permission rules require a scope_id",
            ));
        }

        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO permissions (id, scope_type, scope_id, domain, resource_pattern, action, decision, created_by, note, expires_at, revoked_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11)",
            params![
                id,
                input.scope_type.as_str(),
                input.scope_id,
                input.domain.as_str(),
                resource_pattern,
                action,
                input.decision.as_str(),
                input.created_by,
                input.note,
                input.expires_at,
                now
            ],
        )?;
        drop(conn);

        let _ = self.audit.append(AuditEntryInput {
            actor_type: "user".to_owned(),
            actor_id: None,
            run_id: None,
            domain: input.domain.as_str().to_owned(),
            action: "permission_rule_created".to_owned(),
            resource: resource_pattern.clone(),
            decision: match input.decision {
                RuleDecision::Deny => "deny",
                RuleDecision::AllowRule => "approved_rule",
                RuleDecision::Allow => "allow",
                RuleDecision::Ask => "require_approval",
            }
            .to_owned(),
            approval_id: None,
            rule_id: Some(id.clone()),
            tainted: false,
            summary: format!(
                "Created {} rule on {} ({} / {})",
                input.decision.as_str(),
                input.domain.as_str(),
                resource_pattern,
                action
            ),
            outcome: "ok".to_owned(),
            error_code: None,
        });

        self.events.publish(DomainEvent::PermissionChanged {
            domain: input.domain.as_str().to_owned(),
        });

        self.get_rule(&id)?
            .ok_or_else(|| AppError::internal("Inserted permission rule missing"))
    }

    pub fn set_global_domain_decision(
        &self,
        domain: PermissionDomain,
        decision: RuleDecision,
        note: Option<String>,
    ) -> AppResult<PermissionRule> {
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.db.lock()?;
            conn.execute(
                "UPDATE permissions SET revoked_at = ?1
                 WHERE scope_type = 'global' AND domain = ?2 AND resource_pattern = '*' AND action = '*' AND revoked_at IS NULL",
                params![now, domain.as_str()],
            )?;
        }
        self.upsert_rule(NewPermissionRule {
            scope_type: ScopeType::Global,
            scope_id: None,
            domain,
            resource_pattern: "*".to_owned(),
            action: "*".to_owned(),
            decision,
            created_by: "user".to_owned(),
            note,
            expires_at: None,
        })
    }

    pub fn revoke_rule(&self, rule_id: &str) -> AppResult<()> {
        let existing = self
            .get_rule(rule_id)?
            .ok_or_else(|| AppError::not_found(format!("Permission rule '{rule_id}' not found")))?;
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE permissions SET revoked_at = ?1 WHERE id = ?2",
            params![now, rule_id],
        )?;
        drop(conn);

        let _ = self.audit.append(AuditEntryInput {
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
        });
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

        let now = Utc::now().to_rfc3339();
        let mut best_allow: Option<(u8, &PermissionRule)> = None;
        let mut matched_ask = false;

        for rule in &rules {
            // Strict domain isolation — browser NEVER implies computer or vice versa.
            if rule.domain != domain {
                continue;
            }
            if let Some(exp) = &rule.expires_at
                && exp.as_str() <= now.as_str()
            {
                continue;
            }
            let scope_rank = match rule.scope_type {
                ScopeType::Agent => {
                    if rule.scope_id.is_some() && rule.scope_id == req.agent_id {
                        3
                    } else {
                        continue;
                    }
                }
                ScopeType::Project => {
                    if rule.scope_id.is_some() && rule.scope_id == req.project_id {
                        2
                    } else {
                        continue;
                    }
                }
                ScopeType::Global => 1,
            };

            if !glob_matches(&rule.resource_pattern, &req.resource)
                || !glob_matches(&rule.action, &req.action)
            {
                continue;
            }

            // Explicit deny ALWAYS beats any allow across every scope.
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
            if rule.decision == RuleDecision::Ask {
                matched_ask = true;
            } else if matches!(rule.decision, RuleDecision::Allow | RuleDecision::AllowRule)
                && best_allow.is_none_or(|(rank, _)| scope_rank > rank)
            {
                best_allow = Some((scope_rank, rule));
            }
        }

        if let Some((_, rule)) = best_allow {
            if req.tainted {
                return PermissionOutcome::RequireApproval {
                    reason: format!(
                        "Execution context is tainted by untrusted data; approval required on '{}'",
                        domain.as_str()
                    ),
                };
            }
            if matched_ask && rule.scope_type == ScopeType::Global {
                return PermissionOutcome::RequireApproval {
                    reason: format!("Approval policy applies to '{}'", domain.as_str()),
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

        if matched_ask || domain.default_decision() == RuleDecision::Ask {
            return PermissionOutcome::RequireApproval {
                reason: format!("Default policy requires approval for '{}'", domain.as_str()),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainPolicySummary {
    pub domain: PermissionDomain,
    pub label: String,
    pub default_decision: RuleDecision,
    pub active_rule_count: u64,
    pub isolated_note: Option<String>,
}

fn map_rule_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PermissionRule> {
    let scope_raw: String = row.get(1)?;
    let domain_raw: String = row.get(3)?;
    let decision_raw: String = row.get(6)?;
    let scope_type = ScopeType::parse(&scope_raw).unwrap_or(ScopeType::Global);
    let domain = PermissionDomain::parse(&domain_raw).unwrap_or(PermissionDomain::ExecutionLimits);
    let decision = RuleDecision::parse(&decision_raw).unwrap_or(RuleDecision::Deny);
    Ok(PermissionRule {
        id: row.get(0)?,
        scope_type,
        scope_id: row.get(2)?,
        domain,
        resource_pattern: row.get(4)?,
        action: row.get(5)?,
        decision,
        created_by: row.get(7)?,
        note: row.get(8)?,
        expires_at: row.get(9)?,
        revoked_at: row.get(10)?,
        created_at: row.get(11)?,
    })
}

fn glob_matches(pattern: &str, value: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return value.starts_with(prefix);
    }
    pattern == value
}
