import { Bell, Command, PanelRight, Search } from "lucide-react";
import { formatShortcutDisplay } from "@/lib/shortcuts";
import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import { NAV_ITEMS } from "@/types/nav";

export function TopBar() {
  const activeNav = useAppStore((s) => s.activeNav);
  const overview = useAppStore((s) => s.overview);
  const platform = useAppStore((s) => s.platform);
  const rightPanelOpen = useAppStore((s) => s.settings.appearance.right_panel_open);
  const searchBinding = useAppStore((s) => s.settings.shortcuts.bindings["global_search"] ?? "");
  const launcherBinding = useAppStore(
    (s) => s.settings.shortcuts.bindings["command_launcher"] ?? "",
  );
  const toggleRightPanel = useAppStore((s) => s.toggleRightPanel);
  const setCommandLauncherOpen = useAppStore((s) => s.setCommandLauncherOpen);
  const setGlobalSearchOpen = useAppStore((s) => s.setGlobalSearchOpen);
  const notificationsOpen = useAppStore((s) => s.notificationsOpen);
  const setNotificationsOpen = useAppStore((s) => s.setNotificationsOpen);

  const searchHint = formatShortcutDisplay(searchBinding);
  const launcherHint = formatShortcutDisplay(launcherBinding);

  const currentNav = NAV_ITEMS.find((n) => n.id === activeNav) ?? NAV_ITEMS[0];
  const unreadCount = overview?.unread_notifications ?? 0;
  const pendingCount = overview?.pending_approvals ?? 0;
  const alertBadge = unreadCount + pendingCount;

  const statusText = platform
    ? platform.is_macos
      ? "macOS native"
      : `${platform.os} dev host`
    : "UI preview";

  return (
    <header className="flex h-12 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-app)] px-5">
      <div className="flex items-center gap-3 min-w-0">
        <h1 className="text-[14px] font-semibold tracking-tight text-[var(--text-primary)] truncate">
          {currentNav?.label ?? "Home"}
        </h1>
        {currentNav && !currentNav.built && (
          <span className="inline-flex items-center rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)]">
            Phase {currentNav.phase}
          </span>
        )}
        <span className="hidden sm:inline-flex items-center gap-1.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[10.5px] text-[var(--text-muted)]">
          <span
            className={cn(
              "h-1.5 w-1.5 rounded-full",
              platform?.is_macos ? "bg-[var(--success)]" : "bg-[var(--accent-warm)]",
            )}
          />
          {statusText}
        </span>
      </div>

      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => setGlobalSearchOpen(true)}
          aria-label="Global Search"
          title={searchHint ? `Global Search (${searchHint})` : "Global Search"}
          className="inline-flex items-center gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors"
        >
          <Search className="h-3.5 w-3.5" />
          <span className="hidden md:inline">Search</span>
          {searchHint && (
            <kbd className="hidden lg:inline font-mono text-[10px] text-[var(--text-muted)]">
              {searchHint}
            </kbd>
          )}
        </button>

        <button
          type="button"
          onClick={() => setCommandLauncherOpen(true)}
          aria-label="Command Launcher"
          title={launcherHint ? `Command Launcher (${launcherHint})` : "Command Launcher"}
          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors"
        >
          <Command className="h-3.5 w-3.5" />
          {launcherHint && (
            <kbd className="hidden md:inline font-mono text-[10px] text-[var(--text-muted)]">
              {launcherHint}
            </kbd>
          )}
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
          className={cn(
            "relative inline-flex items-center justify-center rounded-lg border p-1.5 transition-colors",
            notificationsOpen
              ? "border-[var(--border-strong)] bg-[var(--bg-elevated)] text-[var(--text-primary)]"
              : "border-transparent text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
          )}
        >
          <Bell className="h-4 w-4" />
          {alertBadge > 0 && (
            <span className="absolute -right-0.5 -top-0.5 inline-flex h-4 min-w-[16px] items-center justify-center rounded-full bg-[var(--accent-warm)] px-1 text-[9.5px] font-semibold text-[var(--accent-ink)] tabular-nums">
              {alertBadge > 99 ? "99+" : alertBadge}
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={() => void toggleRightPanel()}
          aria-label="Toggle contextual panel"
          aria-pressed={rightPanelOpen}
          title="Toggle inspector panel"
          className={cn(
            "inline-flex items-center justify-center rounded-lg border p-1.5 transition-colors",
            rightPanelOpen
              ? "border-[var(--border-strong)] bg-[var(--bg-elevated)] text-[var(--text-primary)]"
              : "border-transparent text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
          )}
        >
          <PanelRight className="h-4 w-4" />
        </button>
      </div>
    </header>
  );
}
