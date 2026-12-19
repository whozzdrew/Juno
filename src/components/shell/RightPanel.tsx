import { ShieldCheck, X } from "lucide-react";
import { useAppStore } from "@/stores/appStore";
import { NAV_ITEMS } from "@/types/nav";

export function RightPanel() {
  const activeNav = useAppStore((s) => s.activeNav);
  const platform = useAppStore((s) => s.platform);
  const overview = useAppStore((s) => s.overview);
  const approvals = useAppStore((s) => s.approvals);
  const decideApproval = useAppStore((s) => s.decideApproval);
  const toggleRightPanel = useAppStore((s) => s.toggleRightPanel);
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const setActiveSettingsSection = useAppStore((s) => s.setActiveSettingsSection);

  const navMeta = NAV_ITEMS.find((n) => n.id === activeNav);

  return (
    <aside
      aria-label="Contextual inspector"
      className="flex h-full w-[280px] shrink-0 flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-sidebar)]"
    >
      <div className="flex h-12 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-4">
        <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
          Inspector
        </span>
        <button
          type="button"
          onClick={() => void toggleRightPanel()}
          aria-label="Close contextual panel"
          className="rounded-md p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="surface-scroll flex-1 p-4 space-y-5">
        <div>
          <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
            Current view
          </p>
          <p className="mt-1.5 text-sm font-medium text-[var(--text-primary)]">
            {navMeta?.label ?? "Home"}
          </p>
          <p className="mt-1 text-xs leading-relaxed text-[var(--text-secondary)]">
            {navMeta?.summary}
          </p>
        </div>

        <div className="border-t border-[var(--border-subtle)] pt-4">
          <div className="flex items-center justify-between">
            <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
              Pending approvals
            </p>
            <span className="text-[11px] font-mono text-[var(--text-secondary)]">
              {overview ? overview.pending_approvals : "—"}
            </span>
          </div>
          {!overview ? (
            <div className="mt-2.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 text-xs text-[var(--text-muted)]">
              Waiting for desktop backend connection.
            </div>
          ) : approvals.length === 0 ? (
            <div className="mt-2.5 flex items-start gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 text-xs text-[var(--text-secondary)]">
              <ShieldCheck className="h-4 w-4 shrink-0 text-[var(--success)] mt-0.5" />
              <span>No approval requests awaiting review.</span>
            </div>
          ) : (
            <div className="mt-2.5 space-y-2">
              {approvals.slice(0, 5).map((req) => (
                <div
                  key={req.id}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3"
                >
                  <p className="text-xs font-medium text-[var(--text-primary)]">{req.action}</p>
                  <p className="mt-0.5 text-[11px] text-[var(--text-secondary)] truncate">
                    {req.domain} · {req.resource}
                  </p>
                  <div className="mt-2.5 flex gap-1.5">
                    <button
                      type="button"
                      onClick={() => void decideApproval(req.id, "approve_once")}
                      className="flex-1 rounded-md bg-[var(--accent)] px-2 py-1 text-[11px] font-medium text-[var(--accent-ink)]"
                    >
                      Approve once
                    </button>
                    <button
                      type="button"
                      onClick={() => void decideApproval(req.id, "deny")}
                      className="flex-1 rounded-md border border-[var(--border-strong)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    >
                      Deny
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="border-t border-[var(--border-subtle)] pt-4">
          <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
            Runtime snapshot
          </p>
          <dl className="mt-2.5 space-y-2 text-xs">
            <div className="flex justify-between gap-2">
              <dt className="text-[var(--text-muted)]">Host OS</dt>
              <dd className="text-[var(--text-primary)] font-mono truncate">
                {platform ? `${platform.os} (${platform.arch})` : "browser"}
              </dd>
            </div>
            <div className="flex justify-between gap-2">
              <dt className="text-[var(--text-muted)]">Keychain</dt>
              <dd className="text-[var(--text-primary)] font-mono">
                {platform ? (platform.keychain_available ? "available" : "unavailable") : "—"}
              </dd>
            </div>
            <div className="flex justify-between gap-2">
              <dt className="text-[var(--text-muted)]">SQLite schema</dt>
              <dd className="text-[var(--text-primary)] font-mono">
                {overview ? `v${overview.db_status.schema_version}` : "disconnected"}
              </dd>
            </div>
            <div className="flex justify-between gap-2">
              <dt className="text-[var(--text-muted)]">Audit entries</dt>
              <dd className="text-[var(--text-primary)] font-mono tabular-nums">
                {overview ? overview.audit_entries : "—"}
              </dd>
            </div>
          </dl>
          <button
            type="button"
            onClick={() => {
              setActiveSettingsSection("advanced");
              setActiveNav("settings");
            }}
            className="mt-3 text-[11.5px] text-[var(--text-secondary)] underline underline-offset-4 hover:text-[var(--text-primary)]"
          >
            Inspect platform capabilities
          </button>
        </div>
      </div>
    </aside>
  );
}
