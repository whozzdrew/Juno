import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Bell, Check, ChevronDown, Command, PanelRight, Search, Settings } from "lucide-react";
import { AgentPfp } from "@/components/ui/AgentPfp";
import { ipc } from "@/lib/ipc";
import { formatShortcutDisplay } from "@/lib/shortcuts";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import type { AgentRecord } from "@/types/ipc";

function presenceLabel(state: string): { text: string; working: boolean; waiting: boolean } {
  const s = state.toLowerCase();
  if (s.includes("wait") || s.includes("approval")) {
    return { text: "Waiting", working: false, waiting: true };
  }
  if (s !== "idle" && s !== "done" && s !== "paused" && s !== "offline") {
    return { text: "Working", working: true, waiting: false };
  }
  return { text: "Idle", working: false, waiting: false };
}

interface PillAgent {
  id: string;
  key: string;
  name: string;
  role: string;
  presence_state: string;
}

const DEFAULT_AGENTS: PillAgent[] = [
  { id: "juno", key: "juno", name: "Juno", role: "Assistant", presence_state: "idle" },
  { id: "atlas", key: "atlas", name: "Atlas", role: "Planner", presence_state: "idle" },
  { id: "nova", key: "nova", name: "Nova", role: "Research", presence_state: "idle" },
  { id: "pixel", key: "pixel", name: "Pixel", role: "Creative", presence_state: "idle" },
  { id: "coder", key: "coder", name: "Coder", role: "DevEnv", presence_state: "idle" },
  { id: "sage", key: "sage", name: "Sage", role: "Memory", presence_state: "idle" },
  { id: "sentinel", key: "sentinel", name: "Sentinel", role: "Security", presence_state: "idle" },
  { id: "echo", key: "echo", name: "Echo", role: "Voice & Comms", presence_state: "idle" },
];

