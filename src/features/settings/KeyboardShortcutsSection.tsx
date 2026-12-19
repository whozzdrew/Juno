import { useState } from "react";
import { normalizeShortcut, parseShortcut, SHORTCUT_ACTIONS } from "@/lib/shortcuts";
import { useAppStore } from "@/stores/appStore";

export function KeyboardShortcutsSection() {
  const saved = useAppStore((s) => s.settings.shortcuts.bindings);
  const [notice, setNotice] = useState<string | null>(null);
  const savedKey = JSON.stringify(saved);
  return (
    <KeyboardShortcutsEditor
      key={savedKey}
      saved={saved}
      notice={notice}
      setNotice={setNotice}
    />
  );
}

function KeyboardShortcutsEditor({
  saved,
  notice,
  setNotice,
}: {
  saved: Record<string, string>;
  notice: string | null;
  setNotice: (msg: string | null) => void;
}) {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const [bindings, setBindings] = useState<Record<string, string>>(() => ({ ...saved }));

  const orderedActions = SHORTCUT_ACTIONS.map((a) => a.id);
  const extraActions = Object.keys(bindings).filter((k) => !orderedActions.includes(k));
  const allActions = [...orderedActions, ...extraActions];
  const labelFor = (id: string) =>
    SHORTCUT_ACTIONS.find((a) => a.id === id)?.label ?? id.replaceAll("_", " ");

  const seen = new Map<string, string>();
  const conflicts = new Set<string>();
  const invalid = new Set<string>();

  for (const action of allActions) {
    const chord = bindings[action] ?? "";
    const trimmed = chord.trim();
    if (!trimmed) continue;
    if (!parseShortcut(trimmed)) {
      invalid.add(action);
      continue;
    }
    const canonical = normalizeShortcut(trimmed);
    if (!canonical) {
      invalid.add(action);
      continue;
    }
    const prev = seen.get(canonical);
    if (prev) {
      conflicts.add(action);
      conflicts.add(prev);
    } else {
      seen.set(canonical, action);
    }
  }

  const hasErrors = conflicts.size > 0 || invalid.size > 0;

  const save = async () => {
    if (invalid.size > 0) {
      setNotice("Fix invalid shortcut syntax before saving.");
      return;
    }
    if (conflicts.size > 0) {
      setNotice("Resolve conflicting shortcuts before saving.");
      return;
    }
    const ok = await updateSettings({ ...settings, shortcuts: { bindings } });
    setNotice(
      ok
        ? "Saved and applied in-app keymap."
        : (useAppStore.getState().toastError ?? "Failed to save shortcuts."),
    );
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Keyboard Shortcuts</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Live in-app keymap applied immediately with canonical conflict and syntax detection.
          System-wide global hotkeys (including macOS Fn push-to-talk) land in Phase 3.
        </p>
      </div>

      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
        <div className="divide-y divide-[var(--border-subtle)]">
          {allActions.map((action) => {
            const chord = bindings[action] ?? "";
            const bad = conflicts.has(action) || invalid.has(action);
            return (
              <div key={action} className="flex items-center justify-between gap-4 px-4 py-2.5">
                <span className="text-xs text-[var(--text-primary)]">{labelFor(action)}</span>
                <input
                  type="text"
                  data-shortcut-editor="true"
                  aria-label={`Shortcut for ${action}`}
                  aria-invalid={bad || undefined}
                  value={chord}
                  onChange={(e) => {
                    setNotice(null);
                    setBindings((prev) => ({ ...prev, [action]: e.target.value }));
                  }}
                  className={
                    bad
                      ? "w-40 rounded-md border border-[var(--danger)] bg-[var(--bg-app)] px-2.5 py-1 text-right font-mono text-xs text-[var(--danger)]"
                      : "w-40 rounded-md border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-right font-mono text-xs text-[var(--text-primary)]"
                  }
                />
              </div>
            );
          })}
        </div>
        <div className="flex items-center justify-between gap-3 border-t border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-4 py-2.5">
          <span className="text-[11px] text-[var(--text-muted)]">
            {invalid.size > 0
              ? "Invalid shortcut syntax."
              : conflicts.size > 0
                ? "Duplicate binding detected."
                : (notice ?? "Use Mod for Cmd on macOS (leave blank to unbind).")}
          </span>
          <button
            type="button"
            disabled={hasErrors}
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
