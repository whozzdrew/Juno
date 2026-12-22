import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AddManualModelInput,
  AnalyticsSummary,
  AppError,
  AppSettings,
  ApprovalDecision,
  ApprovalRequest,
  AttachmentRecord,
  AudioDeviceInfo,
  AuditEntry,
  AuditVerification,
  BackgroundJob,
  BackupInfo,
  ChatStreamChunk,
  ConversationFolder,
  ConversationRecord,
  CreateConversationInput,
  CreateMemoryInput,
  CreateProjectInput,
  CreateProviderInput,
  DomainEventEnvelope,
  DomainPolicySummary,
  ExportKind,
  LogStatus,
  MemoryRecord,
  MessageRecord,
  ModelRecord,
  NotificationItem,
  PermissionDomain,
  PermissionRule,
  PlatformCapabilities,
  ProjectRecord,
  ProviderRecord,
  ProviderTestResult,
  RecoveryReport,
  RouteDecision,
  RouteRequest,
  RouterConfig,
  RuleDecision,
  SavedResponseRecord,
  SearchHit,
  SendMessageInput,
  ShellOverview,
  SlashCommandMeta,
  StorageStats,
  UpdateConversationInput,
  UpdateMemoryInput,
  UpdateProjectInput,
  UpdateProviderInput,
  VoiceDescriptor,
  KokoroDownloadProgress,
  KokoroModelStatus,
  VoiceLevelFrame,
  VoiceTranscriptPayload,
  VoiceSessionRecord,
  VoiceSettings,
  AgentDefaultsSettings,
  AgentExportBundle,
  AgentRecord,
  AgentRunRecord,
  AgentVersionRecord,
  BuiltinToolMeta,
  CreateAgentInput,
  UpdateAgentInput,
  ChainGraph,
  ChainNodeTypeMeta,
  ChainRecord,
  ChainRunRecord,
  CreateSwarmInput,
  SaveChainInput,
  SwarmDetail,
  SwarmMessageRecord,
  SwarmRecord,
  AiCursorEvent,
  CaptureResult,
  ComputerActionInput,
  ComputerActionRecord,
  ComputerPermissionsStatus,
  ComputerSessionRecord,
  ComputerSettings,
  DisplayInfo,
  WindowInfo,
  BrowserBookmarkRecord,
  BrowserDownloadRecord,
  BrowserHistoryRecord,
  BrowserProfileRecord,
  BrowserTabRecord,
  CreateBrowserProfileInput,
  ExtractedPageData,
  ApiEndpointRecord,
  AuthorSkillInput,
  CreateIntegrationInput,
  CreateMcpServerInput,
  DevCommandResult,
  DevEnvCapabilities,
  DevTraceRecord,
  GitStatusReport,
  IntegrationRecord,
  McpCallResult,
  McpLogRecord,
  McpServerRecord,
  McpToolRecord,
  RestCallResult,
  SkillRecord,
  CalendarEventRecord,
  CommAccountRecord,
  CommMessageRecord,
  ContactRecord,
  CreativeArtifactRecord,
  DailyBriefing,
  NoteRecord,
  ResearchClaimRecord,
  ResearchSessionRecord,
  ResearchSourceRecord,
  SaveArtifactInput,
  TaskRecord,
  WorkflowRecord,
  WorkflowRunRecord,
} from "@/types/ipc";
import { isTauriRuntime } from "@/lib/utils";

export function isAppError(err: unknown): err is AppError {
  return (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    "message" in err &&
    "category" in err
  );
}

export function toAppError(err: unknown): AppError {
  if (isAppError(err)) return err;
  if (err instanceof Error) {
    return {
      code: "Internal",
      message: err.message,
      category: "internal",
      recoverable: false,
    };
  }
  return {
    code: "Internal",
    message: typeof err === "string" ? err : "Unexpected IPC error",
    category: "internal",
    recoverable: false,
  };
}

