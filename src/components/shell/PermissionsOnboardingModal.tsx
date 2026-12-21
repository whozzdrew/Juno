import { useEffect, useState } from "react";
import { Check, Mic, Monitor, Shield, X } from "lucide-react";
import { JunoMark } from "@/components/ui/JunoMark";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";

const DISMISS_KEY = "juno.permissions_onboarding_dismissed.v1";

interface PermState {
  screenRecording: boolean;
  accessibility: boolean;
}

/**
 * One-click macOS startup permissions sheet so users don't have to hunt through
 * Settings 1x1 to grant Voice (Mic/Input Monitoring), Accessibility, and Screen Recording.
 */
export function PermissionsOnboardingModal() {
  const platform = useAppStore((s) => s.platform);
  const [open, setOpen] = useState(false);
  const [perms, setPerms] = useState<PermState>({ screenRecording: false, accessibility: false });
  const [requesting, setRequesting] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    if (!platform?.is_macos) return;
    if (window.localStorage.getItem(DISMISS_KEY) === "true") return;

    let cancelled = false;
    void ipc
      .getComputerPermissions()
      .then((res) => {
        if (cancelled) return;
        const sr = Boolean(res.screen_recording_granted);
        const ax = Boolean(res.accessibility_granted);
        setPerms({ screenRecording: sr, accessibility: ax });
        if (!sr || !ax) {
          setOpen(true);
        }
      })
      .catch(() => {
        /* ignore outside desktop runtime */
      });
    return () => {
      cancelled = true;
    };
  }, [platform]);

  if (!open) return null;

  const dismiss = () => {
    window.localStorage.setItem(DISMISS_KEY, "true");
    setOpen(false);
  };

  const handleGrantAll = async () => {
    setRequesting(true);
    setNote(null);
    try {
      await Promise.allSettled([
        ipc.requestMacosVoicePermissions(),
        ipc.requestAccessibilityPermission(),
        ipc.requestScreenRecordingPermission(),
      ]);
      const updated = await ipc.getComputerPermissions().catch(() => null);
      if (updated) {
        setPerms({
          screenRecording: Boolean(updated.screen_recording_granted),
          accessibility: Boolean(updated.accessibility_granted),
        });
      }
      setNote(
        "macOS permission prompts triggered. Toggle Juno on in System Settings → Privacy & Security if prompted.",
      );
    } catch (err) {
      setNote(toAppError(err).message);
    } finally {
      setRequesting(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Enable macOS Permissions"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/30 p-4 backdrop-blur-sm"
    >
      <div className="liquid-glass w-full max-w-md rounded-3xl border border-[var(--border-strong)] p-6 shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3">
            <JunoMark size="sm" variant="ghost" />
            <div>
              <h2 className="text-[15px] font-semibold text-[var(--text-primary)]">
                Quick macOS Setup
              </h2>
              <p className="text-xs text-[var(--text-secondary)]">
                Grant permissions once so voice and computer control work seamlessly.
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={dismiss}
            aria-label="Close permissions setup"
            className="rounded-full p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <ul className="mt-5 space-y-2.5 text-xs">
          <li className="flex items-center justify-between rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5">
            <span className="flex items-center gap-2.5">
              <Mic className="h-4 w-4 text-[var(--text-secondary)]" />
              <span>Microphone &amp; Input Monitoring (Fn Voice)</span>
            </span>
            <span className="text-[11px] text-[var(--text-muted)]">Prompted</span>
          </li>
          <li className="flex items-center justify-between rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5">
            <span className="flex items-center gap-2.5">
              <Shield className="h-4 w-4 text-[var(--text-secondary)]" />
              <span>Accessibility</span>
            </span>
            {perms.accessibility ? (
              <span className="inline-flex items-center gap-1 text-[11px] text-[var(--success)]">
                <Check className="h-3.5 w-3.5" /> Granted
              </span>
            ) : (
              <span className="text-[11px] text-[var(--text-muted)]">Needed</span>
            )}
          </li>
          <li className="flex items-center justify-between rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5">
            <span className="flex items-center gap-2.5">
              <Monitor className="h-4 w-4 text-[var(--text-secondary)]" />
              <span>Screen Recording</span>
            </span>
            {perms.screenRecording ? (
              <span className="inline-flex items-center gap-1 text-[11px] text-[var(--success)]">
                <Check className="h-3.5 w-3.5" /> Granted
              </span>
            ) : (
              <span className="text-[11px] text-[var(--text-muted)]">Needed</span>
            )}
          </li>
        </ul>

        {note && <p className="mt-3 text-[11.5px] text-[var(--text-secondary)]">{note}</p>}

        <div className="mt-5 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={dismiss}
            className="rounded-full px-4 py-2 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            Not now
          </button>
          <button
            type="button"
            disabled={requesting}
            onClick={() => void handleGrantAll()}
            className="rounded-full bg-[var(--accent)] px-4 py-2 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90 disabled:opacity-50"
          >
            {requesting ? "Requesting…" : "Grant All Permissions"}
          </button>
        </div>
      </div>
    </div>
  );
}
