import { useEffect, useState } from "react";
import { Monitor } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ToggleRow } from "@/features/settings/GeneralAppearanceSections";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type { AppError, ComputerSettings } from "@/types/ipc";

export function ComputerControlSection() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const [settings, setSettings] = useState<ComputerSettings | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .getComputerSettings()
      .then((s) => {
        if (!cancelled) {
          setSettings(s);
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

  const persist = async (next: ComputerSettings) => {
    setSettings(next);
    setStatus(null);
    try {
      const saved = await ipc.saveComputerSettings(next);
      setSettings(saved);
      setStatus("Computer Control settings saved.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">Computer Control</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            AI cursor overlay, post-action screenshot verification, approval gates, and panic
            takeover settings.
          </p>
        </div>
        <button
          type="button"
          onClick={() => setActiveNav("computer")}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
        >
          <Monitor className="h-3.5 w-3.5" />
          Open Computer Control
        </button>
      </div>

      {status && (
        <p
          role="status"
          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]"
        >
          {status}
        </p>
      )}

      <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
        {settings && (
          <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
            <ToggleRow
              label="Show click-through AI Cursor overlay"
              description="Displays a transparent, always-on-top indicator over real desktop coordinates during active sessions."
              checked={settings.ai_cursor_enabled}
              onChange={(next) => void persist({ ...settings, ai_cursor_enabled: next })}
            />
            <ToggleRow
              label="Verify actions with post-action screenshot"
              description="Captures a verification frame after mouse/keyboard actions when Screen Recording is granted."
              checked={settings.verify_actions_with_screenshot}
              onChange={(next) =>
                void persist({ ...settings, verify_actions_with_screenshot: next })
              }
            />
            <ToggleRow
              label="Require approval before synthetic mouse/keyboard input"
              description="Queues mutating desktop input into Settings → Security unless an explicit Computer permission rule allows it."
              checked={settings.require_approval_for_input}
              onChange={(next) =>
                void persist({ ...settings, require_approval_for_input: next })
              }
            />
          </div>
        )}
      </AsyncView>
    </div>
  );
}
