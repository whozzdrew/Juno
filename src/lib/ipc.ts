import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AnalyticsSummary,
  AppError,
  AppSettings,
  ApprovalDecision,
  ApprovalRequest,
  AuditEntry,
  AuditVerification,
  BackgroundJob,
  BackupInfo,
  DomainEventEnvelope,
  DomainPolicySummary,
  ExportKind,
  LogStatus,
  NotificationItem,
  PermissionDomain,
  PermissionRule,
  PlatformCapabilities,
  RecoveryReport,
  RuleDecision,
  SearchHit,
  ShellOverview,
  StorageStats,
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
