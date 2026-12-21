import { create } from "zustand";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  AppSettings,
  ApprovalDecision,
  ApprovalRequest,
  BackgroundJob,
  NotificationItem,
  PlatformCapabilities,
  ShellOverview,
  ThemeMode,
} from "@/types/ipc";
import type { NavId, SettingsSectionId } from "@/types/nav";

export const DEFAULT_SETTINGS: AppSettings = {
  general: {
    display_name: "You",
    launch_at_login: false,
    hide_to_tray_on_close: true,
  },
  appearance: {
    theme: "light",
    sidebar_collapsed: false,
    right_panel_open: false,
    compact_sidebar: false,
    reduced_motion: false,
  },
  notifications: {
    in_app_enabled: true,
    native_enabled: true,
    sound_enabled: false,
    quiet_hours_enabled: false,
    quiet_hours_start: "22:00",
    quiet_hours_end: "08:00",
  },
  privacy: {
    local_only_mode: true,
    redact_logs: true,
    include_diagnostics_in_export: true,
  },
  shortcuts: {
    bindings: {
      command_launcher: "Mod+K",
      global_search: "Mod+Shift+F",
      open_settings: "Mod+,",
      nav_home: "Mod+1",
      nav_chat: "Mod+2",
      nav_agents: "Mod+3",
      nav_swarms: "Mod+4",
      nav_chains: "Mod+5",
      nav_workflows: "Mod+6",
      nav_computer: "Mod+7",
      nav_browser: "Mod+8",
      nav_analytics: "Mod+9",
      toggle_sidebar: "Mod+B",
    },
  },
  advanced: {
    log_level: "info",
  },
};

export function applyThemeToDocument(theme: ThemeMode): void {
  if (typeof document === "undefined") return;
  const prefersDark =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches;
  const resolved = theme === "system" ? (prefersDark ? "dark" : "light") : theme;
  const root = document.documentElement;
  root.classList.remove("dark", "light");
  root.classList.add(resolved);
}

interface AppStoreState {
  activeNav: NavId;
  activeAgentId: string;
  activeSettingsSection: SettingsSectionId;
  commandLauncherOpen: boolean;
  globalSearchOpen: boolean;
  notificationsOpen: boolean;

  settings: AppSettings;
  overview: ShellOverview | null;
  platform: PlatformCapabilities | null;
  notifications: NotificationItem[];
  approvals: ApprovalRequest[];
  jobs: BackgroundJob[];

  bootState: "idle" | "loading" | "ready" | "error";
  backendError: AppError | null;
  savingSettings: boolean;
  toastError: string | null;

  setActiveNav: (nav: NavId) => void;
  setActiveAgentId: (agentId: string) => void;
  setActiveSettingsSection: (section: SettingsSectionId) => void;
  setCommandLauncherOpen: (open: boolean) => void;
  setGlobalSearchOpen: (open: boolean) => void;
  setNotificationsOpen: (open: boolean) => void;
  clearToastError: () => void;

  bootstrap: () => Promise<void>;
  refreshOperationalState: () => Promise<void>;
  updateSettings: (next: AppSettings) => Promise<boolean>;
  toggleSidebar: () => Promise<void>;
  toggleRightPanel: () => Promise<void>;
  markNotificationRead: (id: string) => Promise<void>;
  markAllNotificationsRead: () => Promise<void>;
  dismissNotification: (id: string) => Promise<void>;
  decideApproval: (id: string, decision: ApprovalDecision, note?: string) => Promise<void>;
  cancelJob: (id: string) => Promise<void>;
}

let settingsSaveSeq = 0;
let settingsSaveQueue: Promise<void> = Promise.resolve();
let lastCommittedSettings: AppSettings = DEFAULT_SETTINGS;
let operationalRefreshSeq = 0;

/** Resets internal sequencing/rollback caches (used by unit tests between cases). */
export function resetStoreInternals(settings: AppSettings = DEFAULT_SETTINGS): void {
  settingsSaveSeq = 0;
  settingsSaveQueue = Promise.resolve();
  lastCommittedSettings = settings;
  operationalRefreshSeq = 0;
}

