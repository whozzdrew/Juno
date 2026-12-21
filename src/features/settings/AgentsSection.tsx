import { useEffect, useState } from "react";
import { Bot } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ToggleRow } from "@/features/settings/GeneralAppearanceSections";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type { AgentDefaultsSettings, AppError } from "@/types/ipc";

export function AgentsSection() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const [settings, setSettings] = useState<AgentDefaultsSettings | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .getAgentDefaults()
      .then((res) => {
        if (!cancelled) {
          setSettings(res);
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

  const persist = async (next: AgentDefaultsSettings) => {
    setSettings(next);
    setStatus(null);
    try {
      const saved = await ipc.saveAgentDefaults(next);
      setSettings(saved);
      setStatus("Agent defaults saved.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">Agents</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Default execution limits, token caps, and USD budget circuit breakers for newly created
            agents.
          </p>
        </div>
        <button
          type="button"
          onClick={() => setActiveNav("agents")}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
        >
          <Bot className="h-3.5 w-3.5" />
          Open Agent Studio
        </button>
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
        {settings && (
          <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
            <div className="grid gap-3 py-4 sm:grid-cols-3">
              <label className="text-xs text-[var(--text-secondary)]">
                Default max steps
                <input
                  type="number"
                  min={1}
                  max={50}
                  value={settings.default_max_steps}
                  onChange={(e) =>
                    void persist({
                      ...settings,
                      default_max_steps: Math.max(1, Math.min(50, Number(e.target.value) || 8)),
                    })
                  }
                  className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
              </label>
              <label className="text-xs text-[var(--text-secondary)]">
                Default max tokens / run
                <input
                  type="number"
                  min={512}
                  max={500000}
                  step={512}
                  value={settings.default_max_tokens_per_run}
                  onChange={(e) =>
                    void persist({
                      ...settings,
                      default_max_tokens_per_run: Math.max(
                        512,
                        Number(e.target.value) || 16000,
                      ),
                    })
                  }
                  className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
              </label>
              <label className="text-xs text-[var(--text-secondary)]">
                Default budget cap (USD)
                <input
                  type="number"
                  min={0}
                  step={0.05}
                  value={settings.default_budget_limit_usd ?? ""}
                  placeholder="No cap"
                  onChange={(e) => {
                    const v = e.target.value.trim();
                    void persist({
                      ...settings,
                      default_budget_limit_usd: v === "" ? null : Math.max(0, Number(v) || 0),
                    });
                  }}
                  className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
              </label>
            </div>
            <ToggleRow
              label="Require approval for mutating agent tools"
              description="Enforces ApprovalQueue confirmation before agents execute external or state-mutating tool actions."
              checked={settings.require_approval_for_mutating_tools}
              onChange={(next) =>
                void persist({ ...settings, require_approval_for_mutating_tools: next })
              }
            />
          </div>
        )}
      </AsyncView>
    </div>
  );
}
