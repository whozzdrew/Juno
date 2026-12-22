import { Suspense, lazy, useEffect, useState } from "react";
import { Clock, GitBranch, Play, Plus, Sparkles, Zap } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type { AppError, WorkflowRecord, WorkflowRunRecord } from "@/types/ipc";

const ChainsView = lazy(() =>
  import("@/features/chains/ChainsView").then((m) => ({ default: m.ChainsView })),
);

interface WorkflowsViewProps {
  initialTab?: "automations" | "visual";
}

export function WorkflowsView({ initialTab = "automations" }: WorkflowsViewProps) {
  const [tab, setTab] = useState<"automations" | "visual">(initialTab);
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
    <div className="flex h-full flex-col overflow-hidden bg-[var(--bg-app)]">
      {/* Clean unified header — Automations + Visual Flow Builder in one place */}
      <header className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-app)] px-6 py-4">
        <div>
          <h2 className="text-[17px] font-semibold tracking-tight text-[var(--text-primary)]">
            Automation Studio
          </h2>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Build scheduled automations or multi-step visual agent flows in one place.
          </p>
        </div>

        <div
          role="tablist"
          aria-label="Workflow studio mode"
          className="inline-flex rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1"
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab === "automations"}
            onClick={() => setTab("automations")}
            className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors ${
              tab === "automations"
                ? "bg-[var(--accent)] text-[var(--accent-ink)] shadow-sm"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <Zap className="h-3.5 w-3.5" />
            Automations
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "visual"}
            onClick={() => setTab("visual")}
            className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors ${
              tab === "visual"
                ? "bg-[var(--accent)] text-[var(--accent-ink)] shadow-sm"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <GitBranch className="h-3.5 w-3.5" />
            Visual Flow
          </button>
        </div>
      </header>

      {tab === "visual" ? (
        <div className="min-h-0 flex-1 overflow-hidden">
          <Suspense
            fallback={
              <div className="flex h-full items-center justify-center text-xs text-[var(--text-muted)]">
                Loading Visual Flow canvas…
              </div>
            }
          >
            <ChainsView />
          </Suspense>
        </div>
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-6">
          <div className="mx-auto max-w-4xl space-y-6">
            {status && (
              <p
                role="status"
                className="rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2.5 text-xs text-[var(--text-secondary)]"
              >
                {status}
              </p>
            )}

            {/* Floating pill creation bar */}
            <div className="flex flex-wrap items-center gap-2 rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2.5 shadow-sm">
              <Sparkles className="ml-2 h-4 w-4 shrink-0 text-[var(--text-muted)]" />
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleCreate();
                }}
                placeholder="Workflow name (e.g. Morning Briefing)"
                className="min-w-[180px] flex-1 bg-transparent px-2 py-1.5 text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
              />
              <select
                value={trigger}
                onChange={(e) => setTrigger(e.target.value as "manual" | "cron" | "event")}
                aria-label="Trigger type"
                className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
              >
                <option value="manual">Manual</option>
                <option value="cron">Schedule (Cron)</option>
                <option value="event">Event Trigger</option>
              </select>
              {trigger === "cron" && (
                <input
                  type="text"
                  value={cron}
                  onChange={(e) => setCron(e.target.value)}
                  placeholder="0 9 * * 1-5"
                  className="w-28 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-1.5 font-mono text-xs text-[var(--text-primary)]"
                />
              )}
              <button
                type="button"
                onClick={() => void handleCreate()}
                className="inline-flex items-center gap-1.5 rounded-full bg-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90"
              >
                <Plus className="h-3.5 w-3.5" />
                Create Workflow
              </button>
            </div>

            <AsyncView
              state={
                loading ? "loading" : error ? "error" : workflows.length === 0 ? "empty" : "ready"
              }
              error={error}
              emptyTitle="No workflows yet"
              emptyDescription="Create a scheduled automation above, switch to Visual Flow for multi-step graphs, or ask Juno in Chat to build one for you."
            >
              <div className="grid gap-3 sm:grid-cols-2">
                {workflows.map((wf) => (
                  <article
                    key={wf.id}
                    className="flex flex-col justify-between rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 transition-shadow hover:shadow-md"
                  >
                    <div>
                      <div className="flex items-start justify-between gap-2">
                        <div>
                          <h3 className="text-[14.5px] font-semibold text-[var(--text-primary)]">
                            {wf.name}
                          </h3>
                          <p className="mt-1 text-xs text-[var(--text-secondary)]">
                            {wf.description}
                          </p>
                        </div>
                        <span className="rounded-full bg-[var(--bg-elevated)] px-2.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)]">
                          v{wf.current_version}
                        </span>
                      </div>

                      <div className="mt-3 flex flex-wrap items-center gap-2 text-[11px] text-[var(--text-muted)]">
                        <span className="inline-flex items-center gap-1 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] px-2.5 py-0.5 capitalize">
                          <Clock className="h-3 w-3" />
                          {wf.trigger_kind}
                          {wf.schedule_cron ? ` · ${wf.schedule_cron}` : ""}
                        </span>
                        <span
                          className={`rounded-full px-2 py-0.5 text-[10.5px] font-medium ${
                            wf.enabled
                              ? "bg-emerald-500/12 text-emerald-700 dark:text-emerald-300"
                              : "bg-[var(--bg-elevated)] text-[var(--text-muted)]"
                          }`}
                        >
                          {wf.enabled ? "Active" : "Paused"}
                        </span>
                      </div>
                    </div>

                    <div className="mt-4 flex items-center justify-between border-t border-[var(--border-subtle)] pt-3">
                      <span className="text-[11px] text-[var(--text-muted)]">
                        {(runs[wf.id]?.length ?? 0) > 0
                          ? `Last run: ${runs[wf.id]?.[0]?.status}`
                          : "Ready to run"}
                      </span>
                      <button
                        type="button"
                        onClick={() => void handleRun(wf.id)}
                        className="inline-flex items-center gap-1.5 rounded-full bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90"
                      >
                        <Play className="h-3 w-3" />
                        Run Now
                      </button>
                    </div>

                    {(runs[wf.id] ?? []).slice(0, 2).map((r) => (
                      <div
                        key={r.id}
                        className="mt-2 rounded-2xl bg-[var(--bg-app)] px-3 py-2 text-[11px] text-[var(--text-secondary)]"
                      >
                        <span className="font-medium capitalize">{r.status}:</span>{" "}
                        {r.output_summary}
                      </div>
                    ))}
                  </article>
                ))}
              </div>
            </AsyncView>
          </div>
        </div>
      )}
    </div>
  );
}
