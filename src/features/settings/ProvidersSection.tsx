import { useCallback, useEffect, useState } from "react";
import { Activity, KeyRound, Plus, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { cn, formatTimestamp } from "@/lib/utils";
import type { AppError, ProviderKind, ProviderRecord } from "@/types/ipc";

const PROVIDER_KINDS: { kind: ProviderKind; label: string; defaultUrl: string; needsKey: boolean }[] = [
  { kind: "openai", label: "OpenAI", defaultUrl: "https://api.openai.com/v1", needsKey: true },
  { kind: "anthropic", label: "Anthropic", defaultUrl: "https://api.anthropic.com", needsKey: true },
  { kind: "gemini", label: "Google Gemini", defaultUrl: "https://generativelanguage.googleapis.com/v1beta", needsKey: true },
  { kind: "openrouter", label: "OpenRouter", defaultUrl: "https://openrouter.ai/api/v1", needsKey: true },
  { kind: "nvidia_nim", label: "NVIDIA NIM", defaultUrl: "https://integrate.api.nvidia.com/v1", needsKey: true },
  { kind: "ollama", label: "Ollama (Local)", defaultUrl: "http://127.0.0.1:11434", needsKey: false },
  { kind: "custom_openai", label: "Custom OpenAI-Compatible", defaultUrl: "", needsKey: false },
];

export function ProvidersSection() {
  const [providers, setProviders] = useState<ProviderRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [testingId, setTestingId] = useState<string | null>(null);

  const [kind, setKind] = useState<ProviderKind>("ollama");
  const [displayName, setDisplayName] = useState("Ollama Local");
  const [baseUrl, setBaseUrl] = useState("http://127.0.0.1:11434");
  const [apiKey, setApiKey] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setProviders(await ipc.listProviders());
    } catch (err) {
      setError(toAppError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listProviders()
      .then((list) => {
        if (!cancelled) {
          setProviders(list);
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

  const handleKindChange = (next: ProviderKind) => {
    setKind(next);
    const meta = PROVIDER_KINDS.find((p) => p.kind === next);
    if (meta) {
      setDisplayName(meta.label);
      setBaseUrl(meta.defaultUrl);
    }
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setStatus(null);
    setSubmitting(true);
    try {
      const created = await ipc.createProvider({
        kind,
        display_name: displayName.trim(),
        base_url: baseUrl.trim() || null,
        api_key: apiKey.trim() || null,
      });
      setApiKey("");
      setStatus(`Added ${created.display_name}. API keys stay exclusively in OS Keychain.`);
      await load();
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setSubmitting(false);
    }
  };

  const handleTest = async (id: string) => {
    setTestingId(id);
    setStatus(null);
    try {
      const res = await ipc.testProviderConnection(id);
      if (res.error) {
        setStatus(`Health check failed: ${res.error}`);
      } else {
        setStatus(
          `Healthy (${res.latency_ms ?? 0} ms) — discovered ${res.discovered_models} model${res.discovered_models === 1 ? "" : "s"}.`,
        );
      }
      await load();
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setTestingId(null);
    }
  };

  const handleDelete = async (id: string, name: string) => {
    setStatus(null);
    try {
      await ipc.deleteProvider(id);
      setStatus(`Removed ${name} and deleted its Keychain entry.`);
      await load();
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const selectedMeta = PROVIDER_KINDS.find((p) => p.kind === kind);

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">AI Providers</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Connect cloud or local model providers. API keys are write-only and stored exclusively in
          the macOS Keychain — never in SQLite, logs, or frontend state.
        </p>
      </div>

      <form
        onSubmit={(e) => void handleCreate(e)}
        className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-3"
      >
        <p className="text-xs font-medium text-[var(--text-primary)]">Add provider</p>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="text-xs text-[var(--text-secondary)]">
            Provider type
            <select
              value={kind}
              onChange={(e) => handleKindChange(e.target.value as ProviderKind)}
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            >
              {PROVIDER_KINDS.map((p) => (
                <option key={p.kind} value={p.kind}>
                  {p.label}
                </option>
              ))}
            </select>
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            Display name
            <input
              type="text"
              required
              maxLength={80}
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            Base URL
            <input
              type="url"
              value={baseUrl}
              onChange={(e) => setBaseUrl(e.target.value)}
              placeholder="https://api.example.com/v1"
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
            />
          </label>
          <label className="text-xs text-[var(--text-secondary)]">
            API key {selectedMeta?.needsKey ? "(required, Keychain)" : "(optional)"}
            <input
              type="password"
              autoComplete="off"
              value={apiKey}
              onChange={(e) => setApiKey(e.target.value)}
              placeholder={selectedMeta?.needsKey ? "sk-..." : "Leave blank for local Ollama"}
              className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
            />
          </label>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
          <span className="text-[11px] text-[var(--text-muted)]">
            When Local-only mode is on (Settings → Privacy), only loopback endpoints are allowed.
          </span>
          <button
            type="submit"
            disabled={submitting}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" />
            Add provider
          </button>
        </div>
      </form>

      {status && (
        <p role="status" className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]">
          {status}
        </p>
      )}

      <AsyncView
        state={loading ? "loading" : error ? "error" : providers.length === 0 ? "empty" : "ready"}
        error={error}
        onRetry={() => void load()}
        emptyTitle="No AI providers connected"
        emptyDescription="Add OpenAI, Anthropic, Gemini, OpenRouter, NVIDIA NIM, Ollama, or a custom OpenAI-compatible endpoint above to start chatting."
      >
        <ul className="space-y-2.5">
          {providers.map((p) => (
            <li
              key={p.id}
              className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
            >
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span
                      className={cn(
                        "h-2 w-2 rounded-full",
                        p.health_status === "healthy"
                          ? "bg-[var(--success)]"
                          : p.health_status === "unknown"
                            ? "bg-[var(--text-muted)]"
                            : "bg-[var(--danger)]",
                      )}
                    />
                    <span className="text-sm font-medium text-[var(--text-primary)]">
                      {p.display_name}
                    </span>
                    <span className="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
                      {p.kind}
                    </span>
                  </div>
                  <p className="mt-1 font-mono text-[11px] text-[var(--text-secondary)] break-all">
                    {p.base_url}
                  </p>
                  <div className="mt-1.5 flex flex-wrap items-center gap-3 text-[11px] text-[var(--text-muted)]">
                    <span className="inline-flex items-center gap-1">
                      <KeyRound className="h-3 w-3" />
                      {p.has_secret
                        ? p.secret_last4
                          ? `Keychain ••••${p.secret_last4}`
                          : "Keychain stored"
                        : "No key"}
                    </span>
                    <span>Status: {p.health_status}</span>
                    {p.last_latency_ms !== null && <span>{p.last_latency_ms} ms</span>}
                    {p.last_checked_at && <span>Checked {formatTimestamp(p.last_checked_at)}</span>}
                  </div>
                  {p.last_error && (
                    <p className="mt-1.5 text-[11px] text-[var(--danger)]">{p.last_error}</p>
                  )}
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={testingId === p.id}
                    onClick={() => void handleTest(p.id)}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
                  >
                    <Activity className="h-3.5 w-3.5" />
                    {testingId === p.id ? "Testing…" : "Test & discover"}
                  </button>
                  <button
                    type="button"
                    aria-label={`Delete ${p.display_name}`}
                    onClick={() => void handleDelete(p.id, p.display_name)}
                    className="rounded-lg border border-[var(--border-subtle)] p-1.5 text-[var(--text-muted)] hover:border-[var(--danger)] hover:text-[var(--danger)]"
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
