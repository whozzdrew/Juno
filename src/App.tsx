import { Suspense, lazy, useEffect } from "react";
import { MotionConfig, motion } from "framer-motion";
import { X } from "lucide-react";
import { CommandLauncher } from "@/components/shell/CommandLauncher";
import { GlobalSearchModal } from "@/components/shell/GlobalSearchModal";
import { NotificationDrawer } from "@/components/shell/NotificationDrawer";
import { PermissionsOnboardingModal } from "@/components/shell/PermissionsOnboardingModal";
import { RightPanel } from "@/components/shell/RightPanel";
import { Sidebar } from "@/components/shell/Sidebar";
import { StatusBar } from "@/components/shell/StatusBar";
import { TopBar } from "@/components/shell/TopBar";
import { ComingInPhase } from "@/components/ui/ComingInPhase";
import { ErrorBoundary } from "@/components/ui/ErrorBoundary";
import { AgentsView } from "@/features/agents/AgentsView";
import { AnalyticsView } from "@/features/analytics/AnalyticsView";
import { BrowserView } from "@/features/browser/BrowserView";
import { CommunicationsView } from "@/features/communications/CommunicationsView";
import { ComputerView } from "@/features/computer/ComputerView";
import { HomeView } from "@/features/home/HomeView";
import { MemoryView } from "@/features/memory/MemoryView";
import { ProjectsView } from "@/features/projects/ProjectsView";
import { ResearchView } from "@/features/research/ResearchView";
import { SettingsView } from "@/features/settings/SettingsView";
import { SwarmsView } from "@/features/swarms/SwarmsView";
import { WorkflowsView } from "@/features/workflows/WorkflowsView";
import { ipc } from "@/lib/ipc";
import { isEditableTarget, matchesShortcut, SHORTCUT_ACTIONS } from "@/lib/shortcuts";
import { applyThemeToDocument, useAppStore } from "@/stores/appStore";
import { NAV_ITEMS } from "@/types/nav";

const ChatView = lazy(() =>
  import("@/features/chat/ChatView").then((m) => ({ default: m.ChatView })),
);
const ChainsView = lazy(() =>
  import("@/features/chains/ChainsView").then((m) => ({ default: m.ChainsView })),
);
const CreativeView = lazy(() =>
  import("@/features/creative/CreativeView").then((m) => ({ default: m.CreativeView })),
);
const EcosystemView = lazy(() =>
  import("@/features/ecosystem/EcosystemView").then((m) => ({ default: m.EcosystemView })),
);

