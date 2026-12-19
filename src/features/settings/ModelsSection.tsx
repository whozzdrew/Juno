import { useCallback, useEffect, useState } from "react";
import { Plus, Star, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ToggleRow } from "@/features/settings/GeneralAppearanceSections";
import { ipc, toAppError } from "@/lib/ipc";
import type { AppError, ModelRecord, ProviderRecord, RouterConfig } from "@/types/ipc";

export function ModelsSection() {
  const [providers, setProviders] = useState<ProviderRecord[]>([]);
  const [models, setModels] = useState<ModelRecord[]>([]);
  const [router, setRouter] = useState<RouterConfig | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const [providerId, setProviderId] = useState("");
  const [modelKey, setModelKey] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [contextWindow, setContextWindow] = useState("128000");
  const [supportsTools, setSupportsTools] = useState(true);
  const [supportsVision, setSupportsVision] = useState(false);
  const [supportsReasoning, setSupportsReasoning] = useState(false);
  const [maxCostInput, setMaxCostInput] = useState("");

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [p, m, r] = await Promise.all([
        ipc.listProviders(),
        ipc.listModels(),
        ipc.getRouterConfig(),
      ]);
      setProviders(p);
      setModels(m);
      setRouter(r);
      setMaxCostInput(r.max_cost_per_mtok !== null ? String(r.max_cost_per_mtok) : "");
      if (!providerId && p[0]) setProviderId(p[0].id);
    } catch (err) {
      setError(toAppError(err));
    } finally {
      setLoading(false);
    }
  }, [providerId]);

  useEffect(() => {
    let cancelled = false;
    Promise.all([ipc.listProviders(), ipc.listModels(), ipc.getRouterConfig()])
      .then(([p, m, r]) => {
        if (!cancelled) {
          setProviders(p);
          setModels(m);
          setRouter(r);
          setMaxCostInput(r.max_cost_per_mtok !== null ? String(r.max_cost_per_mtok) : "");
          setProviderId((prev) => prev || (p[0]?.id ?? ""));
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

  const handleAddManual = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!providerId) return;
    setStatus(null);
    try {
      const ctxNum = Number.parseInt(contextWindow, 10);
      await ipc.addManualModel({
        provider_id: providerId,
        model_key: modelKey.trim(),
        display_name: displayName.trim() || modelKey.trim(),
        context_window: Number.isFinite(ctxNum) && ctxNum > 0 ? ctxNum : null,
        supports_tools: supportsTools,
        supports_vision: supportsVision,
        supports_reasoning: supportsReasoning,
        supports_streaming: true,
        supports_structured_output: true,
        input_cost_per_mtok: null,
        output_cost_per_mtok: null,
      });
      setModelKey("");
      setDisplayName("");
      setStatus("Manual model saved.");
      await load();
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleSetDefault = async (modelId: string) => {
    try {
      await ipc.setDefaultModel(modelId);
      setStatus("Default model updated.");
      await load();
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleSaveRouter = async (nextPreferLocal: boolean, nextMaxCostRaw: string) => {
    if (!router) return;
    const trimmed = nextMaxCostRaw.trim();
    const parsed = trimmed === "" ? null : Number(trimmed);
    if (parsed !== null && (!Number.isFinite(parsed) || parsed < 0)) {
      setStatus("Max cost per MTok must be a non-negative number.");
      return;
    }
    try {
      const saved = await ipc.saveRouterConfig(
        router.default_model_id,
        router.fallback_chain,
        nextPreferLocal,
        parsed,
      );
      setRouter(saved);
      setStatus("Model router preferences saved.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const providerName = (pid: string) =>
    providers.find((p) => p.id === pid)?.display_name ?? pid;

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Models & Routing</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Manage discovered or manual models, expose real capability flags, and configure fallback
          routing preferences.
        </p>
      </div>

      <AsyncView
        state={loading ? "loading" : error ? "error" : "ready"}
        error={error}
        onRetry={() => void load()}
      >
        <div className="space-y-5">
          {router && (
            <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5 divide-y divide-[var(--border-subtle)]">
              <ToggleRow
                label="Prefer local models (e.g. Ollama)"
                description="Boost loopback/Ollama models during automatic routing when they meet required capabilities."
                checked={router.prefer_local}
                onChange={(next) => void handleSaveRouter(next, maxCostInput)}
              />
              <div className="flex flex-wrap items-center justify-between gap-3 py-3.5">
                <div>
                  <p className="text-[13px] font-medium text-[var(--text-primary)]">
                    Max output price ($ / 1M tokens)
                  </p>
                  <p className="text-xs text-[var(--text-secondary)]">
                    Auto-router skips priced models above this cap (leave blank for no cap).
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    type="number"
                    min="0"
                    step="0.01"
                    value={maxCostInput}
                    onChange={(e) => setMaxCostInput(e.target.value)}
                    placeholder="No cap"
                    aria-label="Max output price per million tokens"
                    className="w-28 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-right font-mono text-xs text-[var(--text-primary)]"
                  />
                  <button
                    type="button"
                    onClick={() => void handleSaveRouter(router.prefer_local, maxCostInput)}
                    className="rounded-lg bg-[var(--accent)] px-3 py-1 text-xs font-medium text-[var(--accent-ink)]"
                  >
                    Save
                  </button>
                </div>
              </div>
            </div>
          )}

          {providers.length > 0 && (
            <form
              onSubmit={(e) => void handleAddManual(e)}
              className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-3"
            >
              <p className="text-xs font-medium text-[var(--text-primary)]">Add manual model</p>
              <div className="grid gap-3 sm:grid-cols-2">
                <label className="text-xs text-[var(--text-secondary)]">
                  Provider
                  <select
                    value={providerId}
                    onChange={(e) => setProviderId(e.target.value)}
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  >
                    {providers.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.display_name}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  Model ID (API key name)
                  <input
                    type="text"
                    required
                    value={modelKey}
                    onChange={(e) => setModelKey(e.target.value)}
                    placeholder="e.g. llama3.2:latest or gpt-4o"
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
                  />
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  Display name
                  <input
                    type="text"
                    value={displayName}
                    onChange={(e) => setDisplayName(e.target.value)}
                    placeholder="Friendly label"
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  />
                </label>
                <label className="text-xs text-[var(--text-secondary)]">
                  Context window (tokens)
                  <input
                    type="number"
                    min="512"
                    value={contextWindow}
                    onChange={(e) => setContextWindow(e.target.value)}
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 font-mono text-xs text-[var(--text-primary)]"
                  />
                </label>
              </div>
              <div className="flex flex-wrap items-center gap-4 text-xs text-[var(--text-secondary)]">
                <label className="inline-flex items-center gap-1.5">
                  <input
                    type="checkbox"
                    checked={supportsTools}
                    onChange={(e) => setSupportsTools(e.target.checked)}
                  />
                  Tools
                </label>
                <label className="inline-flex items-center gap-1.5">
                  <input
                    type="checkbox"
                    checked={supportsVision}
                    onChange={(e) => setSupportsVision(e.target.checked)}
                  />
                  Vision
                </label>
                <label className="inline-flex items-center gap-1.5">
                  <input
                    type="checkbox"
                    checked={supportsReasoning}
                    onChange={(e) => setSupportsReasoning(e.target.checked)}
                  />
                  Reasoning
                </label>
                <button
                  type="submit"
                  className="ml-auto inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
                >
                  <Plus className="h-3.5 w-3.5" />
                  Add model
                </button>
              </div>
            </form>
          )}

          {status && (
            <p role="status" className="text-xs text-[var(--text-secondary)]">
              {status}
            </p>
          )}

          {models.length === 0 ? (
            <p className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5 py-8 text-center text-xs text-[var(--text-muted)]">
              No models discovered yet. Connect a provider and click &ldquo;Test &amp; discover&rdquo; or
              add a manual model above.
            </p>
          ) : (
            <div className="overflow-hidden rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)]">
              <ul className="divide-y divide-[var(--border-subtle)]">
                {models.map((m) => (
                  <li key={m.id} className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-xs">
                    <div className="min-w-0">
                      <p className="font-medium text-[var(--text-primary)]">
                        {m.display_name}{" "}
                        <span className="font-mono text-[10.5px] text-[var(--text-muted)]">
                          ({providerName(m.provider_id)})
                        </span>
                      </p>
                      <div className="mt-1 flex flex-wrap gap-1.5 font-mono text-[10px] text-[var(--text-secondary)]">
                        <span>{m.model_key}</span>
                        {m.context_window && <span>· {Math.round(m.context_window / 1000)}k ctx</span>}
                        {m.supports_tools && <span>· tools</span>}
                        {m.supports_vision && <span>· vision</span>}
                        {m.supports_reasoning && <span>· reasoning</span>}
                        <span>· price: {m.pricing_source}</span>
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void handleSetDefault(m.id)}
                        className={
                          m.is_default
                            ? "inline-flex items-center gap-1 rounded-md bg-[var(--accent)] px-2 py-1 text-[11px] font-medium text-[var(--accent-ink)]"
                            : "inline-flex items-center gap-1 rounded-md border border-[var(--border-strong)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                        }
                      >
                        <Star className="h-3 w-3" />
                        {m.is_default ? "Default" : "Set default"}
                      </button>
                      <button
                        type="button"
                        aria-label={`Delete model ${m.display_name}`}
                        onClick={() => void ipc.deleteModel(m.id).then(load)}
                        className="rounded-md border border-[var(--border-subtle)] p-1 text-[var(--text-muted)] hover:border-[var(--danger)] hover:text-[var(--danger)]"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      </AsyncView>
    </div>
  );
}
