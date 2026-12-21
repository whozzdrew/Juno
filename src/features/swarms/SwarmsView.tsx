import { useEffect, useState } from "react";
import { Pause, Play, Plus, Send, Square, Users } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AgentRecord,
  AppError,
  SwarmDetail,
  SwarmRecord,
  SwarmTaskSpec,
} from "@/types/ipc";

const DEFAULT_TASKS: SwarmTaskSpec[] = [
  {
    key: "plan",
    title: "Decompose objective",
    instructions: "Break the goal into clear requirements and edge cases.",
    agent_id: null,
    depends_on_keys: [],
    max_retries: 1,
    requires_approval: false,
  },
  {
    key: "execute",
    title: "Produce deliverable",
    instructions: "Implement or draft the solution using the upstream plan.",
    agent_id: null,
    depends_on_keys: ["plan"],
    max_retries: 1,
    requires_approval: false,
  },
];

export function SwarmsView() {
  const [swarms, setSwarms] = useState<SwarmRecord[]>([]);
  const [agents, setAgents] = useState<AgentRecord[]>([]);
  const [selected, setSelected] = useState<SwarmDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  // Planner form
  const [creating, setCreating] = useState(false);
  const [goal, setGoal] = useState("");
  const [selectionMode, setSelectionMode] = useState<"auto" | "manual">("auto");
  const [maxConcurrency, setMaxConcurrency] = useState(3);
  const [budgetLimit, setBudgetLimit] = useState("1.00");
  const [draftTasks, setDraftTasks] = useState<SwarmTaskSpec[]>(DEFAULT_TASKS);
  const [running, setRunning] = useState(false);
  const [roomDraft, setRoomDraft] = useState("");

  useEffect(() => {
    let cancelled = false;
    Promise.all([ipc.listSwarms(30), ipc.listAgents(false)])
      .then(([list, ags]) => {
        if (cancelled) return;
        setSwarms(list);
        setAgents(ags);
        setError(null);
        if (list[0]) {
          void ipc.getSwarmDetail(list[0].id).then((d) => {
            if (!cancelled) setSelected(d);
          });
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

  const refreshDetail = async (id: string) => {
    const d = await ipc.getSwarmDetail(id);
    setSelected(d);
    const list = await ipc.listSwarms(30);
    setSwarms(list);
  };

  const handleCreateSwarm = async () => {
    if (!goal.trim()) return;
    setStatus(null);
    try {
      const detail = await ipc.createSwarm({
        project_id: null,
        conversation_id: null,
        goal: goal.trim(),
        selection_mode: selectionMode,
        max_concurrency: maxConcurrency,
        budget_limit_usd: budgetLimit.trim() ? Number(budgetLimit) || null : null,
        tasks: draftTasks,
      });
      setSelected(detail);
      setSwarms((prev) => [detail.swarm, ...prev]);
      setCreating(false);
      setGoal("");
      setStatus("Swarm planned with validated DAG.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleRun = async () => {
    if (!selected || running) return;
    setRunning(true);
    setStatus(null);
    try {
      const updated = await ipc.runSwarm(selected.swarm.id);
      setSelected(updated);
      setSwarms((prev) =>
        prev.map((s) => (s.id === updated.swarm.id ? updated.swarm : s)),
      );
      setStatus(`Swarm ${updated.swarm.status}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setRunning(false);
    }
  };

  const handlePostRoomMessage = async () => {
    if (!selected || !roomDraft.trim()) return;
    try {
      const msg = await ipc.postSwarmMessage(
        selected.swarm.id,
        selected.swarm.room_id,
        roomDraft.trim(),
      );
      setSelected({ ...selected, messages: [...selected.messages, msg] });
      setRoomDraft("");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const agentName = (id: string | null) =>
    agents.find((a) => a.id === id)?.name ?? (id ? id.slice(0, 8) : "Coordinator");

  return (
    <div className="mx-auto flex h-full max-w-5xl flex-col px-6 pt-3 pb-6">
      {/* Top Horizontal Swarms Bar (zero inner vertical sidebar!) */}
      <div
        aria-label="Swarm runs"
        className="shrink-0 space-y-3 pb-4 border-b border-[var(--border-subtle)]"
      >
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <h2 className="text-lg font-semibold tracking-tight text-[var(--text-primary)]">
              Swarms
            </h2>
            <span className="rounded-full bg-[var(--bg-elevated)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
              {swarms.length}
            </span>
          </div>
          <button
            type="button"
            onClick={() => setCreating((v) => !v)}
            className="inline-flex items-center gap-1.5 rounded-full bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90"
          >
            <Plus className="h-3.5 w-3.5" />
            New Swarm
          </button>
        </div>

        <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
          {swarms.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)]">
              No swarms planned yet. Create a swarm to coordinate parallel and sequential agents.
            </p>
          ) : (
            <ul className="flex flex-wrap gap-2">
              {swarms.map((s) => (
                <li key={s.id}>
                  <button
                    type="button"
                    onClick={() => {
                      setCreating(false);
                      void refreshDetail(s.id);
                    }}
                    className={`inline-flex items-center gap-2 rounded-full border px-3.5 py-1.5 text-xs transition-all ${
                      selected?.swarm.id === s.id && !creating
                        ? "border-[var(--border-strong)] bg-[var(--bg-elevated)] font-medium text-[var(--text-primary)] shadow-sm"
                        : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <span className="max-w-[200px] truncate">{s.goal}</span>
                    <span className="font-mono text-[10px] text-[var(--text-muted)]">
                      {s.status}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </AsyncView>
      </div>

      {/* Main Swarm Planner / Live DAG + Agent Room */}
      <section className="surface-scroll min-w-0 flex-1 pt-5">
        {status && (
          <p
            role="status"
            className="mb-4 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]"
          >
            {status}
          </p>
        )}

        {creating ? (
          <div className="mx-auto max-w-3xl space-y-4">
            <h2 className="text-base font-semibold text-[var(--text-primary)]">
              Plan Multi-Agent Swarm
            </h2>
            <label className="block text-xs text-[var(--text-secondary)]">
              Swarm goal
              <input
                type="text"
                value={goal}
                onChange={(e) => setGoal(e.target.value)}
                placeholder="e.g. Audit our authentication flow and draft remediation tests"
                className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
            </label>
            <div className="grid gap-3 sm:grid-cols-3">
              <label className="text-xs text-[var(--text-secondary)]">
                Agent selection
                <select
                  value={selectionMode}
                  onChange={(e) => setSelectionMode(e.target.value as "auto" | "manual")}
                  className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                >
                  <option value="auto">Auto-assign specialists</option>
                  <option value="manual">Manual per task</option>
                </select>
              </label>
              <label className="text-xs text-[var(--text-secondary)]">
                Max concurrency
                <input
                  type="number"
                  min={1}
                  max={8}
                  value={maxConcurrency}
                  onChange={(e) => setMaxConcurrency(Number(e.target.value) || 2)}
                  className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
              </label>
              <label className="text-xs text-[var(--text-secondary)]">
                Budget cap (USD)
                <input
                  type="number"
                  min={0}
                  step={0.1}
                  value={budgetLimit}
                  onChange={(e) => setBudgetLimit(e.target.value)}
                  className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
              </label>
            </div>

            <div className="space-y-2.5">
              <div className="flex items-center justify-between">
                <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                  Task DAG ({draftTasks.length} tasks)
                </h3>
                <button
                  type="button"
                  onClick={() =>
                    setDraftTasks((prev) => [
                      ...prev,
                      {
                        key: `task-${prev.length + 1}`,
                        title: `Subtask ${prev.length + 1}`,
                        instructions: "",
                        agent_id: null,
                        depends_on_keys: [],
                        max_retries: 1,
                        requires_approval: false,
                      },
                    ])
                  }
                  className="rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                >
                  + Add Task
                </button>
              </div>
              {draftTasks.map((t, idx) => (
                <div
                  key={idx}
                  className="grid gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 sm:grid-cols-2"
                >
                  <input
                    type="text"
                    value={t.key}
                    aria-label={`Task ${idx + 1} key`}
                    onChange={(e) =>
                      setDraftTasks((prev) =>
                        prev.map((x, i) => (i === idx ? { ...x, key: e.target.value } : x)),
                      )
                    }
                    placeholder="Key (e.g. research)"
                    className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                  />
                  <input
                    type="text"
                    value={t.title}
                    aria-label={`Task ${idx + 1} title`}
                    onChange={(e) =>
                      setDraftTasks((prev) =>
                        prev.map((x, i) => (i === idx ? { ...x, title: e.target.value } : x)),
                      )
                    }
                    placeholder="Task title"
                    className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                  />
                  <input
                    type="text"
                    value={t.instructions}
                    aria-label={`Task ${idx + 1} instructions`}
                    onChange={(e) =>
                      setDraftTasks((prev) =>
                        prev.map((x, i) =>
                          i === idx ? { ...x, instructions: e.target.value } : x,
                        ),
                      )
                    }
                    placeholder="Instructions for agent"
                    className="sm:col-span-2 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                  />
                  <select
                    value={t.agent_id ?? ""}
                    aria-label={`Task ${idx + 1} agent`}
                    onChange={(e) =>
                      setDraftTasks((prev) =>
                        prev.map((x, i) =>
                          i === idx ? { ...x, agent_id: e.target.value || null } : x,
                        ),
                      )
                    }
                    className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                  >
                    <option value="">Auto-assign agent</option>
                    {agents.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.name} ({a.role})
                      </option>
                    ))}
                  </select>
                  <input
                    type="text"
                    value={t.depends_on_keys.join(",")}
                    aria-label={`Task ${idx + 1} dependencies`}
                    onChange={(e) =>
                      setDraftTasks((prev) =>
                        prev.map((x, i) =>
                          i === idx
                            ? {
                                ...x,
                                depends_on_keys: e.target.value
                                  .split(",")
                                  .map((s) => s.trim())
                                  .filter(Boolean),
                              }
                            : x,
                        ),
                      )
                    }
                    placeholder="Depends on keys (comma-separated)"
                    className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                  />
                </div>
              ))}
            </div>

            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => void handleCreateSwarm()}
                disabled={!goal.trim()}
                className="rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-50"
              >
                Create Swarm Plan
              </button>
              <button
                type="button"
                onClick={() => setCreating(false)}
                className="rounded-lg border border-[var(--border-strong)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
              >
                Cancel
              </button>
            </div>
          </div>
        ) : !selected ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 text-center">
            <Users className="h-6 w-6 text-[var(--text-muted)]" />
            <p className="text-sm font-medium text-[var(--text-primary)]">
              Multi-Agent Swarms & Agent Rooms
            </p>
            <p className="max-w-sm text-xs text-[var(--text-secondary)]">
              Create a swarm to orchestrate parallel and sequential agent tasks with live event
              tracking, retries, approval gates, and persistent collaboration rooms.
            </p>
          </div>
        ) : (
          <div className="mx-auto max-w-5xl space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] pb-4">
              <div>
                <h2 className="text-base font-semibold text-[var(--text-primary)]">
                  {selected.swarm.goal}
                </h2>
                <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                  Status: <span className="font-mono">{selected.swarm.status}</span> · Concurrency{" "}
                  {selected.swarm.max_concurrency} · {selected.swarm.tokens_used} tokens · $
                  {selected.swarm.cost_usd.toFixed(4)}
                </p>
              </div>
              <div className="flex flex-wrap gap-1.5">
                <button
                  type="button"
                  disabled={running}
                  onClick={() => void handleRun()}
                  className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-50"
                >
                  <Play className="h-3.5 w-3.5" />
                  {running ? "Running…" : "Run Swarm"}
                </button>
                <button
                  type="button"
                  onClick={() => void ipc.pauseSwarm(selected.swarm.id)}
                  className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                >
                  <Pause className="h-3.5 w-3.5" />
                  Pause
                </button>
                <button
                  type="button"
                  onClick={() => void ipc.cancelSwarm(selected.swarm.id)}
                  className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[#df6c65]"
                >
                  <Square className="h-3.5 w-3.5" />
                  Cancel
                </button>
              </div>
            </div>

            {/* Live DAG Task Cards */}
            <div className="grid gap-3 md:grid-cols-2">
              {selected.tasks.map((t) => (
                <div
                  key={t.id}
                  className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2"
                >
                  <div className="flex items-center justify-between gap-2">
                    <h3 className="text-xs font-semibold text-[var(--text-primary)]">{t.title}</h3>
                    <span className="rounded bg-[var(--bg-elevated)] px-2 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]">
                      {t.status}
                    </span>
                  </div>
                  <p className="text-[11px] text-[var(--text-muted)]">
                    Agent: {agentName(t.agent_id)} · Attempts: {t.attempt_count}/{t.max_retries + 1}{" "}
                    · {t.tokens_used} tok
                  </p>
                  {t.output_text && (
                    <pre className="max-h-36 overflow-auto whitespace-pre-wrap rounded-lg bg-[var(--bg-app)] p-2 text-[11px] text-[var(--text-secondary)]">
                      {t.output_text}
                    </pre>
                  )}
                  {t.error_message && (
                    <p className="text-[11px] text-[#df6c65]">{t.error_message}</p>
                  )}
                </div>
              ))}
            </div>

            {selected.swarm.verification_summary && (
              <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-elevated)] p-3 text-xs text-[var(--text-primary)]">
                {selected.swarm.verification_summary}
              </div>
            )}

            {/* Persistent Agent Room Transcript */}
            <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-3">
              <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                Agent Room — {selected.room?.title ?? "Collaboration Log"}
              </h3>
              <div className="max-h-64 space-y-2 overflow-auto">
                {selected.messages.map((m) => (
                  <div
                    key={m.id}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-xs"
                  >
                    <div className="flex items-center justify-between text-[10px] text-[var(--text-muted)]">
                      <span className="font-medium">
                        {agentName(m.from_agent_id)} · {m.msg_type}
                      </span>
                      <span className="font-mono">{m.created_at}</span>
                    </div>
                    <p className="mt-1 whitespace-pre-wrap text-[var(--text-secondary)]">
                      {m.content}
                    </p>
                  </div>
                ))}
              </div>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={roomDraft}
                  onChange={(e) => setRoomDraft(e.target.value)}
                  placeholder="Post guidance into the Agent Room…"
                  className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
                <button
                  type="button"
                  onClick={() => void handlePostRoomMessage()}
                  disabled={!roomDraft.trim()}
                  className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-50"
                >
                  <Send className="h-3.5 w-3.5" />
                  Send
                </button>
              </div>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