export const useAppStore = create<AppStoreState>((set, get) => ({
  activeNav: "chat",
  activeAgentId: "juno",
  activeSettingsSection: "general",
  commandLauncherOpen: false,
  globalSearchOpen: false,
  notificationsOpen: false,

  settings: DEFAULT_SETTINGS,
  overview: null,
  platform: null,
  notifications: [],
  approvals: [],
  jobs: [],

  bootState: "idle",
  backendError: null,
  savingSettings: false,
  toastError: null,

  setActiveNav: (nav) => set({ activeNav: nav }),
  setActiveAgentId: (agentId) => set({ activeAgentId: agentId }),
  setActiveSettingsSection: (section) => set({ activeSettingsSection: section }),
  setCommandLauncherOpen: (open) =>
    set({
      commandLauncherOpen: open,
      globalSearchOpen: open ? false : get().globalSearchOpen,
    }),
  setGlobalSearchOpen: (open) =>
    set({
      globalSearchOpen: open,
      commandLauncherOpen: open ? false : get().commandLauncherOpen,
    }),
  setNotificationsOpen: (open) => set({ notificationsOpen: open }),
  clearToastError: () => set({ toastError: null }),

  bootstrap: async () => {
    set({ bootState: "loading", backendError: null });
    try {
      const [settings, overview, platform, notifications, approvals, jobs] = await Promise.all([
        ipc.getSettings(),
        ipc.getShellOverview(),
        ipc.getPlatformCapabilities(),
        ipc.listNotifications(),
        ipc.listApprovals("pending"),
        ipc.listJobs(50),
      ]);
      applyThemeToDocument(settings.appearance.theme);
      lastCommittedSettings = settings;
      set({
        settings,
        overview,
        platform,
        notifications,
        approvals,
        jobs,
        bootState: "ready",
        backendError: null,
      });
    } catch (err) {
      applyThemeToDocument(get().settings.appearance.theme);
      set({
        bootState: "error",
        backendError: toAppError(err),
      });
    }
  },

  refreshOperationalState: async () => {
    const seq = ++operationalRefreshSeq;
    try {
      const [overview, notifications, approvals, jobs] = await Promise.all([
        ipc.getShellOverview(),
        ipc.listNotifications(),
        ipc.listApprovals("pending"),
        ipc.listJobs(50),
      ]);
      if (seq !== operationalRefreshSeq) return;
      set({ overview, notifications, approvals, jobs, backendError: null });
    } catch (err) {
      if (seq !== operationalRefreshSeq) return;
      set({ backendError: toAppError(err) });
    }
  },

  updateSettings: async (next) => {
    const seq = ++settingsSaveSeq;
    // Apply theme immediately for responsive UX; revert to last committed settings on failure.
    applyThemeToDocument(next.appearance.theme);
    set({ settings: next, savingSettings: true, toastError: null });

    const runSave = async (): Promise<boolean> => {
      try {
        const saved = await ipc.saveSettings(next);
        lastCommittedSettings = saved;
        if (seq === settingsSaveSeq) {
          applyThemeToDocument(saved.appearance.theme);
          set({ settings: saved, savingSettings: false });
          const overviewSeq = operationalRefreshSeq;
          const overview = await ipc.getShellOverview().catch(() => null);
          if (overview && overviewSeq === operationalRefreshSeq) set({ overview });
        }
        return true;
      } catch (err) {
        const appErr = toAppError(err);
        if (seq !== settingsSaveSeq) {
          return false;
        }
        const rollback = lastCommittedSettings;
        // Outside desktop runtime, keep only local theme preview honest and revert all non-theme fields.
        if (appErr.code === "NotInDesktopRuntime") {
          set({
            settings: {
              ...rollback,
              appearance: { ...rollback.appearance, theme: next.appearance.theme },
            },
            savingSettings: false,
            toastError: appErr.message,
          });
          return false;
        }
        applyThemeToDocument(rollback.appearance.theme);
        set({ settings: rollback, savingSettings: false, toastError: appErr.message });
        return false;
      }
    };

    // Serialize SQLite writes so rapid toggles never let an older snapshot overwrite a newer one.
    const resultPromise = settingsSaveQueue.then(runSave, runSave);
    settingsSaveQueue = resultPromise.then(
      () => undefined,
      () => undefined,
    );
    return resultPromise;
  },

  toggleSidebar: async () => {
    const current = get().settings;
    const nextCollapsed = !current.appearance.sidebar_collapsed;
    const nextSettings: AppSettings = {
      ...current,
      appearance: {
        ...current.appearance,
        sidebar_collapsed: nextCollapsed,
      },
    };
    set({ settings: nextSettings });
    try {
      const saved = await ipc.saveSettings(nextSettings);
      lastCommittedSettings = saved;
      set({ settings: saved });
    } catch {
      // Keep local sidebar collapse working cleanly even in browser preview without Tauri.
      lastCommittedSettings = {
        ...lastCommittedSettings,
        appearance: {
          ...lastCommittedSettings.appearance,
          sidebar_collapsed: nextCollapsed,
        },
      };
    }
  },

  toggleRightPanel: async () => {
    const current = get().settings;
    await get().updateSettings({
      ...current,
      appearance: {
        ...current.appearance,
        right_panel_open: !current.appearance.right_panel_open,
      },
    });
  },

  markNotificationRead: async (id) => {
    try {
      await ipc.markNotificationRead(id);
      await get().refreshOperationalState();
    } catch (err) {
      set({ toastError: toAppError(err).message });
    }
  },

  markAllNotificationsRead: async () => {
    try {
      await ipc.markAllNotificationsRead();
      await get().refreshOperationalState();
    } catch (err) {
      set({ toastError: toAppError(err).message });
    }
  },

  dismissNotification: async (id) => {
    try {
      await ipc.dismissNotification(id);
      await get().refreshOperationalState();
    } catch (err) {
      set({ toastError: toAppError(err).message });
    }
  },

  decideApproval: async (id, decision, note) => {
    try {
      await ipc.decideApproval(id, decision, note);
      await get().refreshOperationalState();
    } catch (err) {
      set({ toastError: toAppError(err).message });
    }
  },

  cancelJob: async (id) => {
    try {
      await ipc.cancelJob(id);
      await get().refreshOperationalState();
    } catch (err) {
      set({ toastError: toAppError(err).message });
    }
  },
}));
