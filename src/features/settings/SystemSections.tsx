import { useCallback, useEffect, useState } from "react";
import { Archive, Download, HardDrive, RefreshCw } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { downloadTextFile, formatBytes, formatTimestamp } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import { ToggleRow } from "@/features/settings/GeneralAppearanceSections";
import type { AppError, BackupInfo, LogLevel, StorageStats } from "@/types/ipc";

export function NotificationsSection() {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const n = settings.notifications;

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Notifications</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Control Juno&apos;s persistent inbox alerts, OS alerts, and quiet hours.
        </p>
      </div>

      <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
        <ToggleRow
          label="In-app notification inbox"
          description="Record approvals, recovery notices, and background alerts inside Juno."
          checked={n.in_app_enabled}
          onChange={(next) =>
            void updateSettings({ ...settings, notifications: { ...n, in_app_enabled: next } })
          }
        />
        <ToggleRow
          label="Native macOS notifications"
          description="Send system notifications when authorized in macOS System Settings."
          checked={n.native_enabled}
          onChange={(next) =>
            void updateSettings({ ...settings, notifications: { ...n, native_enabled: next } })
          }
        />
        <ToggleRow
          label="Alert sound"
          description="Play a subtle sound on incoming approval requests."
          checked={n.sound_enabled}
          onChange={(next) =>
            void updateSettings({ ...settings, notifications: { ...n, sound_enabled: next } })
          }
        />
        <ToggleRow
          label="Quiet hours"
          description="Suppress non-urgent sound/banner alerts during scheduled hours."
          checked={n.quiet_hours_enabled}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              notifications: { ...n, quiet_hours_enabled: next },
            })
          }
        />
        <div className="flex flex-wrap gap-4 py-4">
          <label className="text-xs text-[var(--text-secondary)]">
            Start
            <input
              type="time"
              value={n.quiet_hours_start}
              onChange={(e) =>
                void updateSettings({
                  ...settings,
                  notifications: { ...n, quiet_hours_start: e.target.value },
                })
              }
              className="mt-1 block rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            End
            <input
              type="time"
              value={n.quiet_hours_end}
              onChange={(e) =>
                void updateSettings({
                  ...settings,
                  notifications: { ...n, quiet_hours_end: e.target.value },
                })
              }
              className="mt-1 block rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
            />
          </label>
        </div>
      </div>
    </div>
  );
}

export function PrivacySection() {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const p = settings.privacy;

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Privacy</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Juno is local-first. Secrets stay exclusively in OS credential storage and are never
          written to SQLite, logs, or exports.
        </p>
      </div>

      <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
        <ToggleRow
          label="Local-only posture"
          description="Keep data on-device by default. External network calls require explicitly configured providers or integrations."
          checked={p.local_only_mode}
          onChange={(next) =>
            void updateSettings({ ...settings, privacy: { ...p, local_only_mode: next } })
          }
        />
        <ToggleRow
          label="Redact secrets in logs & audit trail"
          description="Scrubs API keys (sk-..., ghp_..., xox..., Bearer) and registered runtime secrets before persisting."
          checked={p.redact_logs}
          onChange={(next) =>
            void updateSettings({ ...settings, privacy: { ...p, redact_logs: next } })
          }
        />
        <ToggleRow
          label="Include system diagnostics in JSON export"
          description="Include OS version, schema version, and storage stats when exporting settings/diagnostics (zero secrets)."
          checked={p.include_diagnostics_in_export}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              privacy: { ...p, include_diagnostics_in_export: next },
            })
          }
        />
      </div>
    </div>
  );
}

