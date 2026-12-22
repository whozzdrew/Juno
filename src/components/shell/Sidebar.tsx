import { useState } from "react";
import { motion } from "framer-motion";
import {
  BarChart3,
  Bot,
  Brain,
  ChevronDown,
  Folder,
  GitBranch,
  Globe,
  Home,
  Mail,
  MessageCircle,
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
import { NAV_ITEMS, type NavId } from "@/types/nav";

const PRIMARY_NAV_IDS: NavId[] = ["chat", "agents", "swarms", "workflows", "projects"];

const NAV_ICONS: Record<NavId, LucideIcon> = {
  home: Home,
  chat: MessageCircle,
  agents: Bot,
  swarms: Network,
  chains: GitBranch,
  workflows: Workflow,
  computer: Monitor,
  browser: Globe,
  communications: Mail,
  research: Search,
  creative: Sparkles,
  projects: Folder,
  skills_mcp: Plug,
  memory: Brain,
  analytics: BarChart3,
  settings: Settings,
};

export function Sidebar() {
  const activeNav = useAppStore((s) => s.activeNav);
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const collapsed = useAppStore((s) => s.settings.appearance.sidebar_collapsed);
  const toggleSidebarBinding = useAppStore(
    (s) => s.settings.shortcuts.bindings["toggle_sidebar"] ?? "",
  );
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const overview = useAppStore((s) => s.overview);

  const [moreOpen, setMoreOpen] = useState(false);

  const toggleHint = formatShortcutDisplay(toggleSidebarBinding);
  const pendingApprovals = overview?.pending_approvals ?? 0;

  const primaryItems = PRIMARY_NAV_IDS.map((id) => NAV_ITEMS.find((n) => n.id === id)).filter(
    (n): n is NonNullable<typeof n> => Boolean(n),
  );
  const secondaryItems = NAV_ITEMS.filter((n) => !PRIMARY_NAV_IDS.includes(n.id));
  const secondaryActive = secondaryItems.some((n) => n.id === activeNav);

  const renderItem = (item: (typeof NAV_ITEMS)[number]) => {
    const Icon = NAV_ICONS[item.id];
    const isActive = activeNav === item.id;
    const showBadge = item.id === "settings" && pendingApprovals > 0;

    return (
      <li key={item.id} className="relative">
        <button
          type="button"
          onClick={() => setActiveNav(item.id)}
          aria-current={isActive ? "page" : undefined}
          aria-label={collapsed ? item.label : undefined}
          title={collapsed ? item.label : undefined}
          className={cn(
            "group relative flex w-full items-center rounded-full transition-colors py-2 text-[13.5px]",
            collapsed ? "justify-center px-0" : "justify-between px-3.5",
            isActive
              ? "text-[var(--text-primary)] font-medium"
              : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
          )}
        >
          {isActive && (
            <motion.span
              layoutId="sidebar-active-pill"
              transition={{ type: "spring", stiffness: 460, damping: 36 }}
              className="absolute inset-0 -z-0 rounded-full bg-[var(--bg-elevated)]"
            />
          )}
          <span className="relative z-10 flex items-center gap-3 min-w-0">
            <Icon
              className={cn(
                "h-[17px] w-[17px] shrink-0 transition-colors",
                isActive ? "text-[var(--text-primary)]" : "text-[var(--text-secondary)]",
              )}
              strokeWidth={1.75}
            />
            {!collapsed && <span className="truncate">{item.label}</span>}
          </span>
          {!collapsed && showBadge && (
            <span className="relative z-10 ml-2 inline-flex min-w-[18px] items-center justify-center rounded-full bg-[var(--accent-warm)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--accent-ink)] tabular-nums">
              {pendingApprovals}
            </span>
          )}
        </button>
      </li>
    );
  };

  return (
    <aside
      className={cn(
        "liquid-sidebar flex h-full shrink-0 flex-col border-r border-[var(--border-subtle)] transition-[width] duration-200 ease-out",
        collapsed ? "w-[64px]" : "w-[204px]",
      )}
    >
      {/* macOS Overlay titlebar drag strip for native traffic lights */}
      <div data-tauri-drag-region className="h-9 w-full shrink-0" />

      {/* Clean standalone Juno mascot at top */}
      <div
        data-tauri-drag-region
        className={cn(
          "flex shrink-0 items-center pt-1 pb-4 px-4",
          collapsed ? "justify-center" : "justify-between",
        )}
      >
        <button
          type="button"
          onClick={() => setActiveNav("home")}
          aria-label="Juno Home"
          title="Juno Home"
          className="rounded-xl transition-transform hover:scale-105 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--ring)]"
        >
          <JunoMark size="md" variant="ghost" />
        </button>

        {!collapsed && (
          <button
            type="button"
            onClick={() => void toggleSidebar()}
            aria-label="Collapse sidebar"
            title={toggleHint ? `Collapse sidebar (${toggleHint})` : "Collapse sidebar"}
            className="rounded-full p-1.5 text-[var(--text-muted)] opacity-60 hover:bg-[var(--bg-hover)] hover:opacity-100 transition-all"
          >
            <PanelLeftClose className="h-3.5 w-3.5" />
          </button>
        )}
      </div>

      {/* Ultra-clean 5-item primary nav + collapsible More drawer */}
      <nav aria-label="Primary navigation" className="surface-scroll flex-1 px-3 py-1 space-y-1">
        <ul className="space-y-1">{primaryItems.map(renderItem)}</ul>

        {!collapsed && (
          <div className="pt-3">
            <button
              type="button"
              onClick={() => setMoreOpen((v) => !v)}
              aria-expanded={moreOpen || secondaryActive}
              className="flex w-full items-center justify-between rounded-full px-3.5 py-1.5 text-[12px] font-medium text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
            >
              <span>More</span>
              <ChevronDown
                className={cn(
                  "h-3.5 w-3.5 transition-transform duration-200",
                  (moreOpen || secondaryActive) && "rotate-180",
                )}
              />
            </button>

            {(moreOpen || secondaryActive) && (
              <ul className="mt-1 space-y-0.5">{secondaryItems.map(renderItem)}</ul>
            )}
          </div>
        )}
      </nav>

      {/* Expand button only when collapsed (no Account clutter) */}
      {collapsed && (
        <div className="shrink-0 p-2.5">
          <button
            type="button"
            onClick={() => void toggleSidebar()}
            aria-label="Expand sidebar"
            title={toggleHint ? `Expand sidebar (${toggleHint})` : "Expand sidebar"}
            className="flex w-full items-center justify-center rounded-full py-2 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
          >
            <PanelLeftOpen className="h-4 w-4" />
          </button>
        </div>
      )}
    </aside>
  );
}
