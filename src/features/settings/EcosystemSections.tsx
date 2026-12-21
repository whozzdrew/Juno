import { Plug, Sparkles } from "lucide-react";
import { useAppStore } from "@/stores/appStore";

export function McpSection() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">MCP Servers</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Manage STDIO and Streamable HTTP MCP servers, Keychain auth tokens, tool schemas, and
            redacted transport logs.
          </p>
        </div>
        <button
          type="button"
          onClick={() => setActiveNav("skills_mcp")}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
        >
          <Plug className="h-3.5 w-3.5" />
          Open MCP Manager
        </button>
      </div>
    </div>
  );
}

export function SkillsSection() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">Skills (SKILL.md)</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Every imported local or Git SKILL.md package starts as untrusted and disabled until
            explicitly reviewed and approved.
          </p>
        </div>
        <button
          type="button"
          onClick={() => setActiveNav("skills_mcp")}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
        >
          <Sparkles className="h-3.5 w-3.5" />
          Open Skills Manager
        </button>
      </div>
    </div>
  );
}
