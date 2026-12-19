import { useState } from "react";
import { Download } from "lucide-react";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";

export function MemorySettingsSection() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const [status, setStatus] = useState<string | null>(null);

  const exportJson = async () => {
    try {
      const json = await ipc.exportMemoriesJson();
      await navigator.clipboard?.writeText(json);
      setStatus(`Copied ${json.length} bytes of exported memory JSON to clipboard.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Memory</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Juno retrieves only relevant enabled plaintext memories via SQLite FTS5 BM25 and frames
          them as passive untrusted context. Encrypted entries are excluded from search.
        </p>
      </div>
      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 space-y-3 text-xs">
        <p className="text-[var(--text-secondary)]">
          Manage individual global, project, agent, and conversation memories in the Memory view.
        </p>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => setActiveNav("memory")}
            className="rounded-lg bg-[var(--accent)] px-3 py-1.5 font-medium text-[var(--accent-ink)]"
          >
            Open Memory Manager
          </button>
          <button
            type="button"
            onClick={() => void exportJson()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--border-strong)] px-3 py-1.5 text-[var(--text-primary)]"
          >
            <Download className="h-3.5 w-3.5" />
            Copy memory JSON export
          </button>
        </div>
        {status && <p className="text-[11px] text-[var(--text-muted)]">{status}</p>}
      </div>
    </div>
  );
}
