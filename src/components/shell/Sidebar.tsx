import { motion } from "framer-motion";
import {
  BarChart3,
  Bot,
  Brain,
  FolderKanban,
  GitBranch,
  Globe,
  Home,
  Mail,
  MessageSquare,
  Monitor,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  Plug,
  Plus,
  Search,
  Settings,
  Sparkles,
  Workflow,
  type LucideIcon,
} from "lucide-react";
import { JunoMark } from "@/components/ui/JunoMark";
import { formatShortcutDisplay } from "@/lib/shortcuts";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import { NAV_GROUPS, NAV_ITEMS, type NavId } from "@/types/nav";

const NAV_ICONS: Record<NavId, LucideIcon> = {
  home: Home,
  chat: MessageSquare,
  agents: Bot,
  swarms: Network,
  chains: GitBranch,
  workflows: Workflow,
  computer: Monitor,
  browser: Globe,
  communications: Mail,
  research: Search,
  creative: Sparkles,
  projects: FolderKanban,
  skills_mcp: Plug,
  memory: Brain,
  analytics: BarChart3,
  settings: Settings,
};

const NAV_BADGE_COLORS: Record<NavId, string> = {
  home: "bg-zinc-500/15 text-zinc-600 dark:text-zinc-300",
  chat: "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400",
  agents: "bg-amber-500/15 text-amber-600 dark:text-amber-400",
  swarms: "bg-violet-500/15 text-violet-600 dark:text-violet-400",
  chains: "bg-sky-500/15 text-sky-600 dark:text-sky-400",
  workflows: "bg-indigo-500/15 text-indigo-600 dark:text-indigo-400",
  computer: "bg-orange-500/15 text-orange-600 dark:text-orange-400",
  browser: "bg-blue-500/15 text-blue-600 dark:text-blue-400",
  communications: "bg-rose-500/15 text-rose-600 dark:text-rose-400",
  research: "bg-cyan-500/15 text-cyan-600 dark:text-cyan-400",
  creative: "bg-fuchsia-500/15 text-fuchsia-600 dark:text-fuchsia-400",
  projects: "bg-teal-500/15 text-teal-600 dark:text-teal-400",
  skills_mcp: "bg-purple-500/15 text-purple-600 dark:text-purple-400",
  memory: "bg-pink-500/15 text-pink-600 dark:text-pink-400",
  analytics: "bg-lime-500/15 text-lime-600 dark:text-lime-400",
  settings: "bg-zinc-500/15 text-zinc-600 dark:text-zinc-300",
};

