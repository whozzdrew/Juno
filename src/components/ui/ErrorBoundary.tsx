import { Component, type ErrorInfo, type ReactNode } from "react";
import { AlertTriangle, RotateCcw } from "lucide-react";

interface ErrorBoundaryProps {
  resetKey?: string;
  children: ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  message: string;
}

/** Route-level ErrorBoundary catching render faults without wiping persisted backend data. */
export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  override state: ErrorBoundaryState = {
    hasError: false,
    message: "",
  };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return {
      hasError: true,
      message: error.message || "Unexpected rendering error",
    };
  }

  override componentDidUpdate(prevProps: ErrorBoundaryProps): void {
    if (this.state.hasError && prevProps.resetKey !== this.props.resetKey) {
      this.setState({ hasError: false, message: "" });
    }
  }

  override componentDidCatch(_error: Error, _info: ErrorInfo): void {
    // Error details stay visible in recovery panel; backend state remains untouched.
  }

  private handleReset = (): void => {
    this.setState({ hasError: false, message: "" });
  };

  override render(): ReactNode {
    if (!this.state.hasError) {
      return this.props.children;
    }

    return (
      <div className="flex h-full items-center justify-center p-8" role="alert">
        <div className="max-w-md w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6">
          <div className="flex items-center gap-2.5 text-[var(--danger)]">
            <AlertTriangle className="h-4 w-4 shrink-0" />
            <h2 className="text-sm font-medium text-[var(--text-primary)]">
              This view ran into a problem
            </h2>
          </div>
          <p className="mt-2 text-xs text-[var(--text-secondary)]">
            Your saved SQLite data is unaffected. You can retry rendering this view or switch to
            another section.
          </p>
          <pre className="mt-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3 text-[11px] font-mono text-[var(--text-secondary)] whitespace-pre-wrap break-words">
            {this.state.message}
          </pre>
          <button
            type="button"
            onClick={this.handleReset}
            className="mt-4 inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Reload view
          </button>
        </div>
      </div>
    );
  }
}
