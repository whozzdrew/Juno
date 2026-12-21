import { useEffect, useState } from "react";
import { CheckSquare, Mail, Plus, Send } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  CalendarEventRecord,
  CommAccountRecord,
  CommMessageRecord,
  ContactRecord,
  DailyBriefing,
  NoteRecord,
  TaskRecord,
} from "@/types/ipc";

type SecTab = "briefing" | "tasks" | "notes" | "comms";

export function CommunicationsView() {
  const [tab, setTab] = useState<SecTab>("briefing");
  const [briefing, setBriefing] = useState<DailyBriefing | null>(null);
  const [tasks, setTasks] = useState<TaskRecord[]>([]);
  const [events, setEvents] = useState<CalendarEventRecord[]>([]);
  const [notes, setNotes] = useState<NoteRecord[]>([]);
  const [contacts, setContacts] = useState<ContactRecord[]>([]);
  const [accounts, setAccounts] = useState<CommAccountRecord[]>([]);
  const [messages, setMessages] = useState<CommMessageRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  // Form states
  const [taskTitle, setTaskTitle] = useState("");
  const [noteTitle, setNoteTitle] = useState("");
  const [noteBody, setNoteBody] = useState("");
  const [acctProvider, setAcctProvider] = useState("gmail");
  const [acctName, setAcctName] = useState("");
  const [acctAddr, setAcctAddr] = useState("");
  const [msgRecipient, setMsgRecipient] = useState("");
  const [msgSubject, setMsgSubject] = useState("");
  const [msgBody, setMsgBody] = useState("");

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      ipc.getDailyBriefing(),
      ipc.listTasks(),
      ipc.listCalendarEvents(),
      ipc.listNotes(),
      ipc.listContacts(),
      ipc.listCommAccounts(),
      ipc.listCommMessages(),
    ])
      .then(([b, t, e, n, c, a, m]) => {
        if (cancelled) return;
        setBriefing(b);
        setTasks(t);
        setEvents(e);
        setNotes(n);
        setContacts(c);
        setAccounts(a);
        setMessages(m);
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

  const handleAddTask = async () => {
    if (!taskTitle.trim()) return;
    try {
      const t = await ipc.createTask(taskTitle.trim());
      setTasks((prev) => [t, ...prev]);
      setTaskTitle("");
      setBriefing(await ipc.getDailyBriefing());
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleAddNote = async () => {
    if (!noteTitle.trim()) return;
    try {
      const n = await ipc.createNote(noteTitle.trim(), noteBody, []);
      setNotes((prev) => [n, ...prev]);
      setNoteTitle("");
      setNoteBody("");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleAddAccount = async () => {
    if (!acctName.trim() || !acctAddr.trim()) return;
    try {
      const a = await ipc.addCommAccount(acctProvider, acctName.trim(), acctAddr.trim(), null);
      setAccounts((prev) => [a, ...prev]);
      setAcctName("");
      setAcctAddr("");
      setStatus(`Added ${a.provider} account '${a.display_name}'.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleQueueSend = async () => {
    const acct = accounts[0];
    if (!acct || !msgRecipient.trim() || !msgBody.trim()) return;
    try {
      const m = await ipc.queueOutboundMessage(
        acct.id,
        msgRecipient.trim(),
        msgSubject.trim(),
        msgBody.trim(),
      );
      setMessages((prev) => [m, ...prev]);
      setMsgRecipient("");
      setMsgSubject("");
      setMsgBody("");
      setStatus(
        `Outbound message queued with mandatory approval (${m.approval_id}) in Settings → Security.`,
      );
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5 p-6">
      <div>
        <h2 className="text-lg font-semibold text-[var(--text-primary)]">
          Secretary & Communications
        </h2>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Local-first daily briefing, tasks, calendar, notes, contacts, and approval-gated official
          OAuth/API messaging connectors.
        </p>
      </div>

      <div className="flex flex-wrap gap-1 border-b border-[var(--border-subtle)] pb-2" role="tablist">
        {(
          [
            { id: "briefing", label: "Daily Briefing" },
            { id: "tasks", label: `Tasks (${tasks.length})` },
            { id: "notes", label: `Notes & Contacts (${notes.length + contacts.length})` },
            { id: "comms", label: `Communications (${accounts.length})` },
          ] as const
        ).map((t) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={tab === t.id}
            onClick={() => setTab(t.id)}
            className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
              tab === t.id
                ? "bg-[var(--bg-elevated)] text-[var(--text-primary)]"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            {t.label}
          </button>
        ))}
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
        {tab === "briefing" && briefing && (
          <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 space-y-3">
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              Today&apos;s Real Briefing
            </h3>
            <p className="text-xs text-[var(--text-secondary)]">{briefing.summary_line}</p>
            <p className="font-mono text-[11px] text-[var(--text-muted)]">
              Calendar events tracked: {events.length} · Generated {briefing.generated_at}
            </p>
          </div>
        )}

        {tab === "tasks" && (
          <div className="space-y-3">
            <div className="flex gap-2">
              <input
                type="text"
                value={taskTitle}
                onChange={(e) => setTaskTitle(e.target.value)}
                placeholder="Add a local task…"
                className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onClick={() => void handleAddTask()}
                className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
              >
                <Plus className="h-3.5 w-3.5" />
                Add Task
              </button>
            </div>
            <ul className="space-y-1.5">
              {tasks.map((t) => (
                <li
                  key={t.id}
                  className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs"
                >
                  <span className={t.status === "done" ? "line-through text-[var(--text-muted)]" : "text-[var(--text-primary)]"}>
                    <CheckSquare className="mr-1.5 inline h-3.5 w-3.5" />
                    {t.title}
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      void ipc
                        .updateTaskStatus(t.id, t.status === "done" ? "todo" : "done")
                        .then(() =>
                          setTasks((prev) =>
                            prev.map((x) =>
                              x.id === t.id
                                ? { ...x, status: x.status === "done" ? "todo" : "done" }
                                : x,
                            ),
                          ),
                        )
                    }
                    className="rounded border border-[var(--border-strong)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]"
                  >
                    {t.status === "done" ? "Reopen" : "Complete"}
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}

        {tab === "notes" && (
          <div className="space-y-3">
            <div className="space-y-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <input
                type="text"
                value={noteTitle}
                onChange={(e) => setNoteTitle(e.target.value)}
                placeholder="Note title"
                className="w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <textarea
                rows={3}
                value={noteBody}
                onChange={(e) => setNoteBody(e.target.value)}
                placeholder="Note content…"
                className="w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onClick={() => void handleAddNote()}
                className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
              >
                Save Note
              </button>
            </div>
            {notes.map((n) => (
              <div
                key={n.id}
                className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 text-xs"
              >
                <p className="font-semibold text-[var(--text-primary)]">{n.title}</p>
                <p className="mt-1 whitespace-pre-wrap text-[var(--text-secondary)]">{n.content}</p>
              </div>
            ))}
          </div>
        )}

        {tab === "comms" && (
          <div className="space-y-4">
            <div className="grid gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 sm:grid-cols-4">
              <select
                value={acctProvider}
                onChange={(e) => setAcctProvider(e.target.value)}
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1.5 text-xs text-[var(--text-primary)]"
              >
                <option value="gmail">Gmail (OAuth)</option>
                <option value="outlook">Outlook (OAuth)</option>
                <option value="telegram">Telegram Bot API</option>
                <option value="discord">Discord Bot API</option>
                <option value="slack">Slack API</option>
              </select>
              <input
                type="text"
                value={acctName}
                onChange={(e) => setAcctName(e.target.value)}
                placeholder="Display name"
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <input
                type="text"
                value={acctAddr}
                onChange={(e) => setAcctAddr(e.target.value)}
                placeholder="Address / handle"
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onClick={() => void handleAddAccount()}
                className="inline-flex items-center justify-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
              >
                <Mail className="h-3.5 w-3.5" />
                Connect Account
              </button>
            </div>

            {accounts.length > 0 && (
              <div className="space-y-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
                <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                  Compose Outbound Message (Approval Required Before Sending)
                </h3>
                <div className="grid gap-2 sm:grid-cols-2">
                  <input
                    type="text"
                    value={msgRecipient}
                    onChange={(e) => setMsgRecipient(e.target.value)}
                    placeholder="Recipient"
                    className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  />
                  <input
                    type="text"
                    value={msgSubject}
                    onChange={(e) => setMsgSubject(e.target.value)}
                    placeholder="Subject"
                    className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  />
                </div>
                <textarea
                  rows={2}
                  value={msgBody}
                  onChange={(e) => setMsgBody(e.target.value)}
                  placeholder="Message body…"
                  className="w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
                <button
                  type="button"
                  onClick={() => void handleQueueSend()}
                  className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
                >
                  <Send className="h-3.5 w-3.5" />
                  Queue for Approval
                </button>
              </div>
            )}

            {messages.map((m) => (
              <div
                key={m.id}
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs"
              >
                <span className="font-semibold text-[var(--text-primary)]">To: {m.recipient}</span>{" "}
                <span className="font-mono text-[10px] text-[var(--text-muted)]">({m.status})</span>
                <p className="mt-0.5 text-[var(--text-secondary)]">{m.body}</p>
              </div>
            ))}
          </div>
        )}
      </AsyncView>
    </div>
  );
}
