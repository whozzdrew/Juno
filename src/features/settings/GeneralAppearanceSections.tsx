import { useState } from "react";
import { enable as enableAutostart, disable as disableAutostart } from "@tauri-apps/plugin-autostart";
import { isTauriRuntime, cn } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import type { ThemeMode } from "@/types/ipc";

export function ToggleRow({
  label,
  description,
  checked,
  disabled = false,
  onChange,
}: {
  label: string;
  description: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <div className="flex items-start justify-between gap-6 py-3.5">
      <div>
        <p className="text-[13px] font-medium text-[var(--text-primary)]">{label}</p>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">{description}</p>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          "relative mt-0.5 inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors disabled:opacity-50",
          checked
            ? "border-[var(--accent)] bg-[var(--accent)]"
            : "border-[var(--border-strong)] bg-[var(--bg-elevated)]",
        )}
      >
        <span
          className={cn(
            "inline-block h-3.5 w-3.5 rounded-full transition-transform",
            checked
              ? "translate-x-[18px] bg-[var(--accent-ink)]"
              : "translate-x-[2px] bg-[var(--text-secondary)]",
          )}
        />
      </button>
    </div>
  );
}

export function GeneralSection() {
  const settings = useAppStore((s) => s.settings);
  const platform = useAppStore((s) => s.platform);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const [nameDraft, setNameDraft] = useState(settings.general.display_name);
  const [status, setStatus] = useState<string | null>(null);

  const isMac = platform?.is_macos ?? false;

  const saveName = async () => {
    const trimmed = nameDraft.trim();
    if (!trimmed) {
      setStatus("Display name cannot be empty.");
      return;
    }
    const ok = await updateSettings({
      ...settings,
      general: { ...settings.general, display_name: trimmed },
    });
    setStatus(ok ? "Saved to SQLite." : "Unable to persist outside the desktop runtime.");
  };

  const toggleLoginItem = async (next: boolean) => {
    if (isTauriRuntime() && isMac) {
      try {
        if (next) await enableAutostart();
        else await disableAutostart();
      } catch (err) {
        setStatus(
          err instanceof Error
            ? `macOS Login Item error: ${err.message}`
            : "Could not update macOS Login Item.",
        );
        return;
      }
    }
    const ok = await updateSettings({
      ...settings,
      general: { ...settings.general, launch_at_login: next },
    });
    setStatus(
      ok
        ? isMac
          ? "Updated Login Item preference."
          : "Saved preference (OS Login Items require macOS)."
        : null,
    );
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">General</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Persisted profile and desktop lifecycle preferences.
        </p>
      </div>

      <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
        <div className="py-4">
          <label
            htmlFor="display-name-input"
            className="block text-[13px] font-medium text-[var(--text-primary)]"
          >
            Display name
          </label>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Used for personalized greetings on the Home command center.
          </p>
          <div className="mt-3 flex gap-2 max-w-sm">
            <input
              id="display-name-input"
              type="text"
              maxLength={64}
              value={nameDraft}
              onChange={(e) => setNameDraft(e.target.value)}
              className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-3 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:ring-1 focus:ring-[var(--ring)]"
            />
            <button
              type="button"
              onClick={() => void saveName()}
              className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
            >
              Save
            </button>
          </div>
          {status && <p className="mt-2 text-[11px] text-[var(--text-muted)]">{status}</p>}
        </div>

        <ToggleRow
          label="Launch at login"
          description={
            isMac
              ? "Registers Juno as a macOS SMAppService Login Item (also controllable in System Settings)."
              : "Stored preference only — native Login Items activate on macOS."
          }
          checked={settings.general.launch_at_login}
          onChange={(next) => void toggleLoginItem(next)}
        />

        <ToggleRow
          label="Hide to menu bar on close"
          description="Closing the main window keeps Juno running quietly in the menu bar tray."
          checked={settings.general.hide_to_tray_on_close}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              general: { ...settings.general, hide_to_tray_on_close: next },
            })
          }
        />
      </div>
    </div>
  );
}

export function AppearanceSection() {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);

  const themes: { id: ThemeMode; label: string; desc: string }[] = [
    { id: "dark", label: "Dark", desc: "Matte obsidian canvas" },
    { id: "light", label: "Light", desc: "Warm alabaster paper" },
    { id: "system", label: "System", desc: "Follow macOS appearance" },
  ];

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Appearance</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Calm, low-glare dark and light themes inspired by Juno&apos;s matte mascot identity.
        </p>
      </div>

      <div className="grid gap-3 sm:grid-cols-3">
        {themes.map((t) => {
          const active = settings.appearance.theme === t.id;
          return (
            <button
              key={t.id}
              type="button"
              aria-pressed={active}
              onClick={() =>
                void updateSettings({
                  ...settings,
                  appearance: { ...settings.appearance, theme: t.id },
                })
              }
              className={cn(
                "rounded-xl border p-4 text-left transition-colors",
                active
                  ? "border-[var(--accent)] bg-[var(--bg-elevated)]"
                  : "border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:border-[var(--border-strong)]",
              )}
            >
              <div
                className={cn(
                  "mb-3 h-10 w-full rounded-lg border",
                  t.id === "dark" && "border-[#2a2a2e] bg-[#0c0c0d]",
                  t.id === "light" && "border-[#dcd7cb] bg-[#f7f6f2]",
                  t.id === "system" &&
                    "border-[var(--border-strong)] bg-[linear-gradient(120deg,#0c0c0d_50%,#f7f6f2_50%)]",
                )}
              />
              <p className="text-xs font-medium text-[var(--text-primary)]">{t.label}</p>
              <p className="mt-0.5 text-[11px] text-[var(--text-muted)]">{t.desc}</p>
            </button>
          );
        })}
      </div>

      <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
        <ToggleRow
          label="Compact sidebar"
          description="Reduce vertical spacing between navigation items."
          checked={settings.appearance.compact_sidebar}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              appearance: { ...settings.appearance, compact_sidebar: next },
            })
          }
        />
        <ToggleRow
          label="Collapse sidebar"
          description="Show icons only along the left rail."
          checked={settings.appearance.sidebar_collapsed}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              appearance: { ...settings.appearance, sidebar_collapsed: next },
            })
          }
        />
        <ToggleRow
          label="Reduced motion"
          description="Disable spring and transition animations in addition to OS reduced-motion."
          checked={settings.appearance.reduced_motion}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              appearance: { ...settings.appearance, reduced_motion: next },
            })
          }
        />
      </div>
    </div>
  );
}
