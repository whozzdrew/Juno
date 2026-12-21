import type { ReactNode } from "react";
import { motion } from "framer-motion";
import { AlertCircle, Loader2, ShieldAlert } from "lucide-react";
import type { AppError } from "@/types/ipc";

export type AsyncViewState = "loading" | "empty" | "error" | "permission_denied" | "ready";

interface AsyncViewProps {
  state: AsyncViewState;
  error?: AppError | null;
  emptyTitle?: string;
  emptyDescription?: string;
  onRetry?: () => void;
  children: ReactNode;
}

/** Shared async state container with calm Liquid Glass presentation. */
export function AsyncView({
  state,
  error,
  emptyTitle = "Nothing here yet",
  emptyDescription = "Data will appear here once real activity is recorded.",
  onRetry,
  children,
}: AsyncViewProps) {
  if (state === "loading") {
    return (
      <div
        className="flex flex-col items-center justify-center py-20 text-[var(--text-muted)]"
        role="status"
        aria-live="polite"
      >
        <Loader2 className="h-5 w-5 animate-spin mb-3" />
        <p className="text-xs font-medium">Loading…</p>
      </div>
    );
  }

  if (state === "permission_denied") {
    return (
      <motion.div
        initial={{ opacity: 0, y: 6 }}
        animate={{ opacity: 1, y: 0 }}
        className="mx-auto my-8 max-w-md rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-8 text-center shadow-sm"
      >
        <ShieldAlert className="h-6 w-6 mx-auto mb-3 text-[var(--accent-warm)]" />
        <h3 className="text-sm font-semibold text-[var(--text-primary)]">Permission required</h3>
        <p className="mt-1.5 text-xs leading-relaxed text-[var(--text-secondary)]">
          {error?.message ?? "Access to this resource is denied by policy or OS permissions."}
        </p>
      </motion.div>
    );
  }

  if (state === "error") {
    return (
      <motion.div
        initial={{ opacity: 0, y: 6 }}
        animate={{ opacity: 1, y: 0 }}
        className="mx-auto my-8 max-w-md rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-8 text-center shadow-sm"
        role="alert"
      >
        <div className="mx-auto mb-3 flex h-10 w-10 items-center justify-center rounded-full bg-[var(--bg-elevated)] text-[var(--text-secondary)]">
          <AlertCircle className="h-5 w-5" />
        </div>
        <h3 className="text-sm font-semibold text-[var(--text-primary)]">
          {error?.code === "NotInDesktopRuntime"
            ? "Launch Juno Desktop App"
            : (error?.code ?? "Unable to load")}
        </h3>
        <p className="mt-1.5 text-xs leading-relaxed text-[var(--text-secondary)]">
          {error?.message ?? "An unexpected error occurred."}
        </p>
        {onRetry && (
          <button
            type="button"
            onClick={onRetry}
            className="mt-5 inline-flex items-center rounded-full bg-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90 transition-opacity"
          >
            Try again
          </button>
        )}
      </motion.div>
    );
  }

  if (state === "empty") {
    return (
      <div className="mx-auto my-8 max-w-md rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-8 py-12 text-center">
        <p className="text-sm font-semibold text-[var(--text-primary)]">{emptyTitle}</p>
        <p className="mt-1.5 text-xs leading-relaxed text-[var(--text-secondary)]">
          {emptyDescription}
        </p>
      </div>
    );
  }

  return <>{children}</>;
}