export function App() {
  const activeNav = useAppStore((s) => s.activeNav);
  const rightPanelOpen = useAppStore((s) => s.settings.appearance.right_panel_open);
  const theme = useAppStore((s) => s.settings.appearance.theme);
  const reducedMotion = useAppStore((s) => s.settings.appearance.reduced_motion);
  const toastError = useAppStore((s) => s.toastError);
  const clearToastError = useAppStore((s) => s.clearToastError);
  const bootstrap = useAppStore((s) => s.bootstrap);
  const refreshOperationalState = useAppStore((s) => s.refreshOperationalState);

  useEffect(() => {
    void bootstrap();
  }, [bootstrap]);

  // Listen to live backend domain events and lag resync signals over Tauri IPC.
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void ipc
      .subscribeDomainEvents(
        () => {
          if (!disposed) void refreshOperationalState();
        },
        () => {
          if (!disposed) void refreshOperationalState();
        },
      )
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [refreshOperationalState]);

  // Follow OS appearance changes live when ThemeMode === 'system'.
  useEffect(() => {
    applyThemeToDocument(theme);
    if (theme !== "system" || typeof window.matchMedia !== "function") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = () => applyThemeToDocument("system");
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, [theme]);

  // Global in-app keyboard navigation driven live from settings.shortcuts.bindings.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const store = useAppStore.getState();

      if (e.key === "Escape") {
        if (store.commandLauncherOpen) store.setCommandLauncherOpen(false);
        else if (store.globalSearchOpen) store.setGlobalSearchOpen(false);
        else if (store.notificationsOpen) store.setNotificationsOpen(false);
        return;
      }

      if (
        e.target instanceof HTMLElement &&
        e.target.dataset["shortcutEditor"] === "true"
      ) {
        return;
      }

      const editable = isEditableTarget(e.target);
      const hasModifier = e.metaKey || e.ctrlKey || e.altKey;
      if (editable && !hasModifier) {
        return;
      }

      const bindings = store.settings.shortcuts.bindings;
      for (const action of SHORTCUT_ACTIONS) {
        if (editable && action.skipInEditable) continue;
        const chord = bindings[action.id];
        if (!chord || !matchesShortcut(e, chord)) continue;

        e.preventDefault();
        if (action.id === "command_launcher") {
          store.setCommandLauncherOpen(!store.commandLauncherOpen);
        } else if (action.id === "global_search") {
          store.setGlobalSearchOpen(!store.globalSearchOpen);
        } else if (action.id === "toggle_sidebar") {
          void store.toggleSidebar();
        } else if (action.nav) {
          store.setActiveNav(action.nav);
        }
        return;
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const currentMeta = NAV_ITEMS.find((n) => n.id === activeNav) ?? NAV_ITEMS[0];

  const renderMainView = () => {
    if (activeNav === "home") return <HomeView />;
    if (activeNav === "chat") return <ChatView />;
    if (activeNav === "projects") return <ProjectsView />;
    if (activeNav === "agents") return <AgentsView />;
    if (activeNav === "swarms") return <SwarmsView />;
    if (activeNav === "chains") return <ChainsView />;
    if (activeNav === "workflows") return <WorkflowsView />;
    if (activeNav === "computer") return <ComputerView />;
    if (activeNav === "browser") return <BrowserView />;
    if (activeNav === "communications") return <CommunicationsView />;
    if (activeNav === "research") return <ResearchView />;
    if (activeNav === "creative") return <CreativeView />;
    if (activeNav === "skills_mcp") return <EcosystemView />;
    if (activeNav === "memory") return <MemoryView />;
    if (activeNav === "analytics") return <AnalyticsView />;
    if (activeNav === "settings") return <SettingsView />;
    return (
      <ComingInPhase
        phase={currentMeta?.phase ?? 2}
        title={currentMeta?.label ?? activeNav}
        summary={currentMeta?.summary ?? "Scheduled for a later phase."}
        plannedCapabilities={currentMeta?.plannedCapabilities ?? []}
      />
    );
  };

  return (
    <MotionConfig reducedMotion={reducedMotion ? "always" : "user"}>
      <div className="flex h-full w-full overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]">
        <Sidebar />

        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar />

          {toastError && (
            <div
              role="alert"
              className="flex items-center justify-between gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-5 py-2 text-xs text-[var(--text-secondary)]"
            >
              <span className="truncate">{toastError}</span>
              <button
                type="button"
                onClick={clearToastError}
                aria-label="Dismiss notice"
                className="rounded p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          <main className="surface-scroll relative min-h-0 flex-1">
            <ErrorBoundary resetKey={activeNav}>
              <motion.div
                key={activeNav}
                initial={{ opacity: 0, y: 6, scale: 0.995 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                transition={{ type: "spring", stiffness: 400, damping: 34, mass: 0.75 }}
                className="h-full"
              >
                <Suspense
                  fallback={
                    <div className="flex h-full items-center justify-center text-xs text-[var(--text-muted)]">
                      Loading workspace…
                    </div>
                  }
                >
                  {renderMainView()}
                </Suspense>
              </motion.div>
            </ErrorBoundary>
          </main>

          <StatusBar />
        </div>

        {rightPanelOpen && <RightPanel />}

        <CommandLauncher />
        <GlobalSearchModal />
        <NotificationDrawer />
        <PermissionsOnboardingModal />
      </div>
    </MotionConfig>
  );
}

export default App;
