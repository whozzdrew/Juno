import { useCallback, useEffect, useState } from "react";
import { Archive, Download, HardDrive, RefreshCw, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { formatBytes, formatTimestamp } from "@/lib/utils";
import type { AppError, BackupInfo, StorageStats } from "@/types/ipc";

export function StorageSection() {
  const [stats, setStats] = useState<StorageStats | null>(null);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [wipeConfirm, setWipeConfirm] = useState("");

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
    setActionError(null);
    try {
      const info = await ipc.createBackup();
      setStatus(`Backup created: ${info.filename} (${formatBytes(info.size_bytes)})`);
      await load();
    } catch (err) {
      setActionError(toAppError(err).message);
    }
  };

  const handleVacuum = async () => {
    setActionError(null);
    try {
      await ipc.vacuumDb();
      setStatus("SQLite VACUUM completed.");
      await load();
    } catch (err) {
      setActionError(toAppError(err).message);
    }
  };

  const handleExportSettings = async () => {
    setActionError(null);
    setStatus(null);
    try {
      const savedPath = await ipc.saveExportFile("settings");
      if (savedPath === null) {
        setStatus("Export cancelled.");
      } else {
        setStatus(`Exported settings JSON (no diagnostics or secrets) to ${savedPath}`);
      }
    } catch (err) {
      setActionError(toAppError(err).message);
    }
  };

  const handleExportAllData = async () => {
    setActionError(null);
    setStatus(null);
    try {
      const json = await ipc.exportAllUserData();
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(json);
        setStatus(
          `Copied full sanitized user data export (${formatBytes(json.length)}, zero secrets) to clipboard.`,
        );
      } else {
        setStatus(`Generated full sanitized user data export (${formatBytes(json.length)}).`);
      }
    } catch (err) {
      setActionError(toAppError(err).message);
    }
  };

  const handleWipeAllData = async () => {
    setActionError(null);
    setStatus(null);
    try {
      const deleted = await ipc.wipeAllUserData(wipeConfirm);
      setWipeConfirm("");
      setStatus(`Wiped ${deleted} rows across user tables and cleared managed artifact folders.`);
      await load();
    } catch (err) {
      setActionError(toAppError(err).message);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">Storage</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Real managed <span className="font-mono">$APP_DATA</span> disk usage, SQLite backups,
            and native settings-only JSON exports.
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
              <button
                type="button"
                onClick={() => void handleExportAllData()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
              >
                <Download className="h-3.5 w-3.5" />
                Export all user data (JSON)
              </button>
            </div>
            {actionError && (
              <p role="alert" className="text-xs text-[var(--danger)]">
                {actionError}
              </p>
            )}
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

            <div className="rounded-xl border border-[var(--danger)]/40 bg-[var(--bg-surface)] p-4 space-y-2.5">
              <div className="flex items-center gap-2 text-xs font-medium text-[var(--danger)]">
                <Trash2 className="h-3.5 w-3.5" />
                Danger zone: Wipe all local user data
              </div>
              <p className="text-[11px] text-[var(--text-secondary)]">
                Permanently deletes conversations, memories, projects, tasks, notes, workflows, and
                managed attachments/artifacts. Keychain secrets and built-in agent templates are
                preserved. Type <span className="font-mono font-semibold">WIPE JUNO DATA</span> to
                confirm.
              </p>
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  value={wipeConfirm}
                  onChange={(e) => setWipeConfirm(e.target.value)}
                  placeholder="WIPE JUNO DATA"
                  aria-label="Confirm data wipe phrase"
                  className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
                />
                <button
                  type="button"
                  disabled={wipeConfirm.trim() !== "WIPE JUNO DATA"}
                  onClick={() => void handleWipeAllData()}
                  className="rounded-lg bg-[var(--danger)] px-3 py-1.5 text-xs font-medium text-white disabled:opacity-40"
                >
                  Wipe user data
                </button>
              </div>
            </div>
          </div>
        )}
      </AsyncView>
    </div>
  );
}
