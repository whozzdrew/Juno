import { useEffect, useState } from "react";
import { Download } from "lucide-react";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type { LogLevel, LogStatus } from "@/types/ipc";

export function AdvancedSection() {
  const settings = useAppStore((s) => s.settings);
  const overview = useAppStore((s) => s.overview);
  const platform = useAppStore((s) => s.platform);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const [diagStatus, setDiagStatus] = useState<string | null>(null);
  const [logStatus, setLogStatus] = useState<LogStatus | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .getLogStatus()
      .then((status) => {
        if (!cancelled) setLogStatus(status);
      })
      .catch(() => {
        if (!cancelled) setLogStatus(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const handleLogLevelChange = async (nextLevel: LogLevel) => {
    const ok = await updateSettings({
      ...settings,
      advanced: { log_level: nextLevel },
    });
    if (ok) {
      ipc
        .getLogStatus()
        .then(setLogStatus)
        .catch(() => undefined);
    }
  };

  const exportDiag = async () => {
    try {
      const savedPath = await ipc.saveExportFile("diagnostics");
      if (savedPath === null) {
        setDiagStatus("Export cancelled.");
      } else if (settings.privacy.include_diagnostics_in_export) {
        setDiagStatus(`Exported sanitized diagnostics bundle (no secrets) to ${savedPath}`);
      } else {
        setDiagStatus(
          `Exported metadata and settings only (diagnostics omitted per Privacy setting) to ${savedPath}`,
        );
      }
    } catch (err) {
      setDiagStatus(toAppError(err).message);
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Advanced</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Dynamic logging level, SQLite health, and honest OS / macOS TCC capability checks.
        </p>
      </div>

      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 flex items-start justify-between gap-4">
        <div>
          <p className="text-[13px] font-medium text-[var(--text-primary)]">Log level</p>
          <p className="text-xs text-[var(--text-secondary)]">
            Controls verbosity written to rotating redacted log files immediately and across
            restarts. If the <span className="font-mono">RUST_LOG</span> environment variable is
            set at launch, it takes precedence over this setting.
          </p>
          {logStatus?.env_override && (
            <p className="mt-1.5 text-[11px] font-medium text-[var(--accent-warm)]">
              Overridden by RUST_LOG environment variable for this process ({logStatus.active_level}
              ).
            </p>
          )}
        </div>
        <select
          aria-label="Log level"
          value={settings.advanced.log_level}
          onChange={(e) => void handleLogLevelChange(e.target.value as LogLevel)}
          className="shrink-0 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
        >
          <option value="error">Error</option>
          <option value="warn">Warn</option>
          <option value="info">Info</option>
          <option value="debug">Debug</option>
        </select>
      </div>

      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2 text-xs">
        <p className="font-medium text-[var(--text-primary)]">Database</p>
        <dl className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
          <div>
            <dt className="text-[var(--text-muted)]">Schema version</dt>
            <dd className="font-mono">{overview ? `v${overview.db_status.schema_version}` : "—"}</dd>
          </div>
          <div>
            <dt className="text-[var(--text-muted)]">Integrity check</dt>
            <dd className="font-mono">
              {overview ? (overview.db_status.integrity_ok ? "ok" : "error") : "—"}
            </dd>
          </div>
          <div className="sm:col-span-2">
            <dt className="text-[var(--text-muted)]">Path</dt>
            <dd className="font-mono break-all text-[var(--text-secondary)]">
              {overview?.db_status.path ?? "Not connected"}
            </dd>
          </div>
        </dl>
      </div>

      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
        <div className="border-b border-[var(--border-subtle)] px-4 py-3">
          <p className="text-xs font-medium text-[var(--text-primary)]">
            Platform capabilities ({platform ? platform.os_version : "browser preview"})
          </p>
          {platform && !platform.is_macos && (
            <p className="mt-1 text-[11px] text-[var(--accent-warm)]">
              Juno targets macOS only. Native macOS capabilities are honestly marked unsupported on
              this {platform.os} host.
            </p>
          )}
        </div>
        {platform ? (
          <ul className="divide-y divide-[var(--border-subtle)]">
            {platform.capabilities.map((cap) => (
              <li key={cap.key} className="px-4 py-3 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="font-medium text-[var(--text-primary)]">{cap.label}</span>
                  <span className="flex items-center gap-2 font-mono text-[10.5px]">
                    <span className="text-[var(--text-muted)]">P{cap.implemented_in_phase}</span>
                    <span className="rounded border border-[var(--border-strong)] px-1.5 py-0.5 text-[var(--text-secondary)]">
                      {cap.status}
                    </span>
                  </span>
                </div>
                <p className="mt-1 text-[11px] text-[var(--text-secondary)]">{cap.note}</p>
              </li>
            ))}
          </ul>
        ) : (
          <p className="px-4 py-5 text-xs text-[var(--text-muted)]">
            Launch the Tauri desktop binary to inspect live OS and macOS TCC capabilities.
          </p>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <button
          type="button"
          onClick={() => void exportDiag()}
          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
        >
          <Download className="h-3.5 w-3.5" />
          Export sanitized diagnostics
        </button>
        {diagStatus && <span className="text-xs text-[var(--text-muted)]">{diagStatus}</span>}
      </div>
    </div>
  );
}