export function TopBar() {
  const overview = useAppStore((s) => s.overview);
  const activeAgentId = useAppStore((s) => s.activeAgentId);
  const setActiveAgentId = useAppStore((s) => s.setActiveAgentId);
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
  const [liveAgents, setLiveAgents] = useState<AgentRecord[]>([]);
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
        if (!cancelled) setLiveAgents(list);
      })
      .catch(() => {
        /* preview fallback */
      });

    const onClickOutside = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    const onEscape = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuOpen(false);
    };
    window.addEventListener("mousedown", onClickOutside);
    window.addEventListener("keydown", onEscape);
    return () => {
      cancelled = true;
      window.removeEventListener("mousedown", onClickOutside);
      window.removeEventListener("keydown", onEscape);
    };
  }, [menuOpen]);

  const roster: PillAgent[] =
    liveAgents.length > 0
      ? [
          {
            id: "juno",
            key: "juno",
            name: "Juno",
            role: "Assistant",
            presence_state: activeJobs > 0 ? "working" : "idle",
          },
          ...liveAgents.map((a) => ({
            id: a.id,
            key: a.slug || a.name.toLowerCase(),
            name: a.name,
            role: a.role,
            presence_state: a.presence_state,
          })),
        ]
      : DEFAULT_AGENTS;

  const workingAgent = roster.find((a) => presenceLabel(a.presence_state).working);
  const selectedAgent =
    roster.find((a) => a.id === activeAgentId || a.key === activeAgentId) ?? roster[0]!;
  const pillAgent = workingAgent ?? selectedAgent;
  const pillState = presenceLabel(pillAgent.presence_state);

  return (
    <header
      data-tauri-drag-region
      className="relative z-30 flex h-14 shrink-0 items-center justify-between bg-[var(--bg-app)] px-5"
    >
      <div data-tauri-drag-region className="h-full w-28 shrink-0" />

      {/* Animated Pill Agent Switcher */}
      <div className="relative" ref={dropdownRef}>
        <motion.button
          type="button"
          whileHover={{ scale: 1.02 }}
          whileTap={{ scale: 0.97 }}
          onClick={() => setMenuOpen((v) => !v)}
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          className="liquid-glass inline-flex items-center gap-2 rounded-full border border-[var(--border-subtle)] px-2.5 py-1.5 pr-3.5 text-[13.5px] font-medium text-[var(--text-primary)] hover:border-[var(--border-strong)] transition-colors"
        >
          <AgentPfp agentKey={pillAgent.key} size="sm" working={pillState.working} className="h-6 w-6" />
          <motion.span
            key={pillAgent.id}
            initial={{ opacity: 0, y: 3 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.16 }}
            className="tracking-tight"
          >
            {pillAgent.name}
          </motion.span>
          {pillState.working && (
            <span className="rounded-full bg-[var(--success)]/15 px-1.5 py-0.5 text-[10px] font-medium text-[var(--success)]">
              Working
            </span>
          )}
          <ChevronDown
            className={cn(
              "h-3.5 w-3.5 text-[var(--text-muted)] transition-transform duration-200",
              menuOpen && "rotate-180",
            )}
          />
        </motion.button>

        <AnimatePresence>
          {menuOpen && (
            <motion.div
              role="menu"
              initial={{ opacity: 0, y: -8, scale: 0.94 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -6, scale: 0.95 }}
              transition={{ type: "spring", stiffness: 480, damping: 32 }}
              className="liquid-glass absolute left-1/2 top-full z-50 mt-2.5 w-[272px] -translate-x-1/2 rounded-[26px] border border-[var(--border-strong)] p-2 shadow-[0_24px_60px_rgba(0,0,0,0.16)]"
            >
              <ul className="space-y-1 max-h-80 surface-scroll">
                {roster.map((agent, idx) => {
                  const st = presenceLabel(agent.presence_state);
                  const isSelected = agent.id === selectedAgent.id;
                  return (
                    <motion.li
                      key={agent.id}
                      initial={{ opacity: 0, y: 4 }}
                      animate={{ opacity: 1, y: 0 }}
                      transition={{ delay: idx * 0.025, duration: 0.16 }}
                    >
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setActiveAgentId(agent.id);
                          setMenuOpen(false);
                        }}
                        className={cn(
                          "flex w-full items-center justify-between gap-2.5 rounded-full px-2.5 py-2 text-left transition-all",
                          isSelected
                            ? "bg-[var(--bg-elevated)] shadow-[inset_0_1px_0_var(--specular)]"
                            : "hover:bg-[var(--bg-hover)]",
                        )}
                      >
                        <span className="flex items-center gap-2.5 min-w-0">
                          <AgentPfp agentKey={agent.key} size="sm" working={st.working} />
                          <span className="min-w-0">
                            <span className="flex items-center gap-1.5 text-[13px] font-medium text-[var(--text-primary)] truncate">
                              {agent.name}
                              {isSelected && (
                                <Check className="h-3 w-3 text-[var(--text-muted)] shrink-0" />
                              )}
                            </span>
                            <span className="block text-[11px] text-[var(--text-muted)] truncate">
                              {agent.role}
                            </span>
                          </span>
                        </span>
                        <span
                          className={cn(
                            "inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[10.5px] font-medium shrink-0",
                            st.working
                              ? "bg-[var(--success)]/15 text-[var(--success)]"
                              : st.waiting
                                ? "bg-[var(--accent-warm)]/15 text-[var(--accent-warm)]"
                                : "bg-[var(--bg-hover)] text-[var(--text-muted)]",
                          )}
                        >
                          <span
                            className={cn(
                              "h-1.5 w-1.5 rounded-full",
                              st.working
                                ? "bg-[var(--success)] animate-pulse"
                                : st.waiting
                                  ? "bg-[var(--accent-warm)]"
                                  : "bg-[var(--text-muted)]/50",
                            )}
                          />
                          {st.text}
                        </span>
                      </button>
                    </motion.li>
                  );
                })}
              </ul>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Right minimal icon controls */}
      <div className="flex w-28 shrink-0 items-center justify-end gap-1">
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
