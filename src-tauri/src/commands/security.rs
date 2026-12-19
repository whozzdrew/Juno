use crate::state::AppState;
use juno_core::credentials::{SecretInfo, validate_user_key_ref};
use juno_core::error::AppError;
use juno_core::permissions::{
    ApprovalDecision, ApprovalRequest, AuditEntry, AuditVerification, DomainPolicySummary,
    PermissionDomain, PermissionRule, RuleDecision,
};
use tauri::State;

#[tauri::command]
pub async fn list_permission_domains(
    state: State<'_, AppState>,
) -> Result<Vec<DomainPolicySummary>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.permissions.domain_summaries())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_permission_rules(
    state: State<'_, AppState>,
    include_revoked: Option<bool>,
) -> Result<Vec<PermissionRule>, AppError> {
    let core = state.core.clone();
    let include = include_revoked.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || core.permissions.list_rules(include))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn set_domain_policy(
    state: State<'_, AppState>,
    domain: PermissionDomain,
    decision: RuleDecision,
    note: Option<String>,
) -> Result<PermissionRule, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.permissions
            .set_global_domain_decision(domain, decision, note)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn revoke_permission_rule(
    state: State<'_, AppState>,
    rule_id: String,
) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.permissions.revoke_rule(&rule_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_approvals(
    state: State<'_, AppState>,
    status: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<ApprovalRequest>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(50);
    tauri::async_runtime::spawn_blocking(move || core.approvals.list(status.as_deref(), lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn decide_approval(
    state: State<'_, AppState>,
    approval_id: String,
    decision: ApprovalDecision,
    note: Option<String>,
) -> Result<ApprovalRequest, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.approvals.decide(&approval_id, decision, note)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_audit_logs(
    state: State<'_, AppState>,
    domain: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<AuditEntry>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(100);
    tauri::async_runtime::spawn_blocking(move || core.audit.list(lim, domain.as_deref()))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn verify_audit_chain(state: State<'_, AppState>) -> Result<AuditVerification, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.audit.verify_chain())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

/// Returns only existence and last-4 metadata — raw secrets and internal DEK refs never cross IPC.
#[tauri::command]
pub async fn get_secret_info(
    state: State<'_, AppState>,
    key_ref: String,
) -> Result<SecretInfo, AppError> {
    validate_user_key_ref(&key_ref)?;
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.secrets.info(&key_ref))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
