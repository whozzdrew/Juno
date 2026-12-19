import type { ReactNode } from "react";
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

/** Shared async state container enforcing loading, empty, error, permission_denied, and ready UX. */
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
        className="flex flex-col items-center justify-center py-16 text-[var(--text-muted)]"
        role="status"
        aria-live="polite"
      >
        <Loader2 className="h-5 w-5 animate-spin mb-3" />
        <p className="text-xs tracking-wide uppercase">Loading</p>
      </div>
    );
  }

  if (state === "permission_denied") {
    return (
      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-center">
        <ShieldAlert className="h-5 w-5 mx-auto mb-2.5 text-[var(--accent-warm)]" />
        <h3 className="text-sm font-medium text-[var(--text-primary)]">Permission required</h3>
        <p className="mt-1 text-xs text-[var(--text-secondary)] max-w-md mx-auto">
          {error?.message ?? "Access to this resource is denied by policy or OS permissions."}
        </p>
      </div>
    );
  }

  if (state === "error") {
    return (
      <div
        className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 text-center"
        role="alert"
      >
        <AlertCircle className="h-5 w-5 mx-auto mb-2.5 text-[var(--danger)]" />
        <h3 className="text-sm font-medium text-[var(--text-primary)]">
          {error?.code ?? "Unable to load"}
        </h3>
        <p className="mt-1 text-xs text-[var(--text-secondary)] max-w-md mx-auto">
          {error?.message ?? "An unexpected error occurred."}
        </p>
        {onRetry && (
          <button
            type="button"
            onClick={onRetry}
            className="mt-4 inline-flex items-center rounded-lg border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors"
          >
            Try again
          </button>
        )}
      </div>
    );
  }

  if (state === "empty") {
    return (
      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-6 py-12 text-center">
        <p className="text-sm font-medium text-[var(--text-primary)]">{emptyTitle}</p>
        <p className="mt-1 text-xs text-[var(--text-secondary)] max-w-md mx-auto">
          {emptyDescription}
        </p>
      </div>
    );
  }

  return <>{children}</>;
}
