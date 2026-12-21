import { useEffect, useRef, useState } from "react";
import { Bell, ChevronDown, Command, PanelRight, Search, Settings } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { formatShortcutDisplay } from "@/lib/shortcuts";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import type { AgentRecord } from "@/types/ipc";

function presenceLabel(state: string): { text: string; working: boolean; waiting: boolean } {
  const s = state.toLowerCase();
  if (s.includes("wait") || s.includes("approval")) {
    return { text: "Waiting approval", working: false, waiting: true };
  }
  if (s !== "idle" && s !== "done" && s !== "paused" && s !== "offline") {
    return { text: "Working", working: true, waiting: false };
  }
  return { text: "Idle", working: false, waiting: false };
}

export function TopBar() {
  const overview = useAppStore((s) => s.overview);
  const rightPanelOpen = useAppStore((s) => s.settings.appearance.right_panel_open);
  const searchBinding = useAppStore((s) => s.settings.shortcuts.bindings["global_search"] ?? "");
  const launcherBinding = useAppStore(
    (s) => s.settings.shortcuts.bindings["command_launcher"] ?? "",
  );
  const toggleRightPanel = useAppStore((s) => s.toggleRightPanel);
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const setCommandLauncherOpen = useAppStore((s) => s.setCommandLauncherOpen);
  const setGlobalSearchOpen = useAppStore((s) => s.setGlobalSearchOpen);
  const notificationsOpen = useAppStore((s) => s.notificationsOpen);
  const setNotificationsOpen = useAppStore((s) => s.setNotificationsOpen);

  const [menuOpen, setMenuOpen] = useState(false);
  const [agents, setAgents] = useState<AgentRecord[]>([]);
  const dropdownRef = useRef<HTMLDivElement>(null);

  const searchHint = formatShortcutDisplay(searchBinding);
  const launcherHint = formatShortcutDisplay(launcherBinding);

  const unreadCount = overview?.unread_notifications ?? 0;
  const pendingCount = overview?.pending_approvals ?? 0;
  const alertBadge = unreadCount + pendingCount;
  const activeJobs = overview?.active_jobs ?? 0;

  useEffect(() => {
    if (!menuOpen) return;
    let cancelled = false;
    void ipc
      .listAgents(false)
      .then((list) => {
        if (!cancelled) setAgents(list);
      })
      .catch(() => {
        /* browser preview fallback */
      });

    const onClickOutside = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    window.addEventListener("mousedown", onClickOutside);
    return () => {
      cancelled = true;
      window.removeEventListener("mousedown", onClickOutside);
    };
  }, [menuOpen]);

  const anyWorking =
    activeJobs > 0 || agents.some((a) => presenceLabel(a.presence_state).working);
  const anyWaiting =
    pendingCount > 0 || agents.some((a) => presenceLabel(a.presence_state).waiting);

  const fallbackAgents = [
    { id: "atlas", name: "Atlas", role: "Planner", presence_state: "idle" },
    { id: "nova", name: "Nova", role: "Research", presence_state: "idle" },
    { id: "pixel", name: "Pixel", role: "Creative", presence_state: "idle" },
    { id: "coder", name: "Coder", role: "DevEnv", presence_state: "idle" },
    { id: "sage", name: "Sage", role: "Memory", presence_state: "idle" },
    { id: "sentinel", name: "Sentinel", role: "Security", presence_state: "idle" },
    { id: "echo", name: "Echo", role: "Voice & Comms", presence_state: "idle" },
  ];
  const displayAgents = agents.length > 0 ? agents : fallbackAgents;

  return (
    <header className="relative z-30 flex h-14 shrink-0 items-center justify-between bg-[var(--bg-app)] px-5">
      {/* Left spacer to keep Juno pill centered */}
      <div className="w-24 shrink-0" />

      {/* Centered Juno Agent Status Pill Dropdown (exact mockup!) */}
      <div className="relative" ref={dropdownRef}>
        <button
          type="button"
          onClick={() => setMenuOpen((v) => !v)}
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          className="inline-flex items-center gap-2 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-elevated)]/80 px-3.5 py-1.5 text-[13px] font-medium text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.03)] hover:border-[var(--border-strong)] transition-all"
        >
          <span
            className={cn(
              "h-2.5 w-2.5 rounded-full transition-colors",
              anyWorking
                ? "bg-[var(--success)] animate-pulse"
                : anyWaiting
                  ? "bg-[var(--accent-warm)]"
                  : "bg-[var(--text-primary)]",
            )}
          />
          <span>Juno</span>
          {anyWorking && (
            <span className="text-[11px] text-[var(--success)] font-normal">Working</span>
          )}
          <ChevronDown
            className={cn(
              "h-3.5 w-3.5 text-[var(--text-muted)] transition-transform duration-150",
              menuOpen && "rotate-180",
            )}
          />
        </button>

        {menuOpen && (
          <div
            role="menu"
            className="liquid-glass absolute left-1/2 top-full z-50 mt-2 w-64 -translate-x-1/2 rounded-2xl border border-[var(--border-strong)] p-2 shadow-xl"
          >
            <div className="flex items-center justify-between px-2.5 py-1.5 text-[11px] font-medium text-[var(--text-muted)]">
              <span>Agents</span>
              <span>{anyWorking ? "Active" : "All idle"}</span>
            </div>
            <ul className="space-y-0.5 max-h-64 surface-scroll">
              {displayAgents.map((agent) => {
                const st = presenceLabel(agent.presence_state);
                return (
                  <li key={agent.id}>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setMenuOpen(false);
                        setActiveNav("agents");
                      }}
                      className="flex w-full items-center justify-between rounded-xl px-2.5 py-2 text-left text-xs hover:bg-[var(--bg-hover)] transition-colors"
                    >
                      <span className="min-w-0">
                        <span className="block font-medium text-[var(--text-primary)] truncate">
                          {agent.name}
                        </span>
                        <span className="block text-[11px] text-[var(--text-muted)] truncate">
                          {agent.role}
                        </span>
                      </span>
                      <span className="inline-flex items-center gap-1.5 shrink-0 text-[11px] text-[var(--text-secondary)]">
                        <span
                          className={cn(
                            "h-2 w-2 rounded-full",
                            st.working
                              ? "bg-[var(--success)] animate-pulse"
                              : st.waiting
                                ? "bg-[var(--accent-warm)]"
                                : "bg-[var(--text-muted)]/40",
                          )}
                        />
                        {st.text}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>
        )}
      </div>

      {/* Right minimal icon controls (Search, Settings + subtle notifications/launcher) */}
      <div className="flex w-24 shrink-0 items-center justify-end gap-1">
        <button
          type="button"
          onClick={() => setGlobalSearchOpen(true)}
          aria-label="Global Search"
          title={searchHint ? `Global Search (${searchHint})` : "Global Search"}
          className="inline-flex items-center justify-center rounded-full p-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
        >
          <Search className="h-[17px] w-[17px]" strokeWidth={1.75} />
        </button>

        <button
          type="button"
          onClick={() => setCommandLauncherOpen(true)}
          aria-label="Command Launcher"
          title={launcherHint ? `Command Launcher (${launcherHint})` : "Command Launcher"}
          className="hidden sm:inline-flex items-center justify-center gap-1 rounded-full p-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
        >
          <Command className="h-[16px] w-[16px]" strokeWidth={1.75} />
          {launcherHint && <span className="sr-only">{launcherHint}</span>}
        </button>

        <button
          type="button"
          onClick={() => setNotificationsOpen(!notificationsOpen)}
          aria-label={
            alertBadge > 0
              ? `Notification Center (${alertBadge} unread or pending)`
              : "Notification Center"
          }
          title="Notification Center"
          className="relative inline-flex items-center justify-center rounded-full p-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
        >
          <Bell className="h-[17px] w-[17px]" strokeWidth={1.75} />
          {alertBadge > 0 && (
            <span className="absolute right-1 top-1 h-2 w-2 rounded-full bg-[var(--accent-warm)]" />
          )}
        </button>

        <button
          type="button"
          onClick={() => setActiveNav("settings")}
          aria-label="Settings"
          title="Settings"
          className="inline-flex items-center justify-center rounded-full p-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
        >
          <Settings className="h-[17px] w-[17px]" strokeWidth={1.75} />
        </button>

        {rightPanelOpen && (
          <button
            type="button"
            onClick={() => void toggleRightPanel()}
            aria-label="Toggle contextual panel"
            aria-pressed={rightPanelOpen}
            title="Toggle inspector panel"
            className="inline-flex items-center justify-center rounded-full p-2 text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors"
          >
            <PanelRight className="h-[16px] w-[16px]" strokeWidth={1.75} />
          </button>
        )}
      </div>
    </header>
  );
}
