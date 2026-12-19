import {
  Activity,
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

export function Sidebar() {
  const activeNav = useAppStore((s) => s.activeNav);
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const collapsed = useAppStore((s) => s.settings.appearance.sidebar_collapsed);
  const compact = useAppStore((s) => s.settings.appearance.compact_sidebar);
  const toggleSidebarBinding = useAppStore(
    (s) => s.settings.shortcuts.bindings["toggle_sidebar"] ?? "",
  );
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const overview = useAppStore((s) => s.overview);

  const toggleHint = formatShortcutDisplay(toggleSidebarBinding);
  const pendingApprovals = overview?.pending_approvals ?? 0;
  const activeJobs = overview?.active_jobs ?? 0;

  return (
    <aside
      className={cn(
        "flex h-full shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-sidebar)] transition-[width] duration-200 ease-out",
        collapsed ? "w-[60px]" : "w-[228px]",
      )}
    >
      {/* Brand header */}
      <div
        className={cn(
          "flex h-12 shrink-0 items-center border-b border-[var(--border-subtle)] px-3",
          collapsed ? "justify-center" : "justify-between",
        )}
      >
        <button
          type="button"
          onClick={() => setActiveNav("home")}
          aria-label="Juno Home"
          className="flex items-center gap-2.5 rounded-lg focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--ring)]"
          title="Juno Home"
        >
          <JunoMark size="sm" variant="badge" />
          {!collapsed && (
            <span className="text-[14px] font-semibold tracking-tight text-[var(--text-primary)]">
              Juno
            </span>
          )}
        </button>

        {!collapsed && (
          <button
            type="button"
            onClick={() => void toggleSidebar()}
            aria-label="Collapse sidebar"
            title={toggleHint ? `Collapse sidebar (${toggleHint})` : "Collapse sidebar"}
            className="rounded-md p-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
          >
            <PanelLeftClose className="h-3.5 w-3.5" />
          </button>
        )}
      </div>

      {/* Scrollable 16-area navigation */}
      <nav aria-label="Primary navigation" className="surface-scroll flex-1 px-2 py-2.5 space-y-3.5">
        {NAV_GROUPS.map((group) => {
          const items = NAV_ITEMS.filter((item) => item.group === group);
          return (
            <div key={group}>
              {!collapsed && (
                <p className="px-2.5 pb-1 text-[10px] font-medium uppercase tracking-[0.09em] text-[var(--text-muted)]">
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
                    <li key={item.id}>
                      <button
                        type="button"
                        onClick={() => setActiveNav(item.id)}
                        aria-current={isActive ? "page" : undefined}
                        aria-label={collapsed ? collapsedLabel : undefined}
                        title={collapsed ? collapsedLabel : undefined}
                        className={cn(
                          "group flex w-full items-center rounded-lg transition-colors",
                          compact ? "py-1 text-[12.5px]" : "py-1.5 text-[13px]",
                          collapsed ? "justify-center px-0" : "justify-between px-2.5",
                          isActive
                            ? "bg-[var(--bg-elevated)] text-[var(--text-primary)] font-medium shadow-[inset_0_0_0_1px_var(--border-subtle)]"
                            : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
                        )}
                      >
                        <span className="flex items-center gap-2.5 min-w-0">
                          <Icon
                            className={cn(
                              "h-4 w-4 shrink-0 transition-colors",
                              isActive
                                ? "text-[var(--text-primary)]"
                                : "text-[var(--text-muted)] group-hover:text-[var(--text-secondary)]",
                            )}
                            strokeWidth={isActive ? 2 : 1.75}
                          />
                          {!collapsed && <span className="truncate">{item.label}</span>}
                        </span>

                        {!collapsed && badgeCount > 0 ? (
                          <span
                            className={cn(
                              "ml-2 inline-flex min-w-[18px] items-center justify-center rounded-full px-1.5 py-0.5 text-[10px] font-medium tabular-nums",
                              showApprovalBadge
                                ? "bg-[var(--accent-warm)] text-[var(--accent-ink)]"
                                : "bg-[var(--bg-surface)] text-[var(--text-secondary)] border border-[var(--border-subtle)]",
                            )}
                          >
                            {badgeCount}
                          </span>
                        ) : !collapsed && !item.built ? (
                          <span className="ml-2 text-[10px] text-[var(--text-muted)] tabular-nums">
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

      {/* Expand button when collapsed + live activity summary */}
      <div className="shrink-0 border-t border-[var(--border-subtle)] p-2">
        {collapsed ? (
          <button
            type="button"
            onClick={() => void toggleSidebar()}
            aria-label="Expand sidebar"
            title={toggleHint ? `Expand sidebar (${toggleHint})` : "Expand sidebar"}
            className="flex w-full items-center justify-center rounded-lg py-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
          >
            <PanelLeftOpen className="h-4 w-4" />
          </button>
        ) : (
          <div className="flex items-center justify-between px-2 py-1 text-[11px] text-[var(--text-muted)]">
            <span className="flex items-center gap-1.5">
              <Activity className="h-3 w-3" />
              <span>Phase 1</span>
            </span>
            <span className="tabular-nums">v0.1.0</span>
          </div>
        )}
      </div>
    </aside>
  );
}
