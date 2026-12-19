import { ToggleRow } from "@/features/settings/GeneralAppearanceSections";
import { useAppStore } from "@/stores/appStore";

const HHMM_RE = /^([01]\d|2[0-3]):[0-5]\d$/;

export function NotificationsSection() {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const n = settings.notifications;

  const updateQuietTime = (field: "quiet_hours_start" | "quiet_hours_end", value: string) => {
    // Ignore empty/incomplete intermediate edits from native time inputs so validation errors don't flash mid-edit.
    if (!HHMM_RE.test(value)) return;
    void updateSettings({
      ...settings,
      notifications: { ...n, [field]: value },
    });
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Notifications</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Control Juno&apos;s persistent inbox alerts, OS notification dispatch, default alert
          sound, and local-clock quiet hours.
        </p>
      </div>

      <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
        <ToggleRow
          label="In-app notification inbox"
          description="Persist recovery notices, approvals, and background alerts inside Juno's Notification Center."
          checked={n.in_app_enabled}
          onChange={(next) =>
            void updateSettings({ ...settings, notifications: { ...n, in_app_enabled: next } })
          }
        />
        <ToggleRow
          label="Native macOS notifications"
          description="Dispatch desktop alerts via the OS notification plugin. macOS authorization and presentation are controlled in System Settings → Notifications → Juno (requires a bundled .app)."
          checked={n.native_enabled}
          onChange={(next) =>
            void updateSettings({ ...settings, notifications: { ...n, native_enabled: next } })
          }
        />
        <ToggleRow
          label="Alert sound"
          description="Requests the OS default sound on native notifications (requires Native notifications enabled; muted during quiet hours). Custom in-app approval chimes land in Phase 3."
          checked={n.sound_enabled}
          disabled={!n.native_enabled}
          onChange={(next) =>
            void updateSettings({ ...settings, notifications: { ...n, sound_enabled: next } })
          }
        />
        <ToggleRow
          label="Quiet hours"
          description="Suppress non-urgent native banners and mute sounds during scheduled local-clock hours. Error and action alerts still show muted."
          checked={n.quiet_hours_enabled}
          disabled={!n.native_enabled}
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
              disabled={!n.native_enabled || !n.quiet_hours_enabled}
              onChange={(e) => updateQuietTime("quiet_hours_start", e.target.value)}
              className="mt-1 block rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)] disabled:opacity-50"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            End
            <input
              type="time"
              value={n.quiet_hours_end}
              disabled={!n.native_enabled || !n.quiet_hours_enabled}
              onChange={(e) => updateQuietTime("quiet_hours_end", e.target.value)}
              className="mt-1 block rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)] disabled:opacity-50"
            />
          </label>
        </div>
      </div>

      <p className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 text-[11px] leading-relaxed text-[var(--text-muted)]">
        Platform note: On desktop, Tauri&apos;s notification plugin always reports permission as
        granted without querying macOS and dispatches asynchronously via legacy{" "}
        <span className="font-mono">NSUserNotificationCenter</span>. Verify real banner and sound
        delivery in macOS System Settings → Notifications → Juno.
      </p>
    </div>
  );
}
