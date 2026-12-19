import { useCallback, useEffect, useState } from "react";
import { Download, Plus, Search, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { formatTimestamp } from "@/lib/utils";
import type { AppError, MemoryRecord } from "@/types/ipc";

const SCOPES = ["all", "global", "project", "agent", "conversation"] as const;
const KINDS = [
  "preference",
  "project_context",
  "conversation_context",
  "agent_memory",
  "decision",
  "instruction",
  "document",
  "research",
  "note",
  "contact",
  "task",
] as const;

export function MemoryView() {
  const [memories, setMemories] = useState<MemoryRecord[]>([]);
  const [scopeFilter, setScopeFilter] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const [title, setTitle] = useState("");
  const [content, setContent] = useState("");
  const [scope, setScope] = useState("global");
  const [kind, setKind] = useState("preference");

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await ipc.listMemories(
        scopeFilter === "all" ? undefined : scopeFilter,
        undefined,
        searchQuery.trim() || undefined,
        100,
      );
      setMemories(list);
    } catch (err) {
      setError(toAppError(err));
    } finally {
      setLoading(false);
    }
  }, [scopeFilter, searchQuery]);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listMemories(
        scopeFilter === "all" ? undefined : scopeFilter,
        undefined,
        searchQuery.trim() || undefined,
        100,
      )
      .then((list) => {
        if (!cancelled) {
          setMemories(list);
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
  }, [scopeFilter, searchQuery]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;
    setStatus(null);
    try {
      await ipc.createMemory({
        scope,
        kind,
        title: title.trim(),
        content: content.trim(),
      });
      setTitle("");
      setContent("");
      setStatus("Memory saved and indexed in SQLite FTS5.");
      await load();
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleExport = async () => {
    try {
      const json = await ipc.exportMemoriesJson();
      await navigator.clipboard?.writeText(json);
      setStatus("Copied exported memory JSON to clipboard.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl px-6 py-8 space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight text-[var(--text-primary)]">Memory</h2>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Transparent FTS5-indexed persistent memory. Relevant items are retrieved per prompt —
            never blindly injected.
          </p>
        </div>
        <button
          type="button"
          onClick={() => void handleExport()}
          className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
        >
          <Download className="h-3.5 w-3.5" />
          Export JSON
        </button>
      </div>

      <form
        onSubmit={(e) => void handleCreate(e)}
        className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-3"
      >
        <div className="grid gap-3 sm:grid-cols-3">
          <label className="text-xs text-[var(--text-secondary)] sm:col-span-1">
            Title
            <input
              type="text"
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="e.g. Coding style"
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            Scope
            <select
              value={scope}
              onChange={(e) => setScope(e.target.value)}
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            >
              {SCOPES.filter((s) => s !== "all").map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))}
            </select>
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            Kind
            <select
              value={kind}
              onChange={(e) => setKind(e.target.value)}
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            >
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {k.replaceAll("_", " ")}
                </option>
              ))}
            </select>
          </label>
          <label className="text-xs text-[var(--text-secondary)] sm:col-span-3">
            Content
            <textarea
              rows={2}
              value={content}
              onChange={(e) => setContent(e.target.value)}
              placeholder="Concise fact, preference, or project decision…"
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </label>
        </div>
        <div className="flex justify-end">
          <button
            type="submit"
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
          >
            <Plus className="h-3.5 w-3.5" />
            Add memory
          </button>
        </div>
      </form>

      <div className="flex flex-wrap items-center gap-2">
        <div className="flex items-center gap-2 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2.5 py-1.5 flex-1 min-w-[200px]">
          <Search className="h-3.5 w-3.5 text-[var(--text-muted)]" />
          <input
            type="text"
            aria-label="Search memories"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search memories (FTS5)…"
            className="w-full bg-transparent text-xs text-[var(--text-primary)] focus:outline-none"
          />
        </div>
        <select
          aria-label="Filter memory scope"
          value={scopeFilter}
          onChange={(e) => setScopeFilter(e.target.value)}
          className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
        >
          {SCOPES.map((s) => (
            <option key={s} value={s}>
              {s === "all" ? "All scopes" : s}
            </option>
          ))}
        </select>
      </div>

      {status && (
        <p role="status" className="text-xs text-[var(--text-secondary)]">
          {status}
        </p>
      )}

      <AsyncView
        state={loading ? "loading" : error ? "error" : memories.length === 0 ? "empty" : "ready"}
        error={error}
        onRetry={() => void load()}
        emptyTitle="No memory entries"
        emptyDescription="Add preferences, decisions, or project context above. Juno retrieves only relevant enabled entries when chatting."
      >
        <ul className="space-y-2.5">
          {memories.map((m) => (
            <li
              key={m.id}
              className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
            >
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-medium text-[var(--text-primary)]">{m.title}</span>
                    <span className="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
                      {m.scope}
                    </span>
                    <span className="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
                      {m.kind}
                    </span>
                  </div>
                  <p className="mt-1.5 text-xs leading-relaxed text-[var(--text-secondary)] whitespace-pre-wrap">
                    {m.is_encrypted ? "[Encrypted content — excluded from plaintext search]" : m.content}
                  </p>
                  <p className="mt-2 text-[10.5px] text-[var(--text-muted)]">
                    Updated {formatTimestamp(m.updated_at)}
                  </p>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    aria-pressed={m.enabled}
                    onClick={() =>
                      void ipc.updateMemory({ id: m.id, enabled: !m.enabled }).then(load)
                    }
                    className="rounded-md border border-[var(--border-strong)] px-2 py-1 text-[10.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  >
                    {m.enabled ? "Enabled" : "Disabled"}
                  </button>
                  <button
                    type="button"
                    aria-label={`Delete memory ${m.title}`}
                    onClick={() => void ipc.deleteMemory(m.id).then(load)}
                    className="rounded-md border border-[var(--border-subtle)] p-1 text-[var(--text-muted)] hover:border-[var(--danger)] hover:text-[var(--danger)]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            </li>
          ))}
        </ul>
      </AsyncView>
    </div>
  );
}
