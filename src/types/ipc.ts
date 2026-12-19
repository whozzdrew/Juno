export type ErrorCategory =
  | "configuration"
  | "security"
  | "permission"
  | "approval"
  | "platform"
  | "validation"
  | "not_found"
  | "network"
  | "rate_limit"
  | "control_flow"
  | "storage"
  | "internal";

export type ErrorCode =
  | "ProviderNotConfigured"
  | "SecretMissing"
  | "PermissionDenied"
  | "ApprovalRequired"
  | "UnsupportedPlatform"
  | "NotInDesktopRuntime"
  | "Validation"
  | "NotFound"
  | "Network"
  | "RateLimited"
  | "Cancelled"
  | "Timeout"
  | "Internal";

export interface AppError {
  code: ErrorCode;
  message: string;
  category: ErrorCategory;
  recoverable: boolean;
  details?: Record<string, unknown>;
}

export type ThemeMode = "dark" | "light" | "system";
export type LogLevel = "error" | "warn" | "info" | "debug";

export interface AppSettings {
  general: {
    display_name: string;
    launch_at_login: boolean;
    hide_to_tray_on_close: boolean;
  };
  appearance: {
    theme: ThemeMode;
    sidebar_collapsed: boolean;
    right_panel_open: boolean;
    compact_sidebar: boolean;
    reduced_motion: boolean;
  };
  notifications: {
    in_app_enabled: boolean;
    native_enabled: boolean;
    sound_enabled: boolean;
    quiet_hours_enabled: boolean;
    quiet_hours_start: string;
    quiet_hours_end: string;
  };
  privacy: {
    local_only_mode: boolean;
    redact_logs: boolean;
    include_diagnostics_in_export: boolean;
  };
  shortcuts: {
    bindings: Record<string, string>;
  };
  advanced: {
    log_level: LogLevel;
  };
}

export interface DbStatus {
  path: string;
  schema_version: number;
  journal_mode: string;
  foreign_keys: boolean;
  integrity_ok: boolean;
  size_bytes: number;
}

export interface ShellOverview {
  display_name: string;
  pending_approvals: number;
  unread_notifications: number;
  active_jobs: number;
  audit_entries: number;
  providers_configured: number;
  memory_items_count: number;
  projects_count: number;
  db_status: DbStatus;
  keychain_available: boolean;
  keychain_backend: string;
}

export type TccStatus =
  | "granted"
  | "denied"
  | "not_determined"
  | "unsupported"
  | "requires_native_check";

export interface CapabilityDescriptor {
  key: string;
  label: string;
  supported_on_os: boolean;
  implemented_in_phase: number;
  implemented_now: boolean;
  status: TccStatus;
  note: string;
}

export interface PlatformCapabilities {
  os: string;
  arch: string;
  os_version: string;
  is_macos: boolean;
  keychain_available: boolean;
  keychain_backend: string;
  capabilities: CapabilityDescriptor[];
}

export interface RecoveryReport {
  interrupted_jobs: number;
  expired_approvals: number;
  scanned_at: string;
}

export type PermissionDomain =
  | "agents"
  | "browser"
  | "computer"
  | "files"
  | "terminal"
  | "mcp"
  | "api"
  | "network"
  | "microphone"
  | "message_sending"
  | "integrations"
  | "spending"
  | "execution_limits";

export type RuleDecision = "allow" | "deny" | "ask" | "allow_rule";
export type ScopeType = "global" | "project" | "agent";

export interface DomainPolicySummary {
  domain: PermissionDomain;
  label: string;
  default_decision: RuleDecision;
  active_rule_count: number;
  isolated_note: string | null;
}

export interface PermissionRule {
  id: string;
  scope_type: ScopeType;
  scope_id: string | null;
  domain: PermissionDomain;
  resource_pattern: string;
  action: string;
  decision: RuleDecision;
  created_by: string;
  note: string | null;
  expires_at: string | null;
  revoked_at: string | null;
  created_at: string;
}

export type ApprovalCategory =
  | "sending_messages"
  | "purchases_spending"
  | "deleting_important_data"
  | "untrusted_scripts"
  | "security_changes"
  | "sharing_private_info"
  | "irreversible_ops";

export type ApprovalStatus =
  | "pending"
  | "approved_once"
  | "approved_rule_created"
  | "denied"
  | "expired"
  | "cancelled"
  | "consumed";

export type ApprovalDecision = "approve_once" | "approve_and_create_rule" | "deny";

export interface ApprovalRequest {
  id: string;
  category: ApprovalCategory;
  actor_type: string;
  actor_id: string | null;
  run_id: string | null;
  domain: PermissionDomain;
  action: string;
  resource: string;
  payload_summary: Record<string, unknown>;
  payload_sha256: string;
  status: ApprovalStatus;
  rule_id: string | null;
  decision_note: string | null;
  tainted: boolean;
  expires_at: string;
  created_at: string;
  decided_at: string | null;
  consumed_at: string | null;
}

export interface AuditEntry {
  seq: number;
  id: string;
  ts: string;
  actor_type: string;
  actor_id: string | null;
  run_id: string | null;
  domain: string;
  action: string;
  resource: string;
  decision: string;
  approval_id: string | null;
  rule_id: string | null;
  tainted: boolean;
  redacted_summary: string;
  outcome: string;
  error_code: string | null;
  prev_hash: string;
  entry_hash: string;
}

export interface AuditVerification {
  valid: boolean;
  entries_checked: number;
  broken_at_seq: number | null;
  reason: string | null;
}

export interface NotificationItem {
  id: string;
  category: string;
  severity: "info" | "warning" | "error" | "action";
  title: string;
  body: string;
  route_link: string | null;
  entity_type: string | null;
  entity_id: string | null;
  read_at: string | null;
  dismissed_at: string | null;
  created_at: string;
}

export interface BackgroundJob {
  id: string;
  job_type: string;
  label: string;
  entity_type: string | null;
  entity_id: string | null;
  status: string;
  progress: number;
  schedule_cron: string | null;
  next_run_at: string | null;
  last_run_at: string | null;
  payload: Record<string, unknown>;
  error_message: string | null;
  created_at: string;
  updated_at: string;
}

export interface ProviderUsageRow {
  provider_id: string;
  model_id: string;
  event_count: number;
  input_tokens: number;
  output_tokens: number;
  confirmed_cost_usd: number;
  estimated_cost_usd: number;
  unknown_cost_events: number;
  avg_latency_ms: number | null;
}

export interface AnalyticsSummary {
  total_events: number;
  succeeded_events: number;
  failed_events: number;
  cancelled_events: number;
  input_tokens: number;
  output_tokens: number;
  cached_tokens: number;
  confirmed_cost_usd: number;
  estimated_cost_usd: number;
  unknown_cost_events: number;
  avg_latency_ms: number | null;
  by_provider_model: ProviderUsageRow[];
}

export interface SearchHit {
  entity_type: string;
  entity_id: string;
  title: string;
  snippet: string;
  route_link: string;
  rank: number;
}

export interface DirStat {
  name: string;
  path: string;
  size_bytes: number;
  file_count: number;
}

export interface StorageStats {
  app_data_root: string;
  total_bytes: number;
  db_bytes: number;
  directories: DirStat[];
}

export interface BackupInfo {
  filename: string;
  path: string;
  size_bytes: number;
  created_at: string;
}

export interface DomainEventEnvelope {
  type: string;
  payload?: Record<string, unknown>;
}

export interface LogStatus {
  active_level: string;
  env_override: boolean;
}

export type ExportKind = "settings" | "diagnostics";