export function notInDesktopRuntimeError(): AppError {
  return {
    code: "NotInDesktopRuntime",
    message:
      "Juno's Rust desktop backend is not attached in a plain browser preview. Launch the Tauri desktop app to use local SQLite storage, permissions, and macOS integrations.",
    category: "platform",
    recoverable: false,
  };
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw notInDesktopRuntimeError();
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    throw toAppError(err);
  }
}

export const ipc = {
  getShellOverview: () => call<ShellOverview>("get_shell_overview"),
  getPlatformCapabilities: () => call<PlatformCapabilities>("get_platform_capabilities"),
  getRecoveryReport: () => call<RecoveryReport>("get_recovery_report"),
  searchGlobal: (query: string, limit = 20) =>
    call<SearchHit[]>("search_global", { query, limit }),
  getAnalyticsSummary: (sinceIso?: string) =>
    call<AnalyticsSummary>("get_analytics_summary", sinceIso ? { sinceIso } : {}),

  getSettings: () => call<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => call<AppSettings>("save_settings", { settings }),
  resetSettings: () => call<AppSettings>("reset_settings"),
  getLogStatus: () => call<LogStatus>("get_log_status"),
  exportSettingsJson: () => call<string>("export_settings_json"),
  exportAllUserData: () => call<string>("export_all_user_data"),
  wipeAllUserData: (confirmation: string) =>
    call<number>("wipe_all_user_data", { confirmation }),

  listPermissionDomains: () => call<DomainPolicySummary[]>("list_permission_domains"),
  listPermissionRules: (includeRevoked = false) =>
    call<PermissionRule[]>("list_permission_rules", { includeRevoked }),
  setDomainPolicy: (domain: PermissionDomain, decision: RuleDecision, note?: string) =>
    call<PermissionRule>("set_domain_policy", { domain, decision, note: note ?? null }),
  revokePermissionRule: (ruleId: string) =>
    call<void>("revoke_permission_rule", { ruleId }),

  listApprovals: (status?: string, limit = 50) =>
    call<ApprovalRequest[]>("list_approvals", { status: status ?? null, limit }),
  decideApproval: (approvalId: string, decision: ApprovalDecision, note?: string) =>
    call<ApprovalRequest>("decide_approval", { approvalId, decision, note: note ?? null }),

  listAuditLogs: (domain?: string, limit = 100) =>
    call<AuditEntry[]>("list_audit_logs", { domain: domain ?? null, limit }),
  verifyAuditChain: () => call<AuditVerification>("verify_audit_chain"),

  listNotifications: (category?: string, limit = 100) =>
    call<NotificationItem[]>("list_notifications", { category: category ?? null, limit }),
  markNotificationRead: (notificationId: string) =>
    call<void>("mark_notification_read", { notificationId }),
  markAllNotificationsRead: () => call<number>("mark_all_notifications_read"),
  dismissNotification: (notificationId: string) =>
    call<void>("dismiss_notification", { notificationId }),

  listJobs: (limit = 50) => call<BackgroundJob[]>("list_jobs", { limit }),
  cancelJob: (jobId: string) => call<void>("cancel_job", { jobId }),

  getStorageStats: () => call<StorageStats>("get_storage_stats"),
  createBackup: () => call<BackupInfo>("create_backup"),
  listBackups: () => call<BackupInfo[]>("list_backups"),
  vacuumDb: () => call<void>("vacuum_db"),
  exportDiagnosticsJson: () => call<string>("export_diagnostics_json"),
  saveExportFile: (kind: ExportKind) => call<string | null>("save_export_file", { kind }),

  // ── Phase 2: Providers & Router ───────────────────────────────────────────
  listProviders: () => call<ProviderRecord[]>("list_providers"),
  createProvider: (input: CreateProviderInput) => call<ProviderRecord>("create_provider", { input }),
  updateProvider: (input: UpdateProviderInput) => call<ProviderRecord>("update_provider", { input }),
  deleteProvider: (id: string) => call<void>("delete_provider", { id }),
  testProviderConnection: (providerId: string) =>
    call<ProviderTestResult>("test_provider_connection", { providerId }),
  listModels: (providerId?: string) =>
    call<ModelRecord[]>("list_models", { providerId: providerId ?? null }),
  addManualModel: (input: AddManualModelInput) => call<ModelRecord>("add_manual_model", { input }),
  setDefaultModel: (modelId: string) => call<void>("set_default_model", { modelId }),
  deleteModel: (modelId: string) => call<void>("delete_model", { modelId }),
  getRouterConfig: () => call<RouterConfig>("get_router_config"),
  saveRouterConfig: (
    defaultModelId: string | null,
    fallbackChain: string[],
    preferLocal: boolean,
    maxCostPerMtok: number | null,
  ) =>
    call<RouterConfig>("save_router_config", {
      defaultModelId,
      fallbackChain,
      preferLocal,
      maxCostPerMtok,
    }),
  previewRoute: (req: RouteRequest) => call<RouteDecision>("preview_route", { req }),

  // ── Phase 2: Projects ─────────────────────────────────────────────────────
  listProjects: (includeArchived = false) =>
    call<ProjectRecord[]>("list_projects", { includeArchived }),
  createProject: (input: CreateProjectInput) => call<ProjectRecord>("create_project", { input }),
  updateProject: (input: UpdateProjectInput) => call<ProjectRecord>("update_project", { input }),
  deleteProject: (id: string) => call<void>("delete_project", { id }),

  // ── Phase 2: Memory ───────────────────────────────────────────────────────
  listMemories: (scope?: string, projectId?: string, searchQuery?: string, limit = 100) =>
    call<MemoryRecord[]>("list_memories", {
      scope: scope ?? null,
      projectId: projectId ?? null,
      searchQuery: searchQuery ?? null,
      limit,
    }),
  createMemory: (input: CreateMemoryInput) => call<MemoryRecord>("create_memory", { input }),
  updateMemory: (input: UpdateMemoryInput) => call<MemoryRecord>("update_memory", { input }),
  deleteMemory: (id: string) => call<void>("delete_memory", { id }),
  exportMemoriesJson: () => call<string>("export_memories_json"),

  // ── Phase 2: Chat ─────────────────────────────────────────────────────────
  listSlashCommands: () => call<SlashCommandMeta[]>("list_slash_commands"),
  listChatFolders: () => call<ConversationFolder[]>("list_chat_folders"),
  createChatFolder: (name: string, projectId?: string | null) =>
    call<ConversationFolder>("create_chat_folder", { name, projectId: projectId ?? null }),
  deleteChatFolder: (id: string) => call<void>("delete_chat_folder", { id }),
  listConversations: (projectId?: string | null, includeArchived = false) =>
    call<ConversationRecord[]>("list_conversations", {
      projectId: projectId ?? null,
      includeArchived,
    }),
  createConversation: (input: CreateConversationInput) =>
    call<ConversationRecord>("create_conversation", { input }),
  updateConversation: (input: UpdateConversationInput) =>
    call<ConversationRecord>("update_conversation", { input }),
  deleteConversation: (id: string) => call<void>("delete_conversation", { id }),
  listMessages: (conversationId: string) =>
    call<MessageRecord[]>("list_messages", { conversationId }),
  editMessageContent: (messageId: string, content: string) =>
    call<MessageRecord>("edit_message_content", { messageId, content }),
  branchConversation: (
    sourceConversationId: string,
    upToMessageId: string,
    newTitle?: string,
  ) =>
    call<ConversationRecord>("branch_conversation", {
      sourceConversationId,
      upToMessageId,
      newTitle: newTitle ?? null,
    }),
  sendChatMessage: async (
    input: SendMessageInput,
    onChunk: (chunk: ChatStreamChunk) => void,
  ): Promise<MessageRecord> => {
    if (!isTauriRuntime()) {
      throw notInDesktopRuntimeError();
    }
    const channel = new Channel<ChatStreamChunk>();
    channel.onmessage = onChunk;
    try {
      return await invoke<MessageRecord>("send_chat_message", { input, onChunk: channel });
    } catch (err) {
      throw toAppError(err);
    }
  },
  compareChatModels: (conversationId: string, prompt: string, modelIds: string[]) =>
    call<MessageRecord[]>("compare_chat_models", { conversationId, prompt, modelIds }),
  regenerateChatReply: async (
    input: SendMessageInput,
    onChunk: (chunk: ChatStreamChunk) => void,
  ): Promise<MessageRecord> => {
    if (!isTauriRuntime()) {
      throw notInDesktopRuntimeError();
    }
    const channel = new Channel<ChatStreamChunk>();
    channel.onmessage = onChunk;
    try {
      return await invoke<MessageRecord>("regenerate_chat_reply", { input, onChunk: channel });
    } catch (err) {
      throw toAppError(err);
    }
  },
  stopChatStream: (messageId: string) => call<boolean>("stop_chat_stream", { messageId }),
  addChatAttachment: (
    conversationId: string,
    filename: string,
    mimeType: string,
    dataBase64: string,
  ) =>
    call<AttachmentRecord>("add_chat_attachment", {
      conversationId,
      filename,
      mimeType,
      dataBase64,
    }),
  listChatAttachments: (conversationId: string) =>
    call<AttachmentRecord[]>("list_chat_attachments", { conversationId }),
  listSavedResponses: () => call<SavedResponseRecord[]>("list_saved_responses"),
  saveChatResponse: (
    conversationId: string | null,
    messageId: string | null,
    title: string,
    content: string,
    tags: string[],
  ) =>
    call<SavedResponseRecord>("save_chat_response", {
      conversationId,
      messageId,
      title,
      content,
      tags,
    }),
  deleteSavedResponse: (id: string) => call<void>("delete_saved_response", { id }),
  exportConversationMarkdown: (conversationId: string) =>
    call<string>("export_conversation_markdown", { conversationId }),
  exportConversationJson: (conversationId: string) =>
    call<string>("export_conversation_json", { conversationId }),

  // ── Phase 3: Voice & WhisperFlow Pill ─────────────────────────────────────
  getVoiceSettings: () => call<VoiceSettings>("get_voice_settings"),
  saveVoiceSettings: (settings: VoiceSettings) =>
    call<VoiceSettings>("save_voice_settings", { settings }),
  listAudioDevices: () => call<AudioDeviceInfo[]>("list_audio_devices"),
  listTtsVoices: () => call<VoiceDescriptor[]>("list_tts_voices"),
  showVoicePill: () => call<void>("show_voice_pill"),
  hideVoicePill: () => call<void>("hide_voice_pill"),
  requestMacosVoicePermissions: () => call<boolean>("request_macos_voice_permissions"),
  listVoiceSessions: (limit = 50) => call<VoiceSessionRecord[]>("list_voice_sessions", { limit }),
  finishVoiceCapture: () => call<void>("finish_voice_capture"),
  cancelVoiceSession: () => call<void>("cancel_voice_session"),
  captureAndTranscribeVoice: (
    mode: "ptt_hold" | "ptt_toggle" | "continuous",
    conversationId?: string | null,
    maxSeconds?: number,
  ) =>
    call<VoiceSessionRecord>("capture_and_transcribe_voice", {
      mode,
      conversationId: conversationId ?? null,
      maxSeconds: maxSeconds ?? null,
    }),
  speakTtsText: (text: string, voiceIdOverride?: string | null) =>
    call<void>("speak_tts_text", { text, voiceIdOverride: voiceIdOverride ?? null }),
  previewTtsVoice: (voiceId?: string | null) =>
    call<void>("preview_tts_voice", { voiceId: voiceId ?? null }),
  getKokoroModelStatus: () => call<KokoroModelStatus>("get_kokoro_model_status"),
  downloadKokoroTtsModel: () => call<KokoroModelStatus>("download_kokoro_tts_model"),
  deleteKokoroTtsModel: () => call<KokoroModelStatus>("delete_kokoro_tts_model"),

  // ── Phase 4: Agents & Agent Studio ────────────────────────────────────────
  listBuiltinAgentTools: () => call<BuiltinToolMeta[]>("list_builtin_agent_tools"),
  getAgentDefaults: () => call<AgentDefaultsSettings>("get_agent_defaults"),
  saveAgentDefaults: (settings: AgentDefaultsSettings) =>
    call<AgentDefaultsSettings>("save_agent_defaults", { settings }),
  listAgents: (includeArchived = false) =>
    call<AgentRecord[]>("list_agents", { includeArchived }),
  createAgent: (input: CreateAgentInput) => call<AgentRecord>("create_agent", { input }),
  updateAgent: (id: string, input: UpdateAgentInput) =>
    call<AgentRecord>("update_agent", { id, input }),
  cloneAgent: (id: string, newName?: string | null) =>
    call<AgentRecord>("clone_agent", { id, newName: newName ?? null }),
  deleteAgent: (id: string) => call<void>("delete_agent", { id }),
  listAgentVersions: (agentId: string) =>
    call<AgentVersionRecord[]>("list_agent_versions", { agentId }),
  rollbackAgentVersion: (agentId: string, version: number) =>
    call<AgentRecord>("rollback_agent_version", { agentId, version }),
  exportAgentBundle: (agentId: string) =>
    call<AgentExportBundle>("export_agent_bundle", { agentId }),
  importAgentBundle: (bundle: AgentExportBundle) =>
    call<AgentRecord>("import_agent_bundle", { bundle }),
  runAgent: (
    agentId: string,
    prompt: string,
    projectId?: string | null,
    conversationId?: string | null,
  ) =>
    call<AgentRunRecord>("run_agent", {
      agentId,
      prompt,
      projectId: projectId ?? null,
      conversationId: conversationId ?? null,
    }),
  cancelAgentRun: (runId: string) => call<boolean>("cancel_agent_run", { runId }),
  listAgentRuns: (agentId?: string | null, limit = 30) =>
    call<AgentRunRecord[]>("list_agent_runs", { agentId: agentId ?? null, limit }),

  // ── Phase 5: Swarms & Visual Chains ───────────────────────────────────────
  createSwarm: (input: CreateSwarmInput) => call<SwarmDetail>("create_swarm", { input }),
  listSwarms: (limit = 30) => call<SwarmRecord[]>("list_swarms", { limit }),
  getSwarmDetail: (swarmId: string) => call<SwarmDetail>("get_swarm_detail", { swarmId }),
  runSwarm: (swarmId: string) => call<SwarmDetail>("run_swarm", { swarmId }),
  pauseSwarm: (swarmId: string) => call<boolean>("pause_swarm", { swarmId }),
  resumeSwarm: (swarmId: string) => call<boolean>("resume_swarm", { swarmId }),
  cancelSwarm: (swarmId: string) => call<boolean>("cancel_swarm", { swarmId }),
  postSwarmMessage: (swarmId: string, roomId: string | null, content: string) =>
    call<SwarmMessageRecord>("post_swarm_message", { swarmId, roomId, content }),
  listChainNodeCatalog: () => call<ChainNodeTypeMeta[]>("list_chain_node_catalog"),
  listChains: () => call<ChainRecord[]>("list_chains"),
  saveChain: (input: SaveChainInput) => call<ChainRecord>("save_chain", { input }),
  deleteChain: (id: string) => call<void>("delete_chain", { id }),
  generateChainFromNl: (description: string) =>
    call<ChainGraph>("generate_chain_from_nl", { description }),
  runChain: (chainId: string, input: Record<string, unknown>) =>
    call<ChainRunRecord>("run_chain", { chainId, input }),
  listChainRuns: (chainId: string, limit = 20) =>
    call<ChainRunRecord[]>("list_chain_runs", { chainId, limit }),

  // ── Phase 6: Computer Control & AI Cursor ─────────────────────────────────
  getComputerSettings: () => call<ComputerSettings>("get_computer_settings"),
  saveComputerSettings: (settings: ComputerSettings) =>
    call<ComputerSettings>("save_computer_settings", { settings }),
  getComputerPermissions: () => call<ComputerPermissionsStatus>("get_computer_permissions"),
  requestScreenRecordingPermission: () =>
    call<boolean>("request_screen_recording_permission"),
  requestAccessibilityPermission: () => call<boolean>("request_accessibility_permission"),
  listComputerDisplays: () => call<DisplayInfo[]>("list_computer_displays"),
  listComputerWindows: () => call<WindowInfo[]>("list_computer_windows"),
  captureComputerScreen: (displayId?: string | null) =>
    call<CaptureResult>("capture_computer_screen", { displayId: displayId ?? null }),
  startComputerSession: (
    objective: string,
    displayId?: string | null,
    projectId?: string | null,
    agentId?: string | null,
  ) =>
    call<ComputerSessionRecord>("start_computer_session", {
      objective,
      displayId: displayId ?? null,
      projectId: projectId ?? null,
      agentId: agentId ?? null,
    }),
  updateComputerSessionStatus: (sessionId: string, status: string) =>
    call<ComputerSessionRecord>("update_computer_session_status", { sessionId, status }),
  panicStopComputerControl: () => call<number>("panic_stop_computer_control"),
  listComputerSessions: (limit = 20) =>
    call<ComputerSessionRecord[]>("list_computer_sessions", { limit }),
  listComputerActions: (sessionId: string) =>
    call<ComputerActionRecord[]>("list_computer_actions", { sessionId }),
  executeComputerAction: (input: ComputerActionInput) =>
    call<ComputerActionRecord>("execute_computer_action", { input }),
  subscribeAiCursor: async (
    handler: (ev: AiCursorEvent) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) {
      return () => undefined;
    }
    return listen<AiCursorEvent>("juno://ai-cursor", (ev) => handler(ev.payload));
  },

  // ── Phase 7: Built-in Multi-Tab Browser ───────────────────────────────────
  listBrowserProfiles: () => call<BrowserProfileRecord[]>("list_browser_profiles"),
  createBrowserProfile: (input: CreateBrowserProfileInput) =>
    call<BrowserProfileRecord>("create_browser_profile", { input }),
  updateBrowserProfileDomains: (
    profileId: string,
    allowedDomains: string[],
    deniedDomains: string[],
    cdpEndpoint: string | null,
  ) =>
    call<BrowserProfileRecord>("update_browser_profile_domains", {
      profileId,
      allowedDomains,
      deniedDomains,
      cdpEndpoint,
    }),
  listBrowserTabs: (profileId: string) =>
    call<BrowserTabRecord[]>("list_browser_tabs", { profileId }),
  openBrowserTab: (profileId: string, url?: string | null) =>
    call<BrowserTabRecord>("open_browser_tab", { profileId, url: url ?? null }),
  navigateBrowserTab: (tabId: string, url: string) =>
    call<BrowserTabRecord>("navigate_browser_tab", { tabId, url }),
  closeBrowserTab: (tabId: string) => call<void>("close_browser_tab", { tabId }),
  openBrowserWebviewWindow: (profileId: string, url: string) =>
    call<void>("open_browser_webview_window", { profileId, url }),
  listBrowserBookmarks: (profileId: string) =>
    call<BrowserBookmarkRecord[]>("list_browser_bookmarks", { profileId }),
  addBrowserBookmark: (profileId: string, title: string, url: string, folder?: string | null) =>
    call<BrowserBookmarkRecord>("add_browser_bookmark", {
      profileId,
      title,
      url,
      folder: folder ?? null,
    }),
  deleteBrowserBookmark: (id: string) => call<void>("delete_browser_bookmark", { id }),
  listBrowserHistory: (profileId: string, limit = 50) =>
    call<BrowserHistoryRecord[]>("list_browser_history", { profileId, limit }),
  listBrowserDownloads: (profileId: string) =>
    call<BrowserDownloadRecord[]>("list_browser_downloads", { profileId }),
  extractBrowserPageDom: (profileId: string, url: string) =>
    call<ExtractedPageData>("extract_browser_page_dom", { profileId, url }),
  downloadBrowserUrl: (profileId: string, url: string) =>
    call<BrowserDownloadRecord>("download_browser_url", { profileId, url }),
  requestBrowserFormSubmitApproval: (profileId: string, url: string, fieldNames: string[]) =>
    call<string>("request_browser_form_submit_approval", { profileId, url, fieldNames }),

  // ── Phase 8: Ecosystem (MCP, Skills, APIs) & Dev Environment ──────────────
  listMcpServers: () => call<McpServerRecord[]>("list_mcp_servers"),
  createMcpServer: (input: CreateMcpServerInput) =>
    call<McpServerRecord>("create_mcp_server", { input }),
  deleteMcpServer: (id: string) => call<void>("delete_mcp_server", { id }),
  discoverMcpTools: (serverId: string) => call<McpToolRecord[]>("discover_mcp_tools", { serverId }),
  listMcpTools: (serverId: string) => call<McpToolRecord[]>("list_mcp_tools", { serverId }),
  listMcpLogs: (serverId: string, limit = 40) =>
    call<McpLogRecord[]>("list_mcp_logs", { serverId, limit }),
  callMcpTool: (serverId: string, toolName: string, args: Record<string, unknown>) =>
    call<McpCallResult>("call_mcp_tool", { serverId, toolName, arguments: args }),
  listSkills: () => call<SkillRecord[]>("list_skills"),
  importSkillFromLocal: (folderPath: string) =>
    call<SkillRecord>("import_skill_from_local", { folderPath }),
  importSkillFromGit: (repoUrl: string) => call<SkillRecord>("import_skill_from_git", { repoUrl }),
  authorSkill: (input: AuthorSkillInput) => call<SkillRecord>("author_skill", { input }),
  reviewSkill: (id: string, trustStatus: string, enable: boolean) =>
    call<SkillRecord>("review_skill", { id, trustStatus, enable }),
  deleteSkill: (id: string) => call<void>("delete_skill", { id }),
  listIntegrations: () => call<IntegrationRecord[]>("list_integrations"),
  createIntegration: (input: CreateIntegrationInput) =>
    call<IntegrationRecord>("create_integration", { input }),
  listApiEndpoints: (integrationId: string) =>
    call<ApiEndpointRecord[]>("list_api_endpoints", { integrationId }),
  callRestEndpoint: (
    integrationId: string,
    method: string,
    path: string,
    body?: Record<string, unknown> | null,
  ) =>
    call<RestCallResult>("call_rest_endpoint", {
      integrationId,
      method,
      path,
      body: body ?? null,
    }),
  getDevenvCapabilities: () => call<DevEnvCapabilities>("get_devenv_capabilities"),
  runDevCommand: (cwd: string, command: string, approved = false) =>
    call<DevCommandResult>("run_dev_command", { cwd, command, approved }),
  getGitStatus: (cwd: string) => call<GitStatusReport>("get_git_status", { cwd }),
  listDevTraces: (limit = 40) => call<DevTraceRecord[]>("list_dev_traces", { limit }),

  // ── Phase 9: Productivity Suite ───────────────────────────────────────────
  listTasks: () => call<TaskRecord[]>("list_tasks"),
  createTask: (
    title: string,
    description?: string,
    priority?: string,
    dueAt?: string | null,
    projectId?: string | null,
  ) =>
    call<TaskRecord>("create_task", {
      title,
      description: description ?? null,
      priority: priority ?? null,
      dueAt: dueAt ?? null,
      projectId: projectId ?? null,
    }),
  updateTaskStatus: (id: string, status: string) =>
    call<void>("update_task_status", { id, status }),
  listCalendarEvents: () => call<CalendarEventRecord[]>("list_calendar_events"),
  createCalendarEvent: (
    title: string,
    startsAt: string,
    endsAt: string,
    location?: string,
    description?: string,
  ) =>
    call<CalendarEventRecord>("create_calendar_event", {
      title,
      startsAt,
      endsAt,
      location: location ?? null,
      description: description ?? null,
    }),
  listNotes: () => call<NoteRecord[]>("list_notes"),
  createNote: (title: string, content: string, tags: string[] = []) =>
    call<NoteRecord>("create_note", { title, content, tags }),
  listContacts: () => call<ContactRecord[]>("list_contacts"),
  createContact: (name: string, email?: string, handle?: string, organization?: string) =>
    call<ContactRecord>("create_contact", {
      name,
      email: email ?? null,
      handle: handle ?? null,
      organization: organization ?? null,
    }),
  getDailyBriefing: () => call<DailyBriefing>("get_daily_briefing"),
  listCommAccounts: () => call<CommAccountRecord[]>("list_comm_accounts"),
  addCommAccount: (
    provider: string,
    displayName: string,
    address: string,
    oauthOrApiToken?: string | null,
  ) =>
    call<CommAccountRecord>("add_comm_account", {
      provider,
      displayName,
      address,
      oauthOrApiToken: oauthOrApiToken ?? null,
    }),
  queueOutboundMessage: (
    accountId: string,
    recipient: string,
    subject: string,
    body: string,
  ) => call<CommMessageRecord>("queue_outbound_message", { accountId, recipient, subject, body }),
  listCommMessages: () => call<CommMessageRecord[]>("list_comm_messages"),
  listResearchSessions: () => call<ResearchSessionRecord[]>("list_research_sessions"),
  createResearchSession: (topic: string) =>
    call<ResearchSessionRecord>("create_research_session", { topic }),
  ingestResearchUrl: (sessionId: string, url: string) =>
    call<ResearchSourceRecord>("ingest_research_url", { sessionId, url }),
  addResearchClaim: (
    sessionId: string,
    sourceId: string | null,
    claimKind: string,
    statement: string,
  ) => call<ResearchClaimRecord>("add_research_claim", { sessionId, sourceId, claimKind, statement }),
  listResearchSources: (sessionId: string) =>
    call<ResearchSourceRecord[]>("list_research_sources", { sessionId }),
  listResearchClaims: (sessionId: string) =>
    call<ResearchClaimRecord[]>("list_research_claims", { sessionId }),
  saveCreativeArtifact: (input: SaveArtifactInput) =>
    call<CreativeArtifactRecord>("save_creative_artifact", { input }),
  listCreativeArtifacts: () => call<CreativeArtifactRecord[]>("list_creative_artifacts"),
  listWorkflows: () => call<WorkflowRecord[]>("list_workflows"),
  saveWorkflow: (
    id: string | null,
    name: string,
    description: string,
    triggerKind: string,
    scheduleCron: string | null,
    steps: Record<string, unknown>[],
    enabled: boolean,
  ) =>
    call<WorkflowRecord>("save_workflow", {
      id,
      name,
      description,
      triggerKind,
      scheduleCron,
      steps,
      enabled,
    }),
  runWorkflow: (workflowId: string) => call<WorkflowRunRecord>("run_workflow", { workflowId }),
  listWorkflowRuns: (workflowId: string) =>
    call<WorkflowRunRecord[]>("list_workflow_runs", { workflowId }),
  subscribeVoiceLevels: async (
    handler: (frame: VoiceLevelFrame) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) {
      return () => undefined;
    }
    return listen<VoiceLevelFrame>("juno://voice-level", (ev) => handler(ev.payload));
  },
  subscribeVoiceTranscripts: async (
    handler: (payload: VoiceTranscriptPayload) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) {
      return () => undefined;
    }
    return listen<VoiceTranscriptPayload>("juno://voice-transcript", (ev) => handler(ev.payload));
  },
  subscribeKokoroProgress: async (
    handler: (progress: KokoroDownloadProgress) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) {
      return () => undefined;
    }
    return listen<KokoroDownloadProgress>("juno://kokoro-download-progress", (ev) =>
      handler(ev.payload),
    );
  },

  subscribeDomainEvents: async (
    handler: (event: DomainEventEnvelope) => void,
    onLagged?: (missed: number) => void,
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) {
      return () => undefined;
    }
    const unlistenEvent = await listen<DomainEventEnvelope>("juno://domain-event", (ev) => {
      handler(ev.payload);
    });
    if (!onLagged) {
      return unlistenEvent;
    }
    try {
      const unlistenLagged = await listen<{ missed: number }>("juno://events-lagged", (ev) => {
        onLagged(ev.payload.missed);
      });
      return () => {
        unlistenEvent();
        unlistenLagged();
      };
    } catch (err) {
      unlistenEvent();
      throw err;
    }
  },
};
