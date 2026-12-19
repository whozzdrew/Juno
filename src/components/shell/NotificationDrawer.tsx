import { useRef } from "react";
import { Check, CheckCheck, ShieldAlert, Trash2, X } from "lucide-react";
import { useDialogFocus } from "@/hooks/useDialogFocus";
import { formatTimestamp } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";

export function NotificationDrawer() {
  const open = useAppStore((s) => s.notificationsOpen);
  if (!open) return null;
  return <NotificationDrawerDialog />;
}

function NotificationDrawerDialog() {
  const setOpen = useAppStore((s) => s.setNotificationsOpen);
  const notifications = useAppStore((s) => s.notifications);
  const approvals = useAppStore((s) => s.approvals);
  const markRead = useAppStore((s) => s.markNotificationRead);
  const markAllRead = useAppStore((s) => s.markAllNotificationsRead);
  const dismiss = useAppStore((s) => s.dismissNotification);
  const decideApproval = useAppStore((s) => s.decideApproval);

  const dialogRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  useDialogFocus(dialogRef, closeRef);

  return (
    <div
      ref={dialogRef}
      tabIndex={-1}
      className="fixed inset-0 z-40 flex justify-end bg-black/40"
      role="dialog"
      aria-modal="true"
      aria-label="Notification Center"
      onClick={() => setOpen(false)}
    >
      <div
        className="flex h-full w-full max-w-sm flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-sidebar)] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex h-12 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-4">
          <h2 className="text-sm font-semibold text-[var(--text-primary)]">Notifications</h2>
          <div className="flex items-center gap-1">
            {notifications.some((n) => !n.read_at) && (
              <button
                type="button"
                onClick={() => void markAllRead()}
                title="Mark all as read"
                className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              >
                <CheckCheck className="h-3.5 w-3.5" />
                Read all
              </button>
            )}
            <button
              ref={closeRef}
              type="button"
              onClick={() => setOpen(false)}
              aria-label="Close notifications"
              className="rounded-md p-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <div className="surface-scroll flex-1 p-4 space-y-5">
          {/* Pending approvals queue */}
          <section>
            <h3 className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
              Pending approvals ({approvals.length})
            </h3>
            {approvals.length === 0 ? (
              <p className="mt-2 text-xs text-[var(--text-secondary)]">
                No sensitive actions awaiting your decision.
              </p>
            ) : (
              <div className="mt-2.5 space-y-2.5">
                {approvals.map((req) => (
                  <div
                    key={req.id}
                    className="rounded-xl border border-[var(--accent-warm)]/40 bg-[var(--bg-surface)] p-3"
                  >
                    <div className="flex items-center gap-2 text-[var(--accent-warm)]">
                      <ShieldAlert className="h-3.5 w-3.5 shrink-0" />
                      <span className="text-xs font-medium text-[var(--text-primary)]">
                        {req.category.replaceAll("_", " ")}
                      </span>
                    </div>
                    <p className="mt-1 text-xs text-[var(--text-secondary)]">
                      {req.action} on <span className="font-mono">{req.resource}</span>
                    </p>
                    {req.tainted && (
                      <p className="mt-1.5 text-[10.5px] text-[var(--accent-warm)]">
                        Tainted untrusted context: reusable trusted rule disabled.
                      </p>
                    )}
                    <div className="mt-3 flex gap-2">
                      <button
                        type="button"
                        onClick={() => void decideApproval(req.id, "approve_once")}
                        className="flex-1 rounded-lg bg-[var(--accent)] px-2.5 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
                      >
                        Approve once
                      </button>
                      <button
                        type="button"
                        onClick={() => void decideApproval(req.id, "deny")}
                        className="flex-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      >
                        Deny
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* Persistent inbox */}
          <section className="border-t border-[var(--border-subtle)] pt-4">
            <h3 className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
              Inbox ({notifications.length})
            </h3>
            {notifications.length === 0 ? (
              <p className="mt-2 text-xs text-[var(--text-secondary)]">
                No notifications yet. Recovery notices, approvals, and background alerts appear
                here.
              </p>
            ) : (
              <ul className="mt-2.5 space-y-2">
                {notifications.map((n) => (
                  <li
                    key={n.id}
                    className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <p className="text-xs font-medium text-[var(--text-primary)] flex items-center gap-1.5">
                          {!n.read_at && (
                            <>
                              <span
                                aria-hidden="true"
                                className="h-1.5 w-1.5 rounded-full bg-[var(--accent-warm)] shrink-0"
                              />
                              <span className="sr-only">Unread:</span>
                            </>
                          )}
                          <span className="truncate">{n.title}</span>
                        </p>
                        <p className="mt-1 text-[11.5px] leading-relaxed text-[var(--text-secondary)]">
                          {n.body}
                        </p>
                        <p className="mt-1.5 text-[10px] text-[var(--text-muted)]">
                          {n.category} · {formatTimestamp(n.created_at)}
                        </p>
                      </div>
                      <div className="flex flex-col gap-1 shrink-0">
                        {!n.read_at && (
                          <button
                            type="button"
                            onClick={() => void markRead(n.id)}
                            aria-label="Mark read"
                            className="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                          >
                            <Check className="h-3.5 w-3.5" />
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() => void dismiss(n.id)}
                          aria-label="Dismiss notification"
                          className="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--danger)]"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