export function KeyboardShortcutsSection() {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const [bindings, setBindings] = useState<Record<string, string>>(settings.shortcuts.bindings);
  const [notice, setNotice] = useState<string | null>(null);

  const entries = Object.entries(bindings);

  // Live conflict detection before saving.
  const seen = new Map<string, string>();
  const conflicts = new Set<string>();
  for (const [action, chord] of entries) {
    const key = chord.trim().toLowerCase();
    if (!key) continue;
    const prev = seen.get(key);
    if (prev) {
      conflicts.add(action);
      conflicts.add(prev);
    } else {
      seen.set(key, action);
    }
  }

  const save = async () => {
    if (conflicts.size > 0) {
      setNotice("Resolve conflicting shortcuts before saving.");
      return;
    }
    const ok = await updateSettings({ ...settings, shortcuts: { bindings } });
    setNotice(ok ? "Saved keymap to SQLite." : "Could not persist outside desktop runtime.");
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Keyboard Shortcuts</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          In-app keymap with conflict detection. System-wide global hotkeys (including macOS Fn
          push-to-talk) land in Phase 3.
        </p>
      </div>

      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
        <div className="divide-y divide-[var(--border-subtle)]">
          {entries.map(([action, chord]) => (
            <div key={action} className="flex items-center justify-between gap-4 px-4 py-2.5">
              <span className="text-xs text-[var(--text-primary)]">
                {action.replaceAll("_", " ")}
              </span>
              <input
                type="text"
                aria-label={`Shortcut for ${action}`}
                value={chord}
                onChange={(e) => setBindings((prev) => ({ ...prev, [action]: e.target.value }))}
                className={
                  conflicts.has(action)
                    ? "w-36 rounded-md border border-[var(--danger)] bg-[var(--bg-app)] px-2.5 py-1 text-right font-mono text-xs text-[var(--danger)]"
                    : "w-36 rounded-md border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-right font-mono text-xs text-[var(--text-primary)]"
                }
              />
            </div>
          ))}
        </div>
        <div className="flex items-center justify-between border-t border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-4 py-2.5">
          <span className="text-[11px] text-[var(--text-muted)]">
            {conflicts.size > 0
              ? "Duplicate binding detected."
              : (notice ?? "Use Mod for Cmd on macOS.")}
          </span>
          <button
            type="button"
            disabled={conflicts.size > 0}
            onClick={() => void save()}
            className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-40"
          >
            Save shortcuts
          </button>
        </div>
      </div>
    </div>
  );
}

