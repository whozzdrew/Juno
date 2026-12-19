import { JunoMark } from "@/components/ui/JunoMark";

interface ComingInPhaseProps {
  phase: number;
  title: string;
  summary: string;
  plannedCapabilities: readonly string[];
  compact?: boolean;
}

/**
 * Honest placeholder for sections scheduled in a later phase.
 * Strictly zero fake buttons, inputs, chats, toggles, or simulated metrics.
 */
export function ComingInPhase({
  phase,
  title,
  summary,
  plannedCapabilities,
  compact = false,
}: ComingInPhaseProps) {
  return (
    <section
      className={
        compact
          ? "rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6"
          : "flex min-h-[calc(100%-1rem)] items-center justify-center px-6 py-12"
      }
      aria-label={`${title} — coming in Phase ${phase}`}
    >
      <div className={compact ? "max-w-xl" : "max-w-lg w-full"}>
        <div className="flex items-center gap-3.5 mb-5">
          <JunoMark size={compact ? "sm" : "md"} variant="badge" />
          <div>
            <span className="inline-flex items-center rounded-full border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-2.5 py-0.5 text-[11px] font-medium tracking-wide text-[var(--text-secondary)]">
              Phase {phase}
            </span>
            <h2 className="mt-1 text-lg font-semibold tracking-tight text-[var(--text-primary)]">
              {title}
            </h2>
          </div>
        </div>

        <p className="text-sm leading-relaxed text-[var(--text-secondary)]">{summary}</p>

        <div className="mt-5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
          <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--text-muted)]">
            Available in Phase {phase}
          </p>
          {plannedCapabilities.length > 0 ? (
            <ul className="mt-3 space-y-2.5">
              {plannedCapabilities.map((item) => (
                <li
                  key={item}
                  className="flex items-start gap-2.5 text-xs leading-relaxed text-[var(--text-secondary)]"
                >
                  <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[var(--border-strong)] shrink-0" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="mt-2 text-xs text-[var(--text-secondary)]">
              This section is not implemented in Phase 1. No placeholder controls are rendered.
            </p>
          )}
        </div>

        <p className="mt-4 text-[11px] text-[var(--text-muted)]">
          Juno keeps unbuilt sections strictly read-only until their real Rust and macOS backend
          services are implemented.
        </p>
      </div>
    </section>
  );
}
