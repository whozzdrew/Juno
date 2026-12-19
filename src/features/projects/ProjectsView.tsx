import { useCallback, useEffect, useState } from "react";
import { Archive, FolderPlus, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { formatTimestamp } from "@/lib/utils";
import type { AppError, ProjectRecord } from "@/types/ipc";

export function ProjectsView() {
  const [projects, setProjects] = useState<ProjectRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [instructions, setInstructions] = useState("");
  const [budget, setBudget] = useState("");

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setProjects(await ipc.listProjects(true));
    } catch (err) {
      setError(toAppError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listProjects(true)
      .then((list) => {
        if (!cancelled) {
          setProjects(list);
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

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    setStatus(null);
    const parsedBudget = budget.trim() === "" ? null : Number(budget);
    if (parsedBudget !== null && (!Number.isFinite(parsedBudget) || parsedBudget < 0)) {
      setStatus("Budget must be a non-negative number.");
      return;
    }
    try {
      await ipc.createProject({
        name: name.trim(),
        description: description.trim(),
        custom_instructions: instructions.trim() || null,
        budget_limit_usd: parsedBudget,
      });
      setName("");
      setDescription("");
      setInstructions("");
      setBudget("");
      setStatus("Project workspace created.");
      await load();
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl px-6 py-8 space-y-6">
      <div>
        <h2 className="text-lg font-semibold tracking-tight text-[var(--text-primary)]">Projects</h2>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Scoped workspaces for conversations, instructions, memory boundaries, and budgets.
        </p>
      </div>

      <form
        onSubmit={(e) => void handleCreate(e)}
        className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-3"
      >
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="text-xs text-[var(--text-secondary)]">
            Project name
            <input
              type="text"
              required
              maxLength={100}
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Juno Desktop"
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            Budget limit (USD, optional)
            <input
              type="number"
              min="0"
              step="0.5"
              value={budget}
              onChange={(e) => setBudget(e.target.value)}
              placeholder="No limit"
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)] sm:col-span-2">
            Description
            <input
              type="text"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Short summary of this workspace"
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)] sm:col-span-2">
            Custom instructions (optional)
            <textarea
              rows={2}
              value={instructions}
              onChange={(e) => setInstructions(e.target.value)}
              placeholder="Shared system guidance for conversations inside this project"
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </label>
        </div>
        <div className="flex justify-end">
          <button
            type="submit"
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
          >
            <FolderPlus className="h-3.5 w-3.5" />
            Create project
          </button>
        </div>
      </form>

      {status && (
        <p role="status" className="text-xs text-[var(--text-secondary)]">
          {status}
        </p>
      )}

      <AsyncView
        state={loading ? "loading" : error ? "error" : projects.length === 0 ? "empty" : "ready"}
        error={error}
        onRetry={() => void load()}
        emptyTitle="No projects yet"
        emptyDescription="Create a project above to organize conversations, custom instructions, and scoped memory."
      >
        <div className="grid gap-3 md:grid-cols-2">
          {projects.map((p) => (
            <div
              key={p.id}
              className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 flex flex-col justify-between gap-3"
            >
              <div>
                <div className="flex items-start justify-between gap-2">
                  <h3 className="text-sm font-medium text-[var(--text-primary)]">
                    {p.name}
                    {p.archived_at && (
                      <span className="ml-2 rounded border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]">
                        archived
                      </span>
                    )}
                  </h3>
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      aria-label={p.archived_at ? `Restore ${p.name}` : `Archive ${p.name}`}
                      onClick={() =>
                        void ipc
                          .updateProject({ id: p.id, archived: !p.archived_at })
                          .then(load)
                      }
                      className="rounded p-1 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                    >
                      <Archive className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      aria-label={`Delete ${p.name}`}
                      onClick={() => void ipc.deleteProject(p.id).then(load)}
                      className="rounded p-1 text-[var(--text-muted)] hover:text-[var(--danger)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
                {p.description && (
                  <p className="mt-1 text-xs text-[var(--text-secondary)]">{p.description}</p>
                )}
                {p.custom_instructions && (
                  <p className="mt-2 rounded-lg bg-[var(--bg-app)] p-2 text-[11px] text-[var(--text-secondary)] line-clamp-2">
                    {p.custom_instructions}
                  </p>
                )}
              </div>
              <div className="flex items-center justify-between text-[10.5px] text-[var(--text-muted)]">
                <span>
                  {p.budget_limit_usd !== null ? `Budget: $${p.budget_limit_usd.toFixed(2)}` : "No budget cap"}
                </span>
                <span>Updated {formatTimestamp(p.updated_at)}</span>
              </div>
            </div>
          ))}
        </div>
      </AsyncView>
    </div>
  );
}
