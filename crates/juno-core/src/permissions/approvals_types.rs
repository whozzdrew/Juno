use super::PermissionDomain;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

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

/// Explicit rule scope requested when approving an action with `ApproveAndCreateRule`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope_type", content = "scope_id", rename_all = "snake_case")]
pub enum RuleScope {
    Global,
    Project(String),
    Agent(String),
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

pub(super) fn resolve_rule_scope(
    existing: &ApprovalRequest,
    explicit: Option<RuleScope>,
) -> AppResult<(super::ScopeType, Option<String>)> {
    match explicit {
        Some(RuleScope::Global) => Ok((super::ScopeType::Global, None)),
        Some(RuleScope::Project(id)) => {
            let trimmed = id.trim();
            if trimmed.is_empty() {
                return Err(AppError::validation("Project rule_scope cannot be empty"));
            }
            Ok((super::ScopeType::Project, Some(trimmed.to_owned())))
        }
        Some(RuleScope::Agent(id)) => {
            let trimmed = id.trim();
            if trimmed.is_empty() {
                return Err(AppError::validation("Agent rule_scope cannot be empty"));
            }
            Ok((super::ScopeType::Agent, Some(trimmed.to_owned())))
        }
        None => {
            if existing.actor_type == "agent"
                && let Some(aid) = existing
                    .actor_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                return Ok((super::ScopeType::Agent, Some(aid.to_owned())));
            }
            Err(AppError::validation(
                "ApproveAndCreateRule requires an agent actor_id or an explicit rule_scope (global, project, or agent)",
            ))
        }
    }
}

pub(super) fn query_approval_tx(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
) -> AppResult<Option<ApprovalRequest>> {
    use rusqlite::{OptionalExtension, params};
    tx.query_row(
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

pub(super) fn map_approval_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ApprovalRequest> {
    let cat_raw: String = row.get(1)?;
    let dom_raw: String = row.get(5)?;
    let payload_raw: String = row.get(8)?;
    let status_raw: String = row.get(10)?;
    let tainted_int: i32 = row.get(13)?;

    let category = ApprovalCategory::parse(&cat_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let domain = PermissionDomain::parse(&dom_raw).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            5,
            rusqlite::types::Type::Text,
            Box::new(AppError::validation(format!(
                "Unknown permission domain: {dom_raw}"
            ))),
        )
    })?;
    let payload_summary = serde_json::from_str(&payload_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let status = ApprovalStatus::parse(&status_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(10, rusqlite::types::Type::Text, Box::new(e))
    })?;

    Ok(ApprovalRequest {
        id: row.get(0)?,
        category,
        actor_type: row.get(2)?,
        actor_id: row.get(3)?,
        run_id: row.get(4)?,
        domain,
        action: row.get(6)?,
        resource: row.get(7)?,
        payload_summary,
        payload_sha256: row.get(9)?,
        status,
        rule_id: row.get(11)?,
        decision_note: row.get(12)?,
        tainted: tainted_int != 0,
        expires_at: row.get(14)?,
        created_at: row.get(15)?,
        decided_at: row.get(16)?,
        consumed_at: row.get(17)?,
    })
}
