use crate::state::AppState;
use juno_core::credentials::SecretInfo;
use juno_core::error::AppError;
use juno_core::permissions::{
    ApprovalDecision, ApprovalRequest, AuditEntry, AuditVerification, DomainPolicySummary,
    PermissionDomain, PermissionRule, RuleDecision,
};
use tauri::State;

#[tauri::command]
pub fn list_permission_domains(
    state: State<'_, AppState>,
) -> Result<Vec<DomainPolicySummary>, AppError> {
    state.core.permissions.domain_summaries()
}

#[tauri::command]
pub fn list_permission_rules(
    state: State<'_, AppState>,
    include_revoked: Option<bool>,
) -> Result<Vec<PermissionRule>, AppError> {
    state
        .core
        .permissions
        .list_rules(include_revoked.unwrap_or(false))
}

#[tauri::command]
pub fn set_domain_policy(
    state: State<'_, AppState>,
    domain: PermissionDomain,
    decision: RuleDecision,
    note: Option<String>,
) -> Result<PermissionRule, AppError> {
    state
        .core
        .permissions
        .set_global_domain_decision(domain, decision, note)
}

#[tauri::command]
pub fn revoke_permission_rule(state: State<'_, AppState>, rule_id: String) -> Result<(), AppError> {
    state.core.permissions.revoke_rule(&rule_id)
}

#[tauri::command]
pub fn list_approvals(
    state: State<'_, AppState>,
    status: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<ApprovalRequest>, AppError> {
    state
        .core
        .approvals
        .list(status.as_deref(), limit.unwrap_or(50))
}

#[tauri::command]
pub fn decide_approval(
    state: State<'_, AppState>,
    approval_id: String,
    decision: ApprovalDecision,
    note: Option<String>,
) -> Result<ApprovalRequest, AppError> {
    state.core.approvals.decide(&approval_id, decision, note)
}

#[tauri::command]
pub fn list_audit_logs(
    state: State<'_, AppState>,
    domain: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<AuditEntry>, AppError> {
    state
        .core
        .audit
        .list(limit.unwrap_or(100), domain.as_deref())
}

#[tauri::command]
pub fn verify_audit_chain(state: State<'_, AppState>) -> Result<AuditVerification, AppError> {
    state.core.audit.verify_chain()
}

/// Returns only existence and last-4 metadata — raw secrets never cross IPC.
#[tauri::command]
pub fn get_secret_info(
    state: State<'_, AppState>,
    key_ref: String,
) -> Result<SecretInfo, AppError> {
    state.core.secrets.info(&key_ref)
}