export function StorageSection() {
  const [stats, setStats] = useState<StorageStats | null>(null);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [s, b] = await Promise.all([ipc.getStorageStats(), ipc.listBackups()]);
      setStats(s);
      setBackups(b);
    } catch (err) {
      setError(toAppError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    Promise.all([ipc.getStorageStats(), ipc.listBackups()])
      .then(([s, b]) => {
        if (!cancelled) {
          setStats(s);
          setBackups(b);
          setError(null);
        }
      })
      .catch((err) => {
        if (!cancelled) setError(toAppError(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const handleBackup = async () => {
    try {
      const info = await ipc.createBackup();
      setStatus(`Backup created: ${info.filename} (${formatBytes(info.size_bytes)})`);
      await load();
    } catch (err) {
      setError(toAppError(err));
    }
  };

  const handleVacuum = async () => {
    try {
      await ipc.vacuumDb();
      setStatus("SQLite VACUUM completed.");
      await load();
    } catch (err) {
      setError(toAppError(err));
    }
  };

  const handleExportSettings = async () => {
    try {
      const json = await ipc.exportSettingsJson();
      downloadTextFile("juno-settings.json", json);
      setStatus("Exported non-secret settings JSON.");
    } catch (err) {
      setError(toAppError(err));
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">Storage</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Real managed <span className="font-mono">$APP_DATA</span> disk usage, SQLite backups,
            and non-secret exports.
          </p>
        </div>
        <button
          type="button"
          onClick={() => void load()}
          aria-label="Refresh storage stats"
          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1.5 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
        >
          <RefreshCw className="h-3.5 w-3.5" />
        </button>
      </div>

      <AsyncView
        state={loading ? "loading" : error ? "error" : "ready"}
        error={error}
        onRetry={() => void load()}
      >
        {stats && (
          <div className="space-y-5">
            <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <div className="flex items-center justify-between gap-2">
                <span className="flex items-center gap-2 text-xs font-medium text-[var(--text-primary)]">
                  <HardDrive className="h-4 w-4 text-[var(--text-muted)]" />
                  Total usage
                </span>
                <span className="font-mono text-sm font-semibold tabular-nums text-[var(--text-primary)]">
                  {formatBytes(stats.total_bytes)}
                </span>
              </div>
              <p className="mt-1 font-mono text-[10.5px] text-[var(--text-muted)] break-all">
                {stats.app_data_root}
              </p>

              <div className="mt-4 divide-y divide-[var(--border-subtle)]">
                <div className="flex justify-between py-1.5 text-xs">
                  <span className="text-[var(--text-secondary)] font-mono">juno.db (+ WAL/SHM)</span>
                  <span className="font-mono tabular-nums">{formatBytes(stats.db_bytes)}</span>
                </div>
                {stats.directories.map((dir) => (
                  <div key={dir.name} className="flex justify-between py-1.5 text-xs">
                    <span className="text-[var(--text-secondary)] font-mono">
                      {dir.name}/{" "}
                      <span className="text-[var(--text-muted)]">({dir.file_count} files)</span>
                    </span>
                    <span className="font-mono tabular-nums">{formatBytes(dir.size_bytes)}</span>
                  </div>
                ))}
              </div>
            </div>

            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => void handleBackup()}
                className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
              >
                <Archive className="h-3.5 w-3.5" />
                Create backup (VACUUM INTO)
              </button>
              <button
                type="button"
                onClick={() => void handleVacuum()}
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
              >
                Vacuum database
              </button>
              <button
                type="button"
                onClick={() => void handleExportSettings()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
              >
                <Download className="h-3.5 w-3.5" />
                Export settings JSON
              </button>
            </div>
            {status && <p className="text-xs text-[var(--text-secondary)]">{status}</p>}

            <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
              <div className="border-b border-[var(--border-subtle)] px-4 py-2.5 text-xs font-medium text-[var(--text-primary)]">
                Backups ({backups.length})
              </div>
              {backups.length === 0 ? (
                <p className="px-4 py-5 text-xs text-[var(--text-muted)]">
                  No backups created yet. Pre-migration backups run automatically on schema
                  upgrades.
                </p>
              ) : (
                <ul className="divide-y divide-[var(--border-subtle)]">
                  {backups.map((b) => (
                    <li
                      key={b.path}
                      className="flex items-center justify-between gap-3 px-4 py-2 text-xs"
                    >
                      <span className="font-mono text-[var(--text-primary)] truncate">
                        {b.filename}
                      </span>
                      <span className="text-[11px] text-[var(--text-muted)] shrink-0 tabular-nums">
                        {formatBytes(b.size_bytes)} · {formatTimestamp(b.created_at)}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </div>
        )}
      </AsyncView>
    </div>
  );
}

export function AdvancedSection() {
  const settings = useAppStore((s) => s.settings);
  const overview = useAppStore((s) => s.overview);
  const platform = useAppStore((s) => s.platform);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const [diagStatus, setDiagStatus] = useState<string | null>(null);

  const exportDiag = async () => {
    try {
      const json = await ipc.exportDiagnosticsJson();
      downloadTextFile("juno-diagnostics.json", json);
      setDiagStatus("Exported sanitized diagnostics bundle (no secrets).");
    } catch (err) {
      setDiagStatus(toAppError(err).message);
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Advanced</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Logging level, SQLite health, and honest OS / macOS TCC capability checks.
        </p>
      </div>

      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 flex items-center justify-between gap-4">
        <div>
          <p className="text-[13px] font-medium text-[var(--text-primary)]">Log level</p>
          <p className="text-xs text-[var(--text-secondary)]">
            Controls verbosity written to rotating redacted log files.
          </p>
        </div>
        <select
          aria-label="Log level"
          value={settings.advanced.log_level}
          onChange={(e) =>
            void updateSettings({
              ...settings,
              advanced: { log_level: e.target.value as LogLevel },
            })
          }
          className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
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

      <div className="flex items-center gap-3">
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
