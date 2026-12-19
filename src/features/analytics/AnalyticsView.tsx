import { useCallback, useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type { AnalyticsSummary, AppError } from "@/types/ipc";

function formatUsd(amount: number): string {
  return `$${amount.toFixed(4)}`;
}

export function AnalyticsView() {
  const [range, setRange] = useState<"all" | "24h" | "7d" | "30d">("all");
  const [data, setData] = useState<AnalyticsSummary | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);

  const [tick, setTick] = useState(0);

  const computeSince = (r: "all" | "24h" | "7d" | "30d"): string | undefined => {
    const now = Date.now();
    if (r === "24h") return new Date(now - 86_400_000).toISOString();
    if (r === "7d") return new Date(now - 7 * 86_400_000).toISOString();
    if (r === "30d") return new Date(now - 30 * 86_400_000).toISOString();
    return undefined;
  };

  useEffect(() => {
    let cancelled = false;
    const sinceIso = computeSince(range);
    ipc
      .getAnalyticsSummary(sinceIso)
      .then((res) => {
        if (!cancelled) {
          setData(res);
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
  }, [range, tick]);

  const load = useCallback(() => {
    setLoading(true);
    setError(null);
    setTick((t) => t + 1);
  }, []);

  const viewState = loading
    ? "loading"
    : error
      ? "error"
      : !data || data.total_events === 0
        ? "empty"
        : "ready";

  return (
    <div className="mx-auto max-w-5xl px-6 py-8 space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <h2 className="text-lg font-semibold tracking-tight text-[var(--text-primary)]">
            Analytics
          </h2>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Real SQLite aggregations over <span className="font-mono">usage_events</span>. Costs
            distinguish confirmed provider billing from estimates and unknown pricing.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <div
            className="inline-flex rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-0.5"
            role="group"
            aria-label="Date range"
          >
            {(["24h", "7d", "30d", "all"] as const).map((r) => (
              <button
                key={r}
                type="button"
                aria-pressed={range === r}
                onClick={() => {
                  if (r !== range) {
                    setLoading(true);
                    setError(null);
                    setData(null);
                    setRange(r);
                  }
                }}
                className={
                  range === r
                    ? "rounded-md bg-[var(--bg-elevated)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-primary)]"
                    : "rounded-md px-2.5 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }
              >
                {r === "all" ? "All time" : r}
              </button>
            ))}
          </div>
          <button
            type="button"
            onClick={() => void load()}
            aria-label="Refresh analytics"
            className="inline-flex items-center rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1.5 text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]"
          >
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Zero-verified summary strip (never fabricated numbers) */}
      <div className="grid grid-cols-2 gap-px overflow-hidden rounded-xl border border-[var(--border-subtle)] bg-[var(--border-subtle)] md:grid-cols-4">
        <div className="bg-[var(--bg-surface)] p-4">
          <p className="text-[11px] text-[var(--text-secondary)]">Recorded events</p>
          <p className="mt-1 text-xl font-semibold tabular-nums text-[var(--text-primary)]">
            {data ? data.total_events : "—"}
          </p>
        </div>
        <div className="bg-[var(--bg-surface)] p-4">
          <p className="text-[11px] text-[var(--text-secondary)]">Total tokens</p>
          <p className="mt-1 text-xl font-semibold tabular-nums text-[var(--text-primary)]">
            {data ? data.input_tokens + data.output_tokens : "—"}
          </p>
        </div>
        <div className="bg-[var(--bg-surface)] p-4">
          <p className="text-[11px] text-[var(--text-secondary)]">Confirmed cost</p>
          <p className="mt-1 text-xl font-semibold tabular-nums text-[var(--text-primary)]">
            {data ? formatUsd(data.confirmed_cost_usd) : "—"}
          </p>
        </div>
        <div className="bg-[var(--bg-surface)] p-4">
          <p className="text-[11px] text-[var(--text-secondary)]">Estimated cost</p>
          <p className="mt-1 text-xl font-semibold tabular-nums text-[var(--text-primary)]">
            {data ? formatUsd(data.estimated_cost_usd) : "—"}
          </p>
        </div>
      </div>

      <AsyncView
        state={viewState}
        error={error}
        onRetry={() => void load()}
        emptyTitle="No usage recorded yet"
        emptyDescription="Juno never invents charts or placeholder usage. Once you connect AI providers in Phase 2 and run real requests, token counts, latency, and estimated vs. confirmed costs will appear here."
      >
        {data && (
          <div className="overflow-hidden rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)]">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] text-[11px] text-[var(--text-muted)]">
                <tr>
                  <th className="px-4 py-2.5 font-medium">Provider / Model</th>
                  <th className="px-4 py-2.5 font-medium text-right">Events</th>
                  <th className="px-4 py-2.5 font-medium text-right">Input / Output</th>
                  <th className="px-4 py-2.5 font-medium text-right">Confirmed</th>
                  <th className="px-4 py-2.5 font-medium text-right">Estimated</th>
                  <th className="px-4 py-2.5 font-medium text-right">Unknown</th>
                  <th className="px-4 py-2.5 font-medium text-right">Avg latency</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {data.by_provider_model.map((row) => (
                  <tr key={`${row.provider_id}:${row.model_id}`}>
                    <td className="px-4 py-2.5 font-mono text-[var(--text-primary)]">
                      {row.provider_id} / {row.model_id}
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums">{row.event_count}</td>
                    <td className="px-4 py-2.5 text-right tabular-nums text-[var(--text-secondary)]">
                      {row.input_tokens} / {row.output_tokens}
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums">
                      {formatUsd(row.confirmed_cost_usd)}
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums text-[var(--text-secondary)]">
                      {formatUsd(row.estimated_cost_usd)}
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums text-[var(--text-muted)]">
                      {row.unknown_cost_events}
                    </td>
                    <td className="px-4 py-2.5 text-right tabular-nums text-[var(--text-secondary)]">
                      {row.avg_latency_ms !== null ? `${Math.round(row.avg_latency_ms)} ms` : "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </AsyncView>
    </div>
  );
}
