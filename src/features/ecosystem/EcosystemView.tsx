import { useEffect, useState } from "react";
import { CheckCircle2, FolderGit2, Plug, RefreshCw, ShieldAlert, Terminal, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  DevCommandResult,
  DevEnvCapabilities,
  DevTraceRecord,
  GitStatusReport,
  IntegrationRecord,
  McpServerRecord,
  McpToolRecord,
  SkillRecord,
} from "@/types/ipc";

type EcoTab = "mcp" | "skills" | "apis" | "devenv";

export function EcosystemView() {
  const [tab, setTab] = useState<EcoTab>("mcp");
  const [servers, setServers] = useState<McpServerRecord[]>([]);
  const [toolsByServer, setToolsByServer] = useState<Record<string, McpToolRecord[]>>({});
  const [skills, setSkills] = useState<SkillRecord[]>([]);
  const [integrations, setIntegrations] = useState<IntegrationRecord[]>([]);
  const [devCaps, setDevCaps] = useState<DevEnvCapabilities | null>(null);
  const [traces, setTraces] = useState<DevTraceRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  // Forms
  const [mcpName, setMcpName] = useState("");
  const [mcpTransport, setMcpTransport] = useState<"stdio" | "streamable_http">("streamable_http");
  const [mcpTarget, setMcpTarget] = useState("");
  const [skillSource, setSkillSource] = useState("");
  const [apiName, setApiName] = useState("");
  const [apiUrl, setApiUrl] = useState("");
  const [devCwd, setDevCwd] = useState(".");
  const [devCmd, setDevCmd] = useState("");
  const [cmdResult, setCmdResult] = useState<DevCommandResult | null>(null);
  const [gitReport, setGitReport] = useState<GitStatusReport | null>(null);

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      ipc.listMcpServers(),
      ipc.listSkills(),
      ipc.listIntegrations(),
      ipc.getDevenvCapabilities(),
      ipc.listDevTraces(25),
    ])
      .then(([srv, sk, intg, caps, tr]) => {
        if (cancelled) return;
        setServers(srv);
        setSkills(sk);
        setIntegrations(intg);
        setDevCaps(caps);
        setTraces(tr);
        setError(null);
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

  const handleAddMcp = async () => {
    if (!mcpName.trim() || !mcpTarget.trim()) return;
    setStatus(null);
    try {
      const created = await ipc.createMcpServer({
        name: mcpName.trim(),
        transport: mcpTransport,
        command: mcpTransport === "stdio" ? mcpTarget.trim() : null,
        args: [],
        url: mcpTransport === "streamable_http" ? mcpTarget.trim() : null,
        auth_token: null,
      });
      setServers((prev) => [created, ...prev]);
      setMcpName("");
      setMcpTarget("");
      setStatus(`Added MCP server '${created.name}'.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleDiscoverMcp = async (serverId: string) => {
    setStatus(null);
    try {
      const discovered = await ipc.discoverMcpTools(serverId);
      setToolsByServer((prev) => ({ ...prev, [serverId]: discovered }));
      setServers(await ipc.listMcpServers());
      setStatus(`Discovered ${discovered.length} MCP tool(s).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleImportSkill = async (kind: "local" | "git") => {
    if (!skillSource.trim()) return;
    setStatus(null);
    try {
      const sk =
        kind === "local"
          ? await ipc.importSkillFromLocal(skillSource.trim())
          : await ipc.importSkillFromGit(skillSource.trim());
      setSkills((prev) => [sk, ...prev]);
      setSkillSource("");
      setStatus(`Imported '${sk.name}' as UNREVIEWED. Inspect and approve before enabling.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleReviewSkill = async (id: string, trust: string, enable: boolean) => {
    try {
      const updated = await ipc.reviewSkill(id, trust, enable);
      setSkills((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
      setStatus(`Skill '${updated.name}' marked ${updated.trust_status}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleAddIntegration = async () => {
    if (!apiName.trim() || !apiUrl.trim()) return;
    try {
      const created = await ipc.createIntegration({
        kind: "rest_api",
        name: apiName.trim(),
        base_url: apiUrl.trim(),
        auth_type: "none",
        api_secret: null,
        openapi_spec_json: null,
      });
      setIntegrations((prev) => [created, ...prev]);
      setApiName("");
      setApiUrl("");
      setStatus(`Added REST integration '${created.name}'.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleRunDevCmd = async () => {
    if (!devCmd.trim()) return;
    setStatus(null);
    try {
      const res = await ipc.runDevCommand(devCwd.trim() || ".", devCmd.trim(), false);
      setCmdResult(res);
      setTraces(await ipc.listDevTraces(25));
      if (res.approval_id) {
        setStatus(`Approval ${res.approval_id} required in Settings → Security.`);
      } else {
        setStatus(`Command exited ${res.exit_code} (${res.duration_ms} ms).`);
      }
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5 p-6">
      <div>
        <h2 className="text-lg font-semibold text-[var(--text-primary)]">
          Ecosystem & Developer Environment
        </h2>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          MCP STDIO/HTTP servers, SKILL.md review gate, REST/OpenAPI integrations, workspace
          terminal, Git inspector, and execution traces.
        </p>
      </div>

      <div className="flex flex-wrap gap-1 border-b border-[var(--border-subtle)] pb-2" role="tablist">
        {(
          [
            { id: "mcp", label: `MCP Servers (${servers.length})` },
            { id: "skills", label: `Skills (${skills.length})` },
            { id: "apis", label: `APIs & Webhooks (${integrations.length})` },
            { id: "devenv", label: `Dev Environment & Traces (${traces.length})` },
          ] as const
        ).map((t) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={tab === t.id}
            onClick={() => setTab(t.id)}
            className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
              tab === t.id
                ? "bg-[var(--bg-elevated)] text-[var(--text-primary)]"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            {t.label}
          </button>
        ))}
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
        {tab === "mcp" && (
          <div className="space-y-4">
            <div className="grid gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 sm:grid-cols-4">
              <input
                type="text"
                value={mcpName}
                onChange={(e) => setMcpName(e.target.value)}
                placeholder="Server name"
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <select
                value={mcpTransport}
                onChange={(e) => setMcpTransport(e.target.value as "stdio" | "streamable_http")}
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              >
                <option value="streamable_http">Streamable HTTP</option>
                <option value="stdio">STDIO Subprocess</option>
              </select>
              <input
                type="text"
                value={mcpTarget}
                onChange={(e) => setMcpTarget(e.target.value)}
                placeholder={mcpTransport === "stdio" ? "Command (e.g. npx)" : "http://127.0.0.1:8080/mcp"}
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onClick={() => void handleAddMcp()}
                className="inline-flex items-center justify-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
              >
                <Plug className="h-3.5 w-3.5" />
                Add MCP Server
              </button>
            </div>

            {servers.length === 0 ? (
              <p className="text-xs text-[var(--text-muted)]">No MCP servers configured yet.</p>
            ) : (
              <div className="space-y-2">
                {servers.map((s) => (
                  <div
                    key={s.id}
                    className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <p className="text-xs font-semibold text-[var(--text-primary)]">
                          {s.name}{" "}
                          <span className="font-mono text-[10px] text-[var(--text-muted)]">
                            ({s.transport} · {s.health_status})
                          </span>
                        </p>
                        <p className="font-mono text-[11px] text-[var(--text-muted)]">
                          {s.url ?? s.command}
                        </p>
                      </div>
                      <div className="flex gap-1.5">
                        <button
                          type="button"
                          onClick={() => void handleDiscoverMcp(s.id)}
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                        >
                          <RefreshCw className="h-3 w-3" />
                          Discover Tools
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            void ipc
                              .deleteMcpServer(s.id)
                              .then(() => setServers((prev) => prev.filter((x) => x.id !== s.id)))
                          }
                          aria-label={`Delete ${s.name}`}
                          className="rounded-lg border border-[var(--border-strong)] p-1 text-[#df6c65]"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                    {(toolsByServer[s.id]?.length ?? 0) > 0 && (
                      <ul className="grid gap-1.5 sm:grid-cols-2">
                        {toolsByServer[s.id]?.map((t) => (
                          <li
                            key={t.tool_name}
                            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs"
                          >
                            <span className="font-mono text-[var(--text-primary)]">{t.tool_name}</span>
                            <p className="text-[11px] text-[var(--text-muted)]">{t.description}</p>
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {tab === "skills" && (
          <div className="space-y-4">
            <div className="flex flex-wrap gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <input
                type="text"
                value={skillSource}
                onChange={(e) => setSkillSource(e.target.value)}
                placeholder="Local folder path with SKILL.md or https:// Git repo URL…"
                className="min-w-[220px] flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onClick={() => void handleImportSkill("local")}
                className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
              >
                Import Local Folder
              </button>
              <button
                type="button"
                onClick={() => void handleImportSkill("git")}
                className="rounded-lg border border-[var(--border-strong)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
              >
                Import Git Repo
              </button>
            </div>

            {skills.length === 0 ? (
              <p className="text-xs text-[var(--text-muted)]">
                No SKILL.md packages installed yet. Only real installed skills appear here; every
                imported skill stays untrusted until you review and approve it.
              </p>
            ) : (
              <div className="space-y-2.5">
                {skills.map((sk) => (
                  <div
                    key={sk.id}
                    className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <p className="text-xs font-semibold text-[var(--text-primary)]">
                          {sk.name}{" "}
                          <span className="font-mono text-[10px] text-[var(--text-muted)]">
                            v{sk.version} · {sk.trust_status} · {sk.enabled ? "enabled" : "disabled"}
                          </span>
                        </p>
                        <p className="text-[11px] text-[var(--text-secondary)]">{sk.description}</p>
                      </div>
                      <div className="flex gap-1.5">
                        <button
                          type="button"
                          onClick={() => void handleReviewSkill(sk.id, "reviewed", true)}
                          className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]"
                        >
                          <CheckCircle2 className="h-3 w-3" />
                          Approve & Enable
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleReviewSkill(sk.id, "blocked", false)}
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[#df6c65]"
                        >
                          <ShieldAlert className="h-3 w-3" />
                          Block
                        </button>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {tab === "apis" && (
          <div className="space-y-4">
            <div className="grid gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 sm:grid-cols-3">
              <input
                type="text"
                value={apiName}
                onChange={(e) => setApiName(e.target.value)}
                placeholder="API name"
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <input
                type="url"
                value={apiUrl}
                onChange={(e) => setApiUrl(e.target.value)}
                placeholder="https://api.example.com"
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onClick={() => void handleAddIntegration()}
                className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
              >
                Add REST Integration
              </button>
            </div>
            {integrations.map((i) => (
              <div
                key={i.id}
                className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 text-xs"
              >
                <span className="font-semibold text-[var(--text-primary)]">{i.name}</span>{" "}
                <span className="font-mono text-[11px] text-[var(--text-muted)]">{i.base_url}</span>
              </div>
            ))}
          </div>
        )}

        {tab === "devenv" && (
          <div className="space-y-4">
            {devCaps && (
              <div className="flex flex-wrap gap-2 text-[11px] font-mono text-[var(--text-secondary)]">
                <span className="rounded bg-[var(--bg-surface)] px-2.5 py-1 border border-[var(--border-subtle)]">
                  Docker: {devCaps.docker_available ? "available" : "not found (restricted host mode)"}
                </span>
                <span className="rounded bg-[var(--bg-surface)] px-2.5 py-1 border border-[var(--border-subtle)]">
                  Git: {devCaps.git_available ? "ready" : "missing"}
                </span>
                <span className="rounded bg-[var(--bg-surface)] px-2.5 py-1 border border-[var(--border-subtle)]">
                  Python: {devCaps.python_available ? "ready" : "missing"}
                </span>
                <span className="rounded bg-[var(--bg-surface)] px-2.5 py-1 border border-[var(--border-subtle)]">
                  Node: {devCaps.node_available ? "ready" : "missing"}
                </span>
              </div>
            )}

            <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2.5">
              <div className="flex flex-wrap gap-2">
                <input
                  type="text"
                  value={devCwd}
                  onChange={(e) => setDevCwd(e.target.value)}
                  placeholder="Working directory"
                  className="w-44 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
                <input
                  type="text"
                  value={devCmd}
                  onChange={(e) => setDevCmd(e.target.value)}
                  placeholder="Shell command (approval-gated)…"
                  className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                />
                <button
                  type="button"
                  onClick={() => void handleRunDevCmd()}
                  className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
                >
                  <Terminal className="h-3.5 w-3.5" />
                  Run
                </button>
                <button
                  type="button"
                  onClick={() =>
                    void ipc
                      .getGitStatus(devCwd.trim() || ".")
                      .then(setGitReport)
                      .catch((err) => setStatus(toAppError(err).message))
                  }
                  className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                >
                  <FolderGit2 className="h-3.5 w-3.5" />
                  Git Status
                </button>
              </div>
              {cmdResult && (
                <pre className="max-h-40 overflow-auto rounded-lg bg-[var(--bg-app)] p-2.5 font-mono text-[11px] text-[var(--text-secondary)]">
                  {cmdResult.stdout || cmdResult.stderr || "(no output)"}
                </pre>
              )}
              {gitReport && (
                <div className="rounded-lg bg-[var(--bg-app)] p-2.5 text-xs text-[var(--text-secondary)]">
                  <p className="font-mono text-[var(--text-primary)]">
                    Branch: {gitReport.branch} ({gitReport.is_clean ? "clean" : `${gitReport.changed_files.length} changed`})
                  </p>
                </div>
              )}
            </div>
          </div>
        )}
      </AsyncView>
    </div>
  );
}
