import { cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";

export function StatusBar() {
  const overview = useAppStore((s) => s.overview);
  const platform = useAppStore((s) => s.platform);
  const backendError = useAppStore((s) => s.backendError);

  const dbConnected = Boolean(overview && !backendError);

  return (
    <footer className="flex h-6 shrink-0 items-center justify-between border-t border-[var(--border-subtle)] bg-[var(--bg-app)] px-5 text-[10.5px] text-[var(--text-muted)]">
      <div className="flex items-center gap-3.5 min-w-0">
        <span className="inline-flex items-center gap-1.5">
          <span
            className={cn(
              "h-1.5 w-1.5 rounded-full",
              dbConnected ? "bg-[var(--success)]" : "bg-[var(--accent-warm)]",
            )}
          />
          <span>
            {dbConnected
              ? `SQLite ${overview?.db_status.journal_mode.toUpperCase()} · v${overview?.db_status.schema_version}`
              : backendError?.code === "NotInDesktopRuntime"
                ? "Browser preview (no backend)"
                : "Backend unavailable"}
          </span>
        </span>
        <span className="hidden sm:inline tabular-nums">
          {overview ? `${overview.active_jobs} active jobs` : "— active jobs"}
        </span>
        <span className="hidden sm:inline tabular-nums">
          {overview ? `${overview.pending_approvals} pending approvals` : "— pending approvals"}
        </span>
      </div>

      <div className="flex items-center gap-3.5 shrink-0">
        <span className="hidden md:inline">
          {overview ? `${overview.providers_configured} providers` : "— providers"}
        </span>
        <span className="font-mono text-[10px]">
          {platform ? platform.os_version : "desktop target: macOS"}
        </span>
      </div>
    </footer>
  );
}
