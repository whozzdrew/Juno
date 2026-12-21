import { useEffect, useState } from "react";
import { BookOpen, Globe, Plus } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  ResearchClaimRecord,
  ResearchSessionRecord,
  ResearchSourceRecord,
} from "@/types/ipc";

export function ResearchView() {
  const [sessions, setSessions] = useState<ResearchSessionRecord[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [sources, setSources] = useState<ResearchSourceRecord[]>([]);
  const [claims, setClaims] = useState<ResearchClaimRecord[]>([]);
  const [topic, setTopic] = useState("");
  const [sourceUrl, setSourceUrl] = useState("");
  const [claimText, setClaimText] = useState("");
  const [claimSourceId, setClaimSourceId] = useState<string>("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listResearchSessions()
      .then((list) => {
        if (cancelled) return;
        setSessions(list);
        if (list[0]) setSelectedId(list[0].id);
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

  useEffect(() => {
    if (!selectedId) return;
    let cancelled = false;
    Promise.all([ipc.listResearchSources(selectedId), ipc.listResearchClaims(selectedId)])
      .then(([s, c]) => {
        if (!cancelled) {
          setSources(s);
          setClaims(c);
          if (s[0]) setClaimSourceId(s[0].id);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [selectedId]);

  const handleCreateSession = async () => {
    if (!topic.trim()) return;
    try {
      const s = await ipc.createResearchSession(topic.trim());
      setSessions((prev) => [s, ...prev]);
      setSelectedId(s.id);
      setTopic("");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleIngestUrl = async () => {
    if (!selectedId || !sourceUrl.trim()) return;
    setStatus(null);
    try {
      const src = await ipc.ingestResearchUrl(selectedId, sourceUrl.trim());
      setSources((prev) => [src, ...prev]);
      setClaimSourceId(src.id);
      setSourceUrl("");
      setStatus(`Fetched & hashed real source: ${src.title}`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleAddClaim = async () => {
    if (!selectedId || !claimText.trim()) return;
    setStatus(null);
    try {
      const kind = claimSourceId ? "sourced_fact" : "hypothesis";
      const rec = await ipc.addResearchClaim(
        selectedId,
        claimSourceId || null,
        kind,
        claimText.trim(),
      );
      setClaims((prev) => [...prev, rec]);
      setClaimText("");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5 p-6">
      <div>
        <h2 className="text-lg font-semibold text-[var(--text-primary)]">Research Engine</h2>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Evidence-first research workspace: every sourced fact is enforced at the database layer to
          link to a real fetched & hashed URL (never invented citations).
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

      <div className="flex gap-2">
        <input
          type="text"
          value={topic}
          onChange={(e) => setTopic(e.target.value)}
          placeholder="New research topic…"
          className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
        />
        <button
          type="button"
          onClick={() => void handleCreateSession()}
          className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
        >
          <Plus className="h-3.5 w-3.5" />
          New Session
        </button>
      </div>

      <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
        {sessions.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {sessions.map((s) => (
              <button
                key={s.id}
                type="button"
                onClick={() => setSelectedId(s.id)}
                className={`rounded-lg border px-3 py-1 text-xs ${
                  selectedId === s.id
                    ? "border-[var(--accent)] bg-[var(--bg-elevated)] text-[var(--text-primary)]"
                    : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                }`}
              >
                <BookOpen className="mr-1 inline h-3 w-3" />
                {s.topic}
              </button>
            ))}
          </div>
        )}

        {selectedId && (
          <div className="grid gap-5 md:grid-cols-2">
            <div className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                Verified Fetched Sources ({sources.length})
              </h3>
              <div className="flex gap-2">
                <input
                  type="url"
                  value={sourceUrl}
                  onChange={(e) => setSourceUrl(e.target.value)}
                  placeholder="https://…"
                  className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                />
                <button
                  type="button"
                  onClick={() => void handleIngestUrl()}
                  className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]"
                >
                  <Globe className="h-3 w-3" />
                  Fetch
                </button>
              </div>
              <ul className="space-y-2">
                {sources.map((src) => (
                  <li
                    key={src.id}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-2.5 text-xs"
                  >
                    <p className="font-medium text-[var(--text-primary)]">{src.title}</p>
                    <p className="truncate font-mono text-[10px] text-[var(--text-muted)]">
                      {src.url}
                    </p>
                  </li>
                ))}
              </ul>
            </div>

            <div className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                Claims & Citations ({claims.length})
              </h3>
              <select
                value={claimSourceId}
                onChange={(e) => setClaimSourceId(e.target.value)}
                className="w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
              >
                <option value="">No source (records as unverified hypothesis)</option>
                {sources.map((src) => (
                  <option key={src.id} value={src.id}>
                    Cite: {src.title}
                  </option>
                ))}
              </select>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={claimText}
                  onChange={(e) => setClaimText(e.target.value)}
                  placeholder="Record a cited fact or hypothesis…"
                  className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
                />
                <button
                  type="button"
                  onClick={() => void handleAddClaim()}
                  className="rounded-lg bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]"
                >
                  Add
                </button>
              </div>
              <ul className="space-y-1.5">
                {claims.map((c) => (
                  <li
                    key={c.id}
                    className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-2.5 text-xs"
                  >
                    <span className="font-mono text-[10px] uppercase text-[var(--text-muted)]">
                      [{c.claim_kind}]
                    </span>{" "}
                    <span className="text-[var(--text-primary)]">{c.statement}</span>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        )}
      </AsyncView>
    </div>
  );
}
