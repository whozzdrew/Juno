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

// ── Phase 2: Providers, Router, Projects, Memory & Chat ─────────────────────

export type ProviderKind =
  | "openai"
  | "anthropic"
  | "gemini"
  | "openrouter"
  | "nvidia_nim"
  | "ollama"
  | "custom_openai";

export type ProviderHealth = "unknown" | "healthy" | "degraded" | "offline" | "auth_error";
export type PricingSource = "provider" | "manual" | "catalog_est" | "unknown";

export interface ProviderRecord {
  id: string;
  kind: ProviderKind;
  display_name: string;
  base_url: string | null;
  secret_ref: string | null;
  secret_last4: string | null;
  has_secret: boolean;
  enabled: boolean;
  health_status: ProviderHealth;
  last_latency_ms: number | null;
  last_checked_at: string | null;
  last_error: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreateProviderInput {
  kind: ProviderKind;
  display_name: string;
  base_url?: string | null;
  api_key?: string | null;
  enabled?: boolean;
}

export interface UpdateProviderInput {
  id: string;
  display_name?: string;
  base_url?: string;
  api_key?: string;
  clear_api_key?: boolean;
  enabled?: boolean;
}

export interface ModelRecord {
  id: string;
  provider_id: string;
  model_key: string;
  display_name: string;
  context_window: number | null;
  supports_tools: boolean;
  supports_vision: boolean;
  supports_reasoning: boolean;
  supports_streaming: boolean;
  supports_structured_output: boolean;
  input_cost_per_mtok: number | null;
  output_cost_per_mtok: number | null;
  pricing_source: PricingSource;
  is_manual: boolean;
  is_default: boolean;
  enabled: boolean;
  discovered_at: string;
}

export interface AddManualModelInput {
  provider_id: string;
  model_key: string;
  display_name: string;
  context_window: number | null;
  supports_tools: boolean;
  supports_vision: boolean;
  supports_reasoning: boolean;
  supports_streaming: boolean;
  supports_structured_output: boolean;
  input_cost_per_mtok: number | null;
  output_cost_per_mtok: number | null;
}

export interface ProviderTestResult {
  provider_id: string;
  health_status: ProviderHealth;
  latency_ms: number | null;
  discovered_models: number;
  error: string | null;
}

export interface RouterConfig {
  default_model_id: string | null;
  fallback_chain: string[];
  prefer_local: boolean;
  max_cost_per_mtok: number | null;
  updated_at: string;
}

export interface RouteRequest {
  preferred_model_id?: string | null;
  required_context_tokens?: number | null;
  require_tools: boolean;
  require_vision: boolean;
  require_reasoning: boolean;
  exclude_model_ids: string[];
}

export interface RouteDecision {
  provider_id: string;
  model_id: string;
  model_key: string;
  display_name: string;
  is_fallback: boolean;
  reason: string;
}

export interface ProjectRecord {
  id: string;
  name: string;
  description: string;
  color: string | null;
  icon: string | null;
  workspace_path: string | null;
  custom_instructions: string | null;
  default_model_id: string | null;
  budget_limit_usd: number | null;
  archived_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreateProjectInput {
  name: string;
  description?: string;
  color?: string | null;
  icon?: string | null;
  workspace_path?: string | null;
  custom_instructions?: string | null;
  default_model_id?: string | null;
  budget_limit_usd?: number | null;
}

export interface UpdateProjectInput {
  id: string;
  name?: string;
  description?: string;
  color?: string;
  icon?: string;
  workspace_path?: string;
  custom_instructions?: string;
  default_model_id?: string;
  budget_limit_usd?: number;
  archived?: boolean;
}

export interface MemoryRecord {
  id: string;
  scope: "global" | "project" | "agent" | "conversation";
  project_id: string | null;
  agent_id: string | null;
  conversation_id: string | null;
  kind: string;
  title: string;
  content: string;
  is_encrypted: boolean;
  source_type: string | null;
  source_id: string | null;
  enabled: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateMemoryInput {
  scope: string;
  project_id?: string | null;
  agent_id?: string | null;
  conversation_id?: string | null;
  kind: string;
  title: string;
  content: string;
  source_type?: string | null;
  source_id?: string | null;
}

export interface UpdateMemoryInput {
  id: string;
  title?: string;
  content?: string;
  kind?: string;
  scope?: string;
  enabled?: boolean;
}

export interface SlashCommandMeta {
  command: string;
  description: string;
  phase: number;
  active_now: boolean;
  target_nav: string | null;
}

export interface ConversationFolder {
  id: string;
  name: string;
  project_id: string | null;
  sort_order: number;
  created_at: string;
  updated_at: string;
}

export interface ConversationRecord {
  id: string;
  title: string;
  folder_id: string | null;
  project_id: string | null;
  provider_id: string | null;
  model_id: string | null;
  routing_mode: "auto" | "manual";
  reasoning_mode: string | null;
  custom_instructions: string | null;
  execution_mode: string;
  archived_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreateConversationInput {
  title?: string | null;
  folder_id?: string | null;
  project_id?: string | null;
  provider_id?: string | null;
  model_id?: string | null;
  routing_mode?: "auto" | "manual";
  reasoning_mode?: string | null;
  custom_instructions?: string | null;
}

export interface UpdateConversationInput {
  id: string;
  title?: string;
  folder_id?: string;
  clear_folder?: boolean;
  project_id?: string;
  clear_project?: boolean;
  provider_id?: string;
  model_id?: string;
  routing_mode?: "auto" | "manual";
  reasoning_mode?: string;
  custom_instructions?: string;
  execution_mode?: string;
  archived?: boolean;
}

export interface MessageRecord {
  id: string;
  conversation_id: string;
  parent_message_id: string | null;
  compare_group_id: string | null;
  role: "system" | "user" | "assistant" | "tool";
  content: string;
  status: "streaming" | "completed" | "cancelled" | "error";
  error_message: string | null;
  execution_mode: string | null;
  provider_id: string | null;
  model_id: string | null;
  input_tokens: number;
  output_tokens: number;
  cached_tokens: number;
  latency_ms: number | null;
  cost_usd: number | null;
  cost_kind: "estimated" | "confirmed" | "unknown";
  used_memory_ids: string[];
  voice_session_id: string | null;
  agent_key?: string | null;
  created_at: string;
  updated_at: string;
}

export interface AttachmentRecord {
  id: string;
  conversation_id: string;
  message_id: string | null;
  filename: string;
  mime_type: string;
  kind: "image" | "pdf" | "document" | "code" | "other";
  size_bytes: number;
  sha256: string;
  storage_rel_path: string;
  extracted_text: string | null;
  created_at: string;
}

export interface SavedResponseRecord {
  id: string;
  conversation_id: string | null;
  message_id: string | null;
  title: string;
  content: string;
  tags: string[];
  created_at: string;
}

export interface ChatStreamChunk {
  message_id: string;
  conversation_id: string;
  delta: string;
  done: boolean;
  status: string;
  error: string | null;
  routing_reason: string | null;
  model_display_name: string | null;
}

export interface SendMessageInput {
  conversation_id: string;
  content: string;
  parent_message_id?: string | null;
  model_id?: string | null;
  attachment_ids: string[];
  execution_mode_override?: string | null;
  voice_session_id?: string | null;
  agent_key?: string | null;
}

// ── Phase 3: Voice & WhisperFlow Pill ───────────────────────────────────────

export type VoicePillState =
  | "idle"
  | "listening"
  | "speaking"
  | "processing"
  | "responding"
  | "completed"
  | "error";

export type PttMode = "hold" | "toggle";
export type SttEngineKind = "cloud_openai" | "local_whisper" | "apple_speech";
export type TtsEngineKind = "macos_system" | "local_kokoro" | "cloud_openai" | "custom_http";

export interface KokoroModelStatus {
  installed: boolean;
  runtime_ready: boolean;
  espeak_available: boolean;
  model_dir: string;
  repo_url: string;
  total_bytes: number;
  installed_voices: string[];
}

export interface KokoroDownloadProgress {
  stage: string;
  current_file: string;
  files_completed: number;
  files_total: number;
  bytes_downloaded: number;
  bytes_total: number | null;
  percent: number;
  message: string;
}

export interface VoiceTranscriptPayload {
  session_id: string;
  transcript: string;
}

export interface VoiceSettings {
  ptt_enabled: boolean;
  use_fn_key: boolean;
  fallback_shortcut: string;
  ptt_mode: PttMode;
  activation_sound: boolean;
  stt_engine: SttEngineKind;
  stt_language: string;
  stt_base_url: string | null;
  stt_model: string;
  tts_engine: TtsEngineKind;
  tts_voice_id: string | null;
  tts_base_url: string | null;
  tts_speed: number;
  tts_volume: number;
  auto_spoken_responses: boolean;
  continuous_mode_enabled: boolean;
  vad_threshold: number;
  input_device_id: string | null;
  output_device_id: string | null;
}

export interface VoiceLevelFrame {
  state: VoicePillState;
  source: "mic" | "tts" | "none";
  rms: number;
  peak: number;
  bands: number[];
  partial_transcript: string | null;
  error_message: string | null;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_input: boolean;
  is_default: boolean;
}

export interface VoiceDescriptor {
  voice_id: string;
  display_name: string;
  language: string;
  gender_hint: string;
  quality: string;
  engine: TtsEngineKind;
}

export interface VoiceSessionRecord {
  id: string;
  conversation_id: string | null;
  mode: string;
  started_at: string;
  ended_at: string | null;
  duration_ms: number | null;
  stt_provider: string | null;
  tts_provider: string | null;
  voice_id: string | null;
  transcript: string | null;
  status: string;
  error_message: string | null;
}

// ── Phase 4: Agents & Agent Studio ────────────────────────────────────────────

export type AgentPresenceState =
  | "idle"
  | "thinking"
  | "working"
  | "communicating"
  | "waiting"
  | "paused"
  | "completed"
  | "failed";

export type AvatarKind = "library" | "uploaded" | "ai_generated";

export interface AvatarRecord {
  id: string;
  kind: AvatarKind;
  library_key: string | null;
  primary_color: string;
  accent_color: string;
  storage_rel_path: string | null;
  mime_type: string | null;
  generation_prompt: string | null;
  data_url: string | null;
  created_at: string;
}

export interface AvatarInput {
  kind: AvatarKind;
  library_key: string | null;
  primary_color: string;
  accent_color: string;
  image_base64: string | null;
  mime_type: string | null;
  generation_prompt: string | null;
}

export interface AgentToolGrant {
  tool_key: string;
  enabled: boolean;
  config_json: Record<string, unknown>;
}

export interface BuiltinToolMeta {
  key: string;
  label: string;
  description: string;
}

export interface AgentRecord {
  id: string;
  slug: string;
  name: string;
  avatar_id: string | null;
  avatar: AvatarRecord | null;
  description: string;
  personality: string;
  role: string;
  specialization: string;
  system_prompt: string;
  provider_id: string | null;
  model_id: string | null;
  memory_enabled: boolean;
  memory_scopes: string[];
  max_steps: number;
  max_tokens_per_run: number;
  budget_limit_usd: number | null;
  current_version: number;
  presence_state: AgentPresenceState;
  is_template_origin: boolean;
  tool_grants: AgentToolGrant[];
  archived_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreateAgentInput {
  slug: string | null;
  name: string;
  description: string;
  personality: string;
  role: string;
  specialization: string;
  system_prompt: string;
  provider_id: string | null;
  model_id: string | null;
  memory_enabled: boolean;
  memory_scopes: string[];
  max_steps: number;
  max_tokens_per_run: number;
  budget_limit_usd: number | null;
  avatar: AvatarInput | null;
  tool_grants: AgentToolGrant[];
}

export interface UpdateAgentInput {
  name: string;
  description: string;
  personality: string;
  role: string;
  specialization: string;
  system_prompt: string;
  provider_id: string | null;
  model_id: string | null;
  memory_enabled: boolean;
  memory_scopes: string[];
  max_steps: number;
  max_tokens_per_run: number;
  budget_limit_usd: number | null;
  avatar: AvatarInput | null;
  tool_grants: AgentToolGrant[];
  change_note: string | null;
}

export interface AgentVersionRecord {
  id: string;
  agent_id: string;
  version: number;
  snapshot_json: Record<string, unknown>;
  change_note: string;
  created_at: string;
}

export interface AgentRunStep {
  step: number;
  kind: string;
  label: string;
  detail: string;
  ts: string;
}

export interface AgentRunRecord {
  id: string;
  agent_id: string;
  agent_version: number;
  project_id: string | null;
  conversation_id: string | null;
  parent_run_id: string | null;
  status: string;
  input_prompt: string;
  final_output: string | null;
  steps_used: number;
  tokens_used: number;
  cost_usd: number;
  trace: AgentRunStep[];
  error_message: string | null;
  started_at: string;
  ended_at: string | null;
}

export interface AgentExportBundle {
  format_version: number;
  slug: string;
  name: string;
  description: string;
  personality: string;
  role: string;
  specialization: string;
  system_prompt: string;
  memory_enabled: boolean;
  memory_scopes: string[];
  max_steps: number;
  max_tokens_per_run: number;
  budget_limit_usd: number | null;
  avatar_library_key: string | null;
  avatar_primary_color: string;
  avatar_accent_color: string;
  tool_grants: AgentToolGrant[];
}

export interface AgentDefaultsSettings {
  default_max_steps: number;
  default_max_tokens_per_run: number;
  default_budget_limit_usd: number | null;
  require_approval_for_mutating_tools: boolean;
}

// ── Phase 5: Swarms & Visual Chains ───────────────────────────────────────────

export interface AgentRoomRecord {
  id: string;
  project_id: string | null;
  swarm_id: string | null;
  title: string;
  status: string;
  created_at: string;
  updated_at: string;
}

export interface SwarmTaskSpec {
  key: string;
  title: string;
  instructions: string;
  agent_id: string | null;
  depends_on_keys: string[];
  max_retries: number | null;
  requires_approval: boolean | null;
}

export interface CreateSwarmInput {
  project_id: string | null;
  conversation_id: string | null;
  goal: string;
  selection_mode: "auto" | "manual";
  max_concurrency: number | null;
  budget_limit_usd: number | null;
  tasks: SwarmTaskSpec[];
}

export interface SwarmRecord {
  id: string;
  project_id: string | null;
  conversation_id: string | null;
  room_id: string | null;
  goal: string;
  selection_mode: string;
  status: string;
  max_concurrency: number;
  budget_limit_usd: number | null;
  tokens_used: number;
  cost_usd: number;
  final_output: string | null;
  verification_summary: string | null;
  error_message: string | null;
  created_at: string;
  started_at: string | null;
  ended_at: string | null;
}

export interface SwarmTaskRecord {
  id: string;
  swarm_id: string;
  agent_id: string | null;
  title: string;
  instructions: string;
  status: string;
  attempt_count: number;
  max_retries: number;
  requires_approval: boolean;
  approval_id: string | null;
  depends_on: string[];
  output_text: string | null;
  error_message: string | null;
  tokens_used: number;
  cost_usd: number;
  started_at: string | null;
  ended_at: string | null;
}

export interface SwarmMessageRecord {
  id: string;
  swarm_id: string;
  room_id: string | null;
  from_agent_id: string | null;
  to_agent_id: string | null;
  task_id: string | null;
  msg_type: string;
  content: string;
  created_at: string;
}

export interface SwarmDetail {
  swarm: SwarmRecord;
  room: AgentRoomRecord | null;
  tasks: SwarmTaskRecord[];
  messages: SwarmMessageRecord[];
}

export interface ChainNodeTypeMeta {
  node_type: string;
  label: string;
  category: string;
  phase: number;
  executable_now: boolean;
  description: string;
}

export interface ChainNode {
  id: string;
  node_type: string;
  label: string;
  x: number;
  y: number;
  config: Record<string, unknown>;
}

export interface ChainEdge {
  id: string;
  source: string;
  target: string;
  condition: string | null;
}

export interface ChainGraph {
  nodes: ChainNode[];
  edges: ChainEdge[];
}

export interface ChainRecord {
  id: string;
  project_id: string | null;
  name: string;
  description: string;
  graph: ChainGraph;
  version: number;
  is_template: boolean;
  created_at: string;
  updated_at: string;
}

export interface SaveChainInput {
  id: string | null;
  project_id: string | null;
  name: string;
  description: string;
  graph: ChainGraph;
}

export interface ChainNodeRunRecord {
  id: string;
  chain_run_id: string;
  node_id: string;
  node_type: string;
  attempt: number;
  status: string;
  input_json: Record<string, unknown>;
  output_json: Record<string, unknown> | null;
  error_message: string | null;
  duration_ms: number | null;
  started_at: string;
  ended_at: string | null;
}

export interface ChainRunRecord {
  id: string;
  chain_id: string;
  chain_version: number;
  status: string;
  input_json: Record<string, unknown>;
  output_json: Record<string, unknown> | null;
  current_node_id: string | null;
  error_message: string | null;
  started_at: string;
  ended_at: string | null;
  node_runs: ChainNodeRunRecord[];
}

// ── Phase 6: Computer Control & AI Cursor ─────────────────────────────────────

export interface ComputerSettings {
  ai_cursor_enabled: boolean;
  show_action_labels: boolean;
  capture_retention_hours: number;
  verify_actions_with_screenshot: boolean;
  max_action_retries: number;
  panic_hotkey: string;
  require_approval_for_input: boolean;
}

export interface DisplayInfo {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  is_main: boolean;
}

export interface WindowInfo {
  app_name: string;
  window_title: string;
  is_frontmost: boolean;
}

export interface ComputerPermissionsStatus {
  screen_recording_granted: boolean;
  accessibility_granted: boolean;
  platform_supported: boolean;
  detail: string;
}

export interface CaptureResult {
  display_id: string;
  rel_path: string;
  width: number;
  height: number;
  data_url: string;
  captured_at: string;
}

export interface ComputerSessionRecord {
  id: string;
  project_id: string | null;
  agent_id: string | null;
  status: string;
  active_display_id: string | null;
  active_app: string | null;
  objective: string;
  started_at: string;
  ended_at: string | null;
  error_message: string | null;
}

export interface ComputerActionInput {
  session_id: string;
  action_type: string;
  target_app: string | null;
  target_label: string | null;
  x: number | null;
  y: number | null;
  x2: number | null;
  y2: number | null;
  text: string | null;
  hotkey: string | null;
  sensitive: boolean | null;
}

export interface ComputerActionRecord {
  id: string;
  session_id: string;
  seq: number;
  action_type: string;
  target_app: string | null;
  target_label: string | null;
  x: number | null;
  y: number | null;
  x2: number | null;
  y2: number | null;
  payload_redacted_json: Record<string, unknown>;
  screenshot_rel_path: string | null;
  verification_status: string;
  approval_id: string | null;
  status: string;
  error_message: string | null;
  duration_ms: number | null;
  created_at: string;
}

export interface AiCursorEvent {
  visible: boolean;
  x: number;
  y: number;
  action: string;
  label: string;
  clicking: boolean;
}

// ── Phase 7: Built-in Multi-Tab Browser ───────────────────────────────────────

export interface BrowserProfileRecord {
  id: string;
  name: string;
  storage_rel_path: string;
  is_external_cdp: boolean;
  cdp_endpoint: string | null;
  allowed_domains: string[];
  denied_domains: string[];
  created_at: string;
  updated_at: string;
}

export interface CreateBrowserProfileInput {
  name: string;
  is_external_cdp: boolean;
  cdp_endpoint: string | null;
  allowed_domains: string[];
  denied_domains: string[];
}

export interface BrowserTabRecord {
  id: string;
  profile_id: string;
  title: string;
  url: string;
  is_active: boolean;
  sort_order: number;
  last_screenshot_path: string | null;
  updated_at: string;
}

export interface BrowserBookmarkRecord {
  id: string;
  profile_id: string;
  folder: string;
  title: string;
  url: string;
  favicon_url: string | null;
  created_at: string;
}

export interface BrowserHistoryRecord {
  id: string;
  profile_id: string;
  url: string;
  title: string;
  visited_at: string;
}

export interface BrowserDownloadRecord {
  id: string;
  profile_id: string;
  url: string;
  storage_rel_path: string | null;
  filename: string;
  mime_type: string | null;
  size_bytes: number;
  status: string;
  error_message: string | null;
  started_at: string;
  ended_at: string | null;
}

export interface ExtractedLink {
  text: string;
  href: string;
}

export interface ExtractedFormField {
  name: string;
  input_type: string;
  placeholder: string | null;
}

export interface ExtractedPageData {
  url: string;
  status_code: number;
  title: string;
  text_excerpt: string;
  framed_text: string;
  links: ExtractedLink[];
  form_fields: ExtractedFormField[];
  fetched_at: string;
}

// ── Phase 8: Ecosystem (MCP, Skills, APIs) & Dev Environment ──────────────────

export interface McpServerRecord {
  id: string;
  name: string;
  transport: "stdio" | "streamable_http" | "sse" | string;
  command: string | null;
  args: string[];
  url: string | null;
  has_auth_secret: boolean;
  enabled: boolean;
  health_status: string;
  last_error: string | null;
  last_connected_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreateMcpServerInput {
  name: string;
  transport: "stdio" | "streamable_http" | "sse";
  command: string | null;
  args: string[];
  url: string | null;
  auth_token: string | null;
}

export interface McpToolRecord {
  server_id: string;
  tool_name: string;
  description: string;
  input_schema: Record<string, unknown>;
  requires_approval: boolean;
  discovered_at: string;
}

export interface McpLogRecord {
  id: string;
  server_id: string;
  direction: string;
  level: string;
  redacted_payload: string;
  latency_ms: number | null;
  status: string;
  created_at: string;
}

export interface McpCallResult {
  server_id: string;
  tool_name: string;
  latency_ms: number;
  raw_result: Record<string, unknown>;
  framed_output: string;
}

export interface SkillRecord {
  id: string;
  slug: string;
  name: string;
  description: string;
  version: string;
  author: string;
  source_type: string;
  source_uri: string;
  install_rel_path: string;
  declared_permissions: string[];
  trust_status: "unreviewed" | "reviewed" | "blocked" | string;
  enabled: boolean;
  content_preview: string;
  updated_at: string;
  installed_at: string;
}

export interface AuthorSkillInput {
  slug: string;
  name: string;
  description: string;
  author: string;
  body_markdown: string;
  declared_permissions: string[];
}

export interface IntegrationRecord {
  id: string;
  kind: string;
  name: string;
  base_url: string;
  auth_type: string;
  has_secret: boolean;
  enabled: boolean;
  health_status: string;
  created_at: string;
  updated_at: string;
}

export interface CreateIntegrationInput {
  kind: "rest_api" | "openapi" | "webhook" | "external_app";
  name: string;
  base_url: string;
  auth_type: string;
  api_secret: string | null;
  openapi_spec_json: string | null;
}

export interface ApiEndpointRecord {
  id: string;
  integration_id: string;
  name: string;
  method: string;
  path: string;
  mutating: boolean;
  requires_approval: boolean;
}

export interface RestCallResult {
  status_code: number;
  latency_ms: number;
  framed_body: string;
  approval_id: string | null;
}

export interface DevEnvCapabilities {
  docker_available: boolean;
  git_available: boolean;
  python_available: boolean;
  node_available: boolean;
}

export interface DevCommandResult {
  exit_code: number;
  stdout: string;
  stderr: string;
  duration_ms: number;
  sandbox_mode: string;
  approval_id: string | null;
}

export interface GitStatusReport {
  branch: string;
  is_clean: boolean;
  changed_files: string[];
  recent_commits: string[];
}

export interface DevTraceRecord {
  id: string;
  run_id: string | null;
  trace_type: string;
  span_id: string;
  label: string;
  redacted_input_json: Record<string, unknown>;
  redacted_output_json: Record<string, unknown>;
  input_tokens: number;
  output_tokens: number;
  duration_ms: number;
  status: string;
  created_at: string;
}

// ── Phase 9: Productivity Suite ───────────────────────────────────────────────

export interface TaskRecord {
  id: string;
  project_id: string | null;
  title: string;
  description: string;
  status: string;
  priority: string;
  due_at: string | null;
  completed_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface CalendarEventRecord {
  id: string;
  project_id: string | null;
  title: string;
  description: string;
  location: string;
  starts_at: string;
  ends_at: string;
  all_day: boolean;
  created_at: string;
}

export interface NoteRecord {
  id: string;
  project_id: string | null;
  title: string;
  content: string;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface ContactRecord {
  id: string;
  name: string;
  email: string;
  handle: string;
  organization: string;
  notes: string;
  created_at: string;
}

export interface DailyBriefing {
  generated_at: string;
  open_tasks: TaskRecord[];
  upcoming_events: CalendarEventRecord[];
  pending_approvals: number;
  summary_line: string;
}

export interface CommAccountRecord {
  id: string;
  provider: string;
  display_name: string;
  address: string;
  has_secret: boolean;
  enabled: boolean;
  created_at: string;
}

export interface CommMessageRecord {
  id: string;
  account_id: string;
  direction: string;
  recipient: string;
  subject: string;
  body: string;
  approval_id: string | null;
  status: string;
  created_at: string;
}

export interface ResearchSessionRecord {
  id: string;
  project_id: string | null;
  topic: string;
  summary: string;
  status: string;
  created_at: string;
  updated_at: string;
}

export interface ResearchSourceRecord {
  id: string;
  session_id: string;
  url: string;
  title: string;
  excerpt: string;
  content_hash: string;
  fetched_at: string;
}

export interface ResearchClaimRecord {
  id: string;
  session_id: string;
  source_id: string | null;
  claim_kind: "sourced_fact" | "hypothesis" | "synthesis" | string;
  statement: string;
  created_at: string;
}

export interface CreativeArtifactRecord {
  id: string;
  project_id: string | null;
  kind: string;
  title: string;
  filename: string;
  storage_rel_path: string;
  mime_type: string;
  size_bytes: number;
  sha256: string;
  created_at: string;
}

export interface SaveArtifactInput {
  project_id: string | null;
  kind: "markdown" | "html" | "csv" | "svg" | "xlsx" | "pdf" | "docx" | "pptx";
  title: string;
  filename: string;
  mime_type: string;
  content_base64: string;
}

export interface WorkflowRecord {
  id: string;
  project_id: string | null;
  name: string;
  description: string;
  trigger_kind: "manual" | "cron" | "event" | string;
  schedule_cron: string | null;
  steps: Record<string, unknown>[];
  current_version: number;
  enabled: boolean;
  created_at: string;
  updated_at: string;
}

export interface WorkflowRunRecord {
  id: string;
  workflow_id: string;
  version: number;
  trigger_kind: string;
  status: string;
  output_summary: string;
  error_message: string | null;
  started_at: string;
  ended_at: string | null;
}
