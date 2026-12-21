import { useEffect, useState } from "react";
import { Camera, Hand, Monitor, Pause, Play, ShieldAlert, Square } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  CaptureResult,
  ComputerActionRecord,
  ComputerPermissionsStatus,
  ComputerSessionRecord,
  DisplayInfo,
} from "@/types/ipc";

export function ComputerView() {
  const [perms, setPerms] = useState<ComputerPermissionsStatus | null>(null);
  const [displays, setDisplays] = useState<DisplayInfo[]>([]);
  const [selectedDisplay, setSelectedDisplay] = useState<string>("");
  const [sessions, setSessions] = useState<ComputerSessionRecord[]>([]);
  const [activeSession, setActiveSession] = useState<ComputerSessionRecord | null>(null);
  const [actions, setActions] = useState<ComputerActionRecord[]>([]);
  const [capture, setCapture] = useState<CaptureResult | null>(null);
  const [objective, setObjective] = useState("");
  const [actionType, setActionType] = useState("click");
  const [targetApp, setTargetApp] = useState("");
  const [coordX, setCoordX] = useState("400");
  const [coordY, setCoordY] = useState("300");
  const [actionText, setActionText] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    Promise.all([ipc.getComputerPermissions(), ipc.listComputerSessions(20)])
      .then(([p, sess]) => {
        if (cancelled) return;
        setPerms(p);
        setSessions(sess);
        if (sess[0]) {
          setActiveSession(sess[0]);
          void ipc.listComputerActions(sess[0].id).then((a) => {
            if (!cancelled) setActions(a);
          });
        }
        if (p.platform_supported) {
          void ipc
            .listComputerDisplays()
            .then((d) => {
              if (!cancelled) {
                setDisplays(d);
                if (d[0]) setSelectedDisplay(d[0].id);
              }
            })
            .catch(() => undefined);
        }
        setError(null);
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

  const handleStartSession = async () => {
    if (!objective.trim()) return;
    setStatus(null);
    try {
      const s = await ipc.startComputerSession(
        objective.trim(),
        selectedDisplay || null,
      );
      setActiveSession(s);
      setSessions((prev) => [s, ...prev]);
      setActions([]);
      setObjective("");
      setStatus("Computer control session started.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleSessionStatus = async (next: string) => {
    if (!activeSession) return;
    try {
      const updated = await ipc.updateComputerSessionStatus(activeSession.id, next);
      setActiveSession(updated);
      setSessions((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
      setStatus(`Session ${next}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleCapture = async () => {
    setStatus(null);
    try {
      const res = await ipc.captureComputerScreen(selectedDisplay || null);
      setCapture(res);
      setStatus(`Captured ${res.width}×${res.height} PNG.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleExecuteAction = async () => {
    if (!activeSession) return;
    setStatus(null);
    try {
      const rec = await ipc.executeComputerAction({
        session_id: activeSession.id,
        action_type: actionType,
        target_app: targetApp.trim() || null,
        target_label: `${actionType}${targetApp ? ` (${targetApp})` : ""}`,
        x: Number.isFinite(Number(coordX)) ? Number(coordX) : null,
        y: Number.isFinite(Number(coordY)) ? Number(coordY) : null,
        x2: null,
        y2: null,
        text: actionText || null,
        hotkey: actionType === "press_hotkey" ? actionText || null : null,
        sensitive: null,
      });
      setActions((prev) => [...prev, rec]);
      setStatus(
        rec.status === "waiting_approval"
          ? "Action queued in Settings → Security for your explicit approval."
          : `Action ${rec.status} (verification: ${rec.verification_status}).`,
      );
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-6 p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-[var(--text-primary)]">
            Computer Control & AI Cursor
          </h2>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            macOS ScreenCapture, Accessibility, CGEvent input synthesis, click-through AI cursor
            overlay, and instant user takeover. Separate from Browser permissions.
          </p>
        </div>
        <button
          type="button"
          onClick={() =>
            void ipc
              .panicStopComputerControl()
              .then((n) => setStatus(`User takeover triggered (${n} active session(s) stopped).`))
              .catch((err) => setStatus(toAppError(err).message))
          }
          className="inline-flex items-center gap-1.5 rounded-lg border border-[#df6c65]/60 bg-[#df6c65]/15 px-3 py-1.5 text-xs font-medium text-[#df6c65]"
        >
          <Hand className="h-3.5 w-3.5" />
          User Takeover / Panic Stop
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
        <div className="space-y-5">
          {/* macOS TCC Permission Status */}
          {perms && (
            <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2 text-xs font-semibold text-[var(--text-primary)]">
                  <ShieldAlert className="h-4 w-4 text-[var(--text-muted)]" />
                  macOS TCC Permissions
                </div>
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      void ipc
                        .requestScreenRecordingPermission()
                        .then((g) =>
                          setStatus(
                            g
                              ? "Screen Recording granted."
                              : "Screen Recording prompt opened. Enable Juno in System Settings → Privacy & Security → Screen Recording.",
                          ),
                        )
                        .catch((err) => setStatus(toAppError(err).message))
                    }
                    className="rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                  >
                    Screen Recording: {perms.screen_recording_granted ? "Granted" : "Not Granted"}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void ipc
                        .requestAccessibilityPermission()
                        .then((g) =>
                          setStatus(
                            g
                              ? "Accessibility granted."
                              : "Opened System Settings → Privacy & Security → Accessibility.",
                          ),
                        )
                        .catch((err) => setStatus(toAppError(err).message))
                    }
                    className="rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                  >
                    Accessibility: {perms.accessibility_granted ? "Granted" : "Not Granted"}
                  </button>
                </div>
              </div>
              <p className="mt-2 text-[11px] text-[var(--text-muted)]">{perms.detail}</p>
            </div>
          )}

          {/* Display Capture & Session Controls */}
          <div className="grid gap-5 lg:grid-cols-2">
            <div className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <div className="flex items-center justify-between gap-2">
                <h3 className="inline-flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)]">
                  <Monitor className="h-3.5 w-3.5" />
                  Display Preview
                </h3>
                <div className="flex items-center gap-2">
                  {displays.length > 0 && (
                    <select
                      value={selectedDisplay}
                      onChange={(e) => setSelectedDisplay(e.target.value)}
                      className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                    >
                      {displays.map((d) => (
                        <option key={d.id} value={d.id}>
                          {d.name} ({Math.round(d.width)}×{Math.round(d.height)})
                        </option>
                      ))}
                    </select>
                  )}
                  <button
                    type="button"
                    onClick={() => void handleCapture()}
                    className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]"
                  >
                    <Camera className="h-3.5 w-3.5" />
                    Capture Screen
                  </button>
                </div>
              </div>
              {capture ? (
                <img
                  src={capture.data_url}
                  alt="Captured macOS display"
                  className="max-h-64 w-full rounded-lg border border-[var(--border-subtle)] object-contain bg-black"
                />
              ) : (
                <div className="flex h-48 items-center justify-center rounded-lg border border-dashed border-[var(--border-strong)] text-xs text-[var(--text-muted)]">
                  Click Capture Screen to take a real macOS display snapshot.
                </div>
              )}
            </div>

            <div className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                Live Control Session
              </h3>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={objective}
                  onChange={(e) => setObjective(e.target.value)}
                  placeholder="Session objective (e.g. Inspect Finder window)…"
                  className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
                <button
                  type="button"
                  onClick={() => void handleStartSession()}
                  disabled={!objective.trim()}
                  className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-50"
                >
                  Start
                </button>
              </div>

              {activeSession && (
                <div className="space-y-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <p className="text-xs font-medium text-[var(--text-primary)]">
                        {activeSession.objective}
                      </p>
                      <p className="font-mono text-[10px] text-[var(--text-muted)]">
                        Status: {activeSession.status}
                      </p>
                    </div>
                    <div className="flex gap-1">
                      <button
                        type="button"
                        onClick={() => void handleSessionStatus("paused")}
                        className="rounded border border-[var(--border-strong)] p-1 text-[var(--text-primary)]"
                        aria-label="Pause session"
                      >
                        <Pause className="h-3.5 w-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleSessionStatus("active")}
                        className="rounded border border-[var(--border-strong)] p-1 text-[var(--text-primary)]"
                        aria-label="Resume session"
                      >
                        <Play className="h-3.5 w-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleSessionStatus("stopped")}
                        className="rounded border border-[var(--border-strong)] p-1 text-[#df6c65]"
                        aria-label="Stop session"
                      >
                        <Square className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>

                  {/* Real Action Dispatch */}
                  <div className="grid gap-2 sm:grid-cols-3">
                    <select
                      value={actionType}
                      onChange={(e) => setActionType(e.target.value)}
                      className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2 py-1 text-xs text-[var(--text-primary)]"
                    >
                      <option value="move_mouse">Move Mouse</option>
                      <option value="click">Left Click</option>
                      <option value="double_click">Double Click</option>
                      <option value="right_click">Right Click</option>
                      <option value="scroll">Scroll</option>
                      <option value="type_text">Type Text</option>
                      <option value="press_hotkey">Press Hotkey</option>
                      <option value="launch_app">Launch/Focus App</option>
                      <option value="clipboard_read">Read Clipboard</option>
                      <option value="clipboard_write">Write Clipboard</option>
                    </select>
                    <input
                      type="number"
                      value={coordX}
                      onChange={(e) => setCoordX(e.target.value)}
                      placeholder="X"
                      className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2 py-1 text-xs text-[var(--text-primary)]"
                    />
                    <input
                      type="number"
                      value={coordY}
                      onChange={(e) => setCoordY(e.target.value)}
                      placeholder="Y"
                      className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2 py-1 text-xs text-[var(--text-primary)]"
                    />
                  </div>
                  <div className="grid gap-2 sm:grid-cols-2">
                    <input
                      type="text"
                      value={targetApp}
                      onChange={(e) => setTargetApp(e.target.value)}
                      placeholder="Target app (e.g. Notes)"
                      className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2 py-1 text-xs text-[var(--text-primary)]"
                    />
                    <input
                      type="text"
                      value={actionText}
                      onChange={(e) => setActionText(e.target.value)}
                      placeholder="Text or hotkey (e.g. Cmd+L)"
                      className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2 py-1 text-xs text-[var(--text-primary)]"
                    />
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleExecuteAction()}
                    className="w-full rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
                  >
                    Execute Action
                  </button>
                </div>
              )}

              {sessions.length > 0 && (
                <div className="space-y-1 pt-1">
                  <p className="text-[10px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
                    Recent Sessions ({sessions.length})
                  </p>
                  <div className="flex flex-wrap gap-1">
                    {sessions.slice(0, 5).map((s) => (
                      <button
                        key={s.id}
                        type="button"
                        onClick={() => {
                          setActiveSession(s);
                          void ipc.listComputerActions(s.id).then(setActions);
                        }}
                        className="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      >
                        {s.objective.slice(0, 24)} ({s.status})
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </div>

          {/* Action & Verification Timeline */}
          <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
            <h3 className="text-xs font-semibold text-[var(--text-primary)]">
              Action & Verification Timeline ({actions.length})
            </h3>
            {actions.length === 0 ? (
              <p className="mt-2 text-xs text-[var(--text-muted)]">
                No actions recorded for this session yet.
              </p>
            ) : (
              <ul className="mt-2.5 space-y-1.5">
                {actions.map((a) => (
                  <li
                    key={a.id}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-xs"
                  >
                    <div>
                      <span className="font-mono text-[11px] text-[var(--text-primary)]">
                        #{a.seq} {a.action_type}
                      </span>
                      {a.target_label && (
                        <span className="ml-2 text-[var(--text-secondary)]">{a.target_label}</span>
                      )}
                      {a.error_message && (
                        <p className="text-[11px] text-[#df6c65]">{a.error_message}</p>
                      )}
                    </div>
                    <span className="font-mono text-[10px] text-[var(--text-muted)]">
                      {a.status} · verify: {a.verification_status}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      </AsyncView>
    </div>
  );
}
