import { useEffect, useState } from "react";
import { Play, Plus } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type { AppError, WorkflowRecord, WorkflowRunRecord } from "@/types/ipc";

export function WorkflowsView() {
  const [workflows, setWorkflows] = useState<WorkflowRecord[]>([]);
  const [runs, setRuns] = useState<Record<string, WorkflowRunRecord[]>>({});
  const [name, setName] = useState("");
  const [trigger, setTrigger] = useState<"manual" | "cron" | "event">("manual");
  const [cron, setCron] = useState("0 9 * * 1-5");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listWorkflows()
      .then((list) => {
        if (!cancelled) {
          setWorkflows(list);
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

  const handleCreate = async () => {
    if (!name.trim()) return;
    setStatus(null);
    try {
      const saved = await ipc.saveWorkflow(
        null,
        name.trim(),
        "Versioned automation workflow",
        trigger,
        trigger === "cron" ? cron.trim() : null,
        [{ kind: "daily_briefing" }],
        true,
      );
      setWorkflows((prev) => [saved, ...prev]);
      setName("");
      setStatus(`Saved workflow '${saved.name}' (v${saved.current_version}).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleRun = async (wfId: string) => {
    setStatus(null);
    try {
      const run = await ipc.runWorkflow(wfId);
      setRuns((prev) => ({ ...prev, [wfId]: [run, ...(prev[wfId] ?? [])] }));
      setStatus(run.output_summary);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5 p-6">
      <div>
        <h2 className="text-lg font-semibold text-[var(--text-primary)]">Automation Studio</h2>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Versioned workflows with manual, cron, and event triggers. Note: scheduled runs execute
          while Juno is running; macOS sleep or quitting the app pauses local timers until next
          launch.
        </p>
      </div>

      {status && (
        <p
          role="status"
          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]"
        >
          {status}
        </p>
      )}

      <div className="grid gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 sm:grid-cols-4">
        <input
          type="text"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="Workflow name (e.g. Morning Briefing)"
          className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
        />
        <select
          value={trigger}
          onChange={(e) => setTrigger(e.target.value as "manual" | "cron" | "event")}
          className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
        >
          <option value="manual">Manual trigger</option>
          <option value="cron">Cron schedule</option>
          <option value="event">Event trigger</option>
        </select>
        <input
          type="text"
          value={cron}
          disabled={trigger !== "cron"}
          onChange={(e) => setCron(e.target.value)}
          placeholder="0 9 * * 1-5"
          className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)] disabled:opacity-40"
        />
        <button
          type="button"
          onClick={() => void handleCreate()}
          className="inline-flex items-center justify-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
        >
          <Plus className="h-3.5 w-3.5" />
          Create Workflow
        </button>
      </div>

      <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
        {workflows.length === 0 ? (
          <p className="text-xs text-[var(--text-muted)]">No workflows created yet.</p>
        ) : (
          <div className="space-y-2.5">
            {workflows.map((wf) => (
              <div
                key={wf.id}
                className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <p className="text-xs font-semibold text-[var(--text-primary)]">
                      {wf.name}{" "}
                      <span className="font-mono text-[10px] text-[var(--text-muted)]">
                        v{wf.current_version} · {wf.trigger_kind}
                        {wf.schedule_cron ? ` (${wf.schedule_cron})` : ""}
                      </span>
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleRun(wf.id)}
                    className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]"
                  >
                    <Play className="h-3 w-3" />
                    Run Now
                  </button>
                </div>
                {(runs[wf.id]?.length ?? 0) > 0 && (
                  <ul className="space-y-1 text-[11px] text-[var(--text-secondary)]">
                    {runs[wf.id]?.map((r) => (
                      <li key={r.id} className="font-mono">
                        [{r.status}] {r.output_summary}
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            ))}
          </div>
        )}
      </AsyncView>
    </div>
  );
}
