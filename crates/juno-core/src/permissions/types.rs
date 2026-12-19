use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainPolicySummary {
    pub domain: PermissionDomain,
    pub label: String,
    pub default_decision: RuleDecision,
    pub active_rule_count: u64,
    pub isolated_note: Option<String>,
}

pub(super) fn insert_rule_tx(
    tx: &rusqlite::Transaction<'_>,
    audit: &super::AuditLogger,
    input: NewPermissionRule,
) -> AppResult<(PermissionRule, super::AuditEntry)> {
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
    let scope_id = input.scope_id.map(|s| s.trim().to_owned());
    if input.scope_type != ScopeType::Global && scope_id.as_deref().unwrap_or("").is_empty() {
        return Err(AppError::validation(
            "Project/agent permission rules require a scope_id",
        ));
    }
    let normalized_expiry =
        super::matcher::parse_and_normalize_expiry(input.expires_at.as_deref())?;

    let id = uuid::Uuid::now_v7().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    tx.execute(
        "INSERT INTO permissions (id, scope_type, scope_id, domain, resource_pattern, action, decision, created_by, note, expires_at, revoked_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11)",
        rusqlite::params![
            id,
            input.scope_type.as_str(),
            scope_id,
            input.domain.as_str(),
            resource_pattern,
            action,
            input.decision.as_str(),
            input.created_by,
            input.note,
            normalized_expiry,
            now
        ],
    )?;

    let audit_entry = audit.append_tx(
        tx,
        super::AuditEntryInput {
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
        },
    )?;

    let rule = PermissionRule {
        id,
        scope_type: input.scope_type,
        scope_id,
        domain: input.domain,
        resource_pattern,
        action,
        decision: input.decision,
        created_by: input.created_by,
        note: input.note,
        expires_at: normalized_expiry,
        revoked_at: None,
        created_at: now,
    };
    Ok((rule, audit_entry))
}

pub(super) fn map_rule_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PermissionRule> {
    let scope_raw: String = row.get(1)?;
    let domain_raw: String = row.get(3)?;
    let decision_raw: String = row.get(6)?;

    let scope_type = ScopeType::parse(&scope_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let domain = PermissionDomain::parse(&domain_raw).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            rusqlite::types::Type::Text,
            Box::new(AppError::validation(format!(
                "Unknown permission domain: {domain_raw}"
            ))),
        )
    })?;
    let decision = RuleDecision::parse(&decision_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(e))
    })?;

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