export function Sidebar() {
  const activeNav = useAppStore((s) => s.activeNav);
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const setGlobalSearchOpen = useAppStore((s) => s.setGlobalSearchOpen);
  const collapsed = useAppStore((s) => s.settings.appearance.sidebar_collapsed);
  const compact = useAppStore((s) => s.settings.appearance.compact_sidebar);
  const displayName = useAppStore((s) => s.settings.general.display_name);
  const toggleSidebarBinding = useAppStore(
    (s) => s.settings.shortcuts.bindings["toggle_sidebar"] ?? "",
  );
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const overview = useAppStore((s) => s.overview);

  const toggleHint = formatShortcutDisplay(toggleSidebarBinding);
  const pendingApprovals = overview?.pending_approvals ?? 0;
  const activeJobs = overview?.active_jobs ?? 0;
  const initials = (displayName || "Juno")
    .trim()
    .split(/\s+/)
    .map((p) => p[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();

  return (
    <aside
      className={cn(
        "liquid-sidebar flex h-full shrink-0 flex-col border-r border-[var(--border-subtle)] transition-[width] duration-200 ease-out",
        collapsed ? "w-[64px]" : "w-[244px]",
      )}
    >
      {/* Clean macOS Header + Quick Compose */}
      <div
        className={cn(
          "flex h-13 shrink-0 items-center px-3.5",
          collapsed ? "justify-center" : "justify-between",
        )}
      >
        <button
          type="button"
          onClick={() => setActiveNav("home")}
          aria-label="Juno Home"
          className="flex items-center gap-2.5 rounded-xl focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--ring)]"
          title="Juno Home"
        >
          <JunoMark size="sm" variant="badge" />
          {!collapsed && (
            <span className="text-[14.5px] font-semibold tracking-tight text-[var(--text-primary)]">
              Juno
            </span>
          )}
        </button>

        {!collapsed && (
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => setActiveNav("chat")}
              aria-label="New chat"
              title="Open Chat"
              className="rounded-full p-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
            >
              <Plus className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => void toggleSidebar()}
              aria-label="Collapse sidebar"
              title={toggleHint ? `Collapse sidebar (${toggleHint})` : "Collapse sidebar"}
              className="rounded-full p-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
            >
              <PanelLeftClose className="h-3.5 w-3.5" />
            </button>
          </div>
        )}
      </div>

      {/* Grokbot-style Pill Search Trigger */}
      {!collapsed && (
        <div className="px-3 pb-2.5">
          <button
            type="button"
            onClick={() => setGlobalSearchOpen(true)}
            className="flex w-full items-center gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)]/80 px-3 py-1.5 text-xs text-[var(--text-muted)] shadow-[inset_0_1px_0_var(--specular)] hover:border-[var(--border-strong)] hover:text-[var(--text-secondary)] transition-colors"
          >
            <Search className="h-3.5 w-3.5 shrink-0" />
            <span>Search</span>
          </button>
        </div>
      )}

      {/* Clean 16-area navigation with Swift spring active pill */}
      <nav aria-label="Primary navigation" className="surface-scroll flex-1 px-2.5 py-1 space-y-3">
        {NAV_GROUPS.map((group) => {
          const items = NAV_ITEMS.filter((item) => item.group === group);
          return (
            <div key={group}>
              {!collapsed && (
                <p className="px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]/80">
                  {group}
                </p>
              )}
              <ul className="space-y-0.5">
                {items.map((item) => {
                  const Icon = NAV_ICONS[item.id];
                  const isActive = activeNav === item.id;
                  const showApprovalBadge = item.id === "settings" && pendingApprovals > 0;
                  const showJobsBadge = item.id === "home" && activeJobs > 0;
                  const badgeCount = showApprovalBadge
                    ? pendingApprovals
                    : showJobsBadge
                      ? activeJobs
                      : 0;
                  const collapsedLabel = item.built
                    ? item.label
                    : `${item.label} (Phase ${item.phase})`;

                  return (
                    <li key={item.id} className="relative">
                      <button
                        type="button"
                        onClick={() => setActiveNav(item.id)}
                        aria-current={isActive ? "page" : undefined}
                        aria-label={collapsed ? collapsedLabel : undefined}
                        title={collapsed ? collapsedLabel : undefined}
                        className={cn(
                          "group relative flex w-full items-center rounded-xl transition-colors",
                          compact ? "py-1 text-[12.5px]" : "py-1.5 text-[13px]",
                          collapsed ? "justify-center px-0" : "justify-between px-2",
                          isActive
                            ? "text-[var(--text-primary)] font-medium"
                            : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
                        )}
                      >
                        {isActive && (
                          <motion.span
                            layoutId="sidebar-active-pill"
                            transition={{ type: "spring", stiffness: 460, damping: 36 }}
                            className="absolute inset-0 -z-0 rounded-xl bg-[var(--bg-elevated)] shadow-[0_1px_3px_rgba(0,0,0,0.06),inset_0_1px_0_var(--specular)]"
                          />
                        )}
                        <span className="relative z-10 flex items-center gap-2.5 min-w-0">
                          <span
                            className={cn(
                              "flex h-6 w-6 shrink-0 items-center justify-center rounded-full transition-transform group-hover:scale-105",
                              NAV_BADGE_COLORS[item.id],
                            )}
                          >
                            <Icon className="h-3.5 w-3.5" strokeWidth={isActive ? 2.1 : 1.85} />
                          </span>
                          {!collapsed && <span className="truncate">{item.label}</span>}
                        </span>

                        {!collapsed && badgeCount > 0 ? (
                          <span
                            className={cn(
                              "relative z-10 ml-2 inline-flex min-w-[18px] items-center justify-center rounded-full px-1.5 py-0.5 text-[10px] font-semibold tabular-nums",
                              showApprovalBadge
                                ? "bg-[var(--accent-warm)] text-[var(--accent-ink)]"
                                : "bg-[var(--bg-surface)] text-[var(--text-secondary)] border border-[var(--border-subtle)]",
                            )}
                          >
                            {badgeCount}
                          </span>
                        ) : !collapsed && !item.built ? (
                          <span className="relative z-10 ml-2 text-[10px] text-[var(--text-muted)] tabular-nums">
                            P{item.phase}
                          </span>
                        ) : null}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          );
        })}
      </nav>

      {/* Bottom Profile / Expand Anchor */}
      <div className="shrink-0 border-t border-[var(--border-subtle)] p-2.5">
        {collapsed ? (
          <button
            type="button"
            onClick={() => void toggleSidebar()}
            aria-label="Expand sidebar"
            title={toggleHint ? `Expand sidebar (${toggleHint})` : "Expand sidebar"}
            className="flex w-full items-center justify-center rounded-xl py-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
          >
            <PanelLeftOpen className="h-4 w-4" />
          </button>
        ) : (
          <button
            type="button"
            onClick={() => setActiveNav("settings")}
            className="flex w-full items-center justify-between rounded-xl px-2 py-1.5 text-left hover:bg-[var(--bg-hover)] transition-colors"
          >
            <span className="flex items-center gap-2.5 min-w-0">
              <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[var(--bg-elevated)] text-[10px] font-semibold text-[var(--text-primary)] border border-[var(--border-subtle)]">
                {initials}
              </span>
              <span className="truncate text-xs font-medium text-[var(--text-primary)]">
                {displayName || "Juno User"}
              </span>
            </span>
            <span className="font-mono text-[10px] text-[var(--text-muted)]">v0.1.0</span>
          </button>
        )}
      </div>
    </aside>
  );
}
