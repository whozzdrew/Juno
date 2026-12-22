import { useEffect, useState } from "react";
import {
  Copy,
  History,
  MessageCircle,
  Play,
  Plus,
  RotateCcw,
  Save,
  Trash2,
} from "lucide-react";
import { AgentPfp } from "@/components/ui/AgentPfp";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type {
  AgentRecord,
  AgentRunRecord,
  AgentToolGrant,
  AgentVersionRecord,
  AppError,
  BuiltinToolMeta,
  ModelRecord,
} from "@/types/ipc";

type StudioTab = "profile" | "test" | "versions";

interface DraftState {
  name: string;
  role: string;
  description: string;
  system_prompt: string;
  model_id: string | null;
  memory_enabled: boolean;
  max_steps: number;
  tool_grants: AgentToolGrant[];
  change_note: string;
}

function agentToDraft(agent: AgentRecord): DraftState {
  return {
    name: agent.name,
    role: agent.role,
    description: agent.description,
    system_prompt: agent.system_prompt,
    model_id: agent.model_id,
    memory_enabled: agent.memory_enabled,
    max_steps: agent.max_steps,
    tool_grants: agent.tool_grants,
    change_note: "",
  };
}

export function AgentsView() {
  const setActiveAgentId = useAppStore((s) => s.setActiveAgentId);
  const setActiveNav = useAppStore((s) => s.setActiveNav);

  const [agents, setAgents] = useState<AgentRecord[]>([]);
  const [models, setModels] = useState<ModelRecord[]>([]);
  const [tools, setTools] = useState<BuiltinToolMeta[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<DraftState | null>(null);
  const [tab, setTab] = useState<StudioTab>("profile");
  const [versions, setVersions] = useState<AgentVersionRecord[]>([]);
  const [runs, setRuns] = useState<AgentRunRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [testPrompt, setTestPrompt] = useState("");
  const [running, setRunning] = useState(false);

  useEffect(() => {
    let cancelled = false;
    Promise.all([ipc.listAgents(false), ipc.listModels(), ipc.listBuiltinAgentTools()])
      .then(([list, mods, toolList]) => {
        if (cancelled) return;
        setAgents(list);
        setModels(mods);
        setTools(toolList);
        if (list[0]) {
          setSelectedId(list[0].id);
          setDraft(agentToDraft(list[0]));
        }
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

  useEffect(() => {
    if (!selectedId) return;
    let cancelled = false;
    Promise.all([ipc.listAgentVersions(selectedId), ipc.listAgentRuns(selectedId, 10)])
      .then(([vers, runList]) => {
        if (!cancelled) {
          setVersions(vers);
          setRuns(runList);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [selectedId]);

  const selected = agents.find((a) => a.id === selectedId) ?? null;

  const selectAgent = (agent: AgentRecord) => {
    setSelectedId(agent.id);
    setDraft(agentToDraft(agent));
    setStatus(null);
  };

  const handleCreate = async () => {
    setStatus(null);
    try {
      const created = await ipc.createAgent({
        slug: null,
        name: `Specialist ${agents.length + 1}`,
        role: "Custom Specialist",
        description: "Focused local specialist agent.",
        personality: "Clear and helpful",
        specialization: "General",
        system_prompt: "You are a concise, helpful specialist agent inside Juno.",
        provider_id: null,
        model_id: null,
        memory_enabled: true,
        memory_scopes: ["agent", "project"],
        max_steps: 8,
        max_tokens_per_run: 16000,
        budget_limit_usd: null,
        avatar: null,
        tool_grants: tools.slice(0, 3).map((t) => ({
          tool_key: t.key,
          enabled: true,
          config_json: {},
        })),
      });
      setAgents((prev) => [...prev, created]);
      selectAgent(created);
      setStatus(`Created ${created.name}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleSave = async () => {
    if (!selected || !draft) return;
    setStatus(null);
    try {
      const updated = await ipc.updateAgent(selected.id, {
        name: draft.name,
        role: draft.role,
        description: draft.description,
        personality: selected.personality,
        specialization: selected.specialization,
        system_prompt: draft.system_prompt,
        provider_id: selected.provider_id,
        model_id: draft.model_id,
        memory_enabled: draft.memory_enabled,
        memory_scopes: selected.memory_scopes,
        max_steps: draft.max_steps,
        max_tokens_per_run: selected.max_tokens_per_run,
        budget_limit_usd: selected.budget_limit_usd,
        avatar: null,
        tool_grants: draft.tool_grants,
        change_note: draft.change_note.trim() || "Updated agent configuration",
      });
      setAgents((prev) => prev.map((a) => (a.id === updated.id ? updated : a)));
      setDraft(agentToDraft(updated));
      setVersions(await ipc.listAgentVersions(updated.id));
      setStatus(`Saved ${updated.name} (v${updated.current_version}).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleClone = async () => {
    if (!selected) return;
    try {
      const cloned = await ipc.cloneAgent(selected.id, `${selected.name} Copy`);
      setAgents((prev) => [...prev, cloned]);
      selectAgent(cloned);
      setStatus(`Cloned ${selected.name}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleDelete = async () => {
    if (!selected) return;
    try {
      await ipc.deleteAgent(selected.id);
      const next = agents.filter((a) => a.id !== selected.id);
      setAgents(next);
      if (next[0]) selectAgent(next[0]);
      else {
        setSelectedId(null);
        setDraft(null);
      }
      setStatus(`Deleted ${selected.name}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleRunTest = async () => {
    if (!selected || !testPrompt.trim()) return;
    setRunning(true);
    setStatus(null);
    try {
      const run = await ipc.runAgent(selected.id, testPrompt.trim());
      setRuns((prev) => [run, ...prev]);
      setTestPrompt("");
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setRunning(false);
    }
  };

  const toggleTool = (key: string) => {
    if (!draft) return;
    const exists = draft.tool_grants.find((g) => g.tool_key === key);
    const nextGrants = exists
      ? draft.tool_grants.map((g) => (g.tool_key === key ? { ...g, enabled: !g.enabled } : g))
      : [...draft.tool_grants, { tool_key: key, enabled: true, config_json: {} }];
    setDraft({ ...draft, tool_grants: nextGrants });
  };

  return (
    <div className="h-full overflow-y-auto bg-[var(--bg-app)] px-6 py-6">
      <div className="mx-auto max-w-5xl space-y-6">
        {/* Clean minimal header */}
        <header className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-[18px] font-semibold tracking-tight text-[var(--text-primary)]">
              Agents
            </h2>
            <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
              Click any specialist to edit their prompt &amp; tools, or jump straight into Chat.
            </p>
          </div>
          <button
            type="button"
            onClick={() => void handleCreate()}
            className="inline-flex items-center gap-1.5 rounded-full bg-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90"
          >
            <Plus className="h-3.5 w-3.5" />
            New Agent
          </button>
        </header>

        {status && (
          <p
            role="status"
            className="rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2 text-xs text-[var(--text-secondary)]"
          >
            {status}
          </p>
        )}

        <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
          {/* Sleek 3D-PFP Specialist Gallery Strip */}
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            {agents.map((a) => {
              const isSelected = a.id === selectedId;
              const agentKey = (a.slug || a.name).toLowerCase();
              return (
                <div
                  key={a.id}
                  onClick={() => selectAgent(a)}
                  className={`group flex cursor-pointer items-center justify-between gap-3 rounded-3xl border p-3.5 transition-all ${
                    isSelected
                      ? "border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-sm ring-1 ring-[var(--border-strong)]"
                      : "border-[var(--border-subtle)] bg-[var(--bg-surface)]/70 hover:bg-[var(--bg-surface)]"
                  }`}
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <AgentPfp
                      agentKey={agentKey}
                      size="md"
                      working={a.presence_state !== "idle"}
                    />
                    <div className="min-w-0">
                      <div className="truncate text-[13.5px] font-semibold text-[var(--text-primary)]">
                        {a.name}
                      </div>
                      <div className="truncate text-[11px] text-[var(--text-muted)]">{a.role}</div>
                    </div>
                  </div>
                  <button
                    type="button"
                    aria-label={`Chat with ${a.name}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      setActiveAgentId(agentKey);
                      setActiveNav("chat");
                    }}
                    className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] text-[var(--text-secondary)] hover:bg-[var(--accent)] hover:text-[var(--accent-ink)] transition-colors"
                    title={`Chat with ${a.name}`}
                  >
                    <MessageCircle className="h-3.5 w-3.5" />
                  </button>
                </div>
              );
            })}
          </div>

          {/* Clean Centered Studio Card for Selected Agent */}
          {selected && draft && (
            <section className="rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 shadow-xs">
              <div className="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--border-subtle)] pb-5">
                <div className="flex items-center gap-3.5">
                  <AgentPfp
                    agentKey={(selected.slug || selected.name).toLowerCase()}
                    size="lg"
                    working={selected.presence_state !== "idle"}
                  />
                  <div>
                    <h3 className="text-base font-semibold text-[var(--text-primary)]">
                      {selected.name}
                    </h3>
                    <p className="text-xs text-[var(--text-secondary)]">
                      {selected.role} · v{selected.current_version}
                    </p>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <div
                    role="tablist"
                    aria-label="Agent studio tabs"
                    className="inline-flex rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] p-0.5"
                  >
                    {(
                      [
                        ["profile", "Profile"],
                        ["test", "Test Sandbox"],
                        ["versions", "Versions"],
                      ] as const
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        type="button"
                        role="tab"
                        aria-selected={tab === id}
                        onClick={() => setTab(id)}
                        className={`rounded-full px-3 py-1 text-xs font-medium transition-colors ${
                          tab === id
                            ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                            : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                        }`}
                      >
                        {label}
                      </button>
                    ))}
                  </div>

                  <button
                    type="button"
                    onClick={() => void handleClone()}
                    aria-label="Clone agent"
                    className="inline-flex h-8 w-8 items-center justify-center rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    title="Clone agent"
                  >
                    <Copy className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleDelete()}
                    aria-label="Delete agent"
                    className="inline-flex h-8 w-8 items-center justify-center rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] text-[var(--text-secondary)] hover:text-[var(--danger)]"
                    title="Delete agent"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>

              {tab === "profile" && (
                <div className="mt-5 space-y-4">
                  <div className="grid gap-4 sm:grid-cols-3">
                    <label className="text-xs text-[var(--text-secondary)]">
                      Name
                      <input
                        type="text"
                        value={draft.name}
                        onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                        className="mt-1 block w-full rounded-xl border border-[var(--border-strong)] bg-[var(--bg-app)] px-3 py-2 text-xs text-[var(--text-primary)]"
                      />
                    </label>
                    <label className="text-xs text-[var(--text-secondary)]">
                      Role
                      <input
                        type="text"
                        value={draft.role}
                        onChange={(e) => setDraft({ ...draft, role: e.target.value })}
                        className="mt-1 block w-full rounded-xl border border-[var(--border-strong)] bg-[var(--bg-app)] px-3 py-2 text-xs text-[var(--text-primary)]"
                      />
                    </label>
                    <label className="text-xs text-[var(--text-secondary)]">
                      Model Override
                      <select
                        value={draft.model_id ?? ""}
                        onChange={(e) => setDraft({ ...draft, model_id: e.target.value || null })}
                        className="mt-1 block w-full rounded-xl border border-[var(--border-strong)] bg-[var(--bg-app)] px-3 py-2 text-xs text-[var(--text-primary)]"
                      >
                        <option value="">Auto Router (Default)</option>
                        {models.map((m) => (
                          <option key={m.id} value={m.id}>
                            {m.display_name}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>

                  <label className="block text-xs text-[var(--text-secondary)]">
                    System Prompt (Injected directly into the model)
                    <textarea
                      rows={5}
                      value={draft.system_prompt}
                      onChange={(e) => setDraft({ ...draft, system_prompt: e.target.value })}
                      className="mt-1 block w-full rounded-2xl border border-[var(--border-strong)] bg-[var(--bg-app)] px-3.5 py-2.5 text-xs leading-relaxed text-[var(--text-primary)]"
                    />
                  </label>

                  {tools.length > 0 && (
                    <div>
                      <div className="text-xs font-medium text-[var(--text-secondary)]">
                        Enabled Tools
                      </div>
                      <div className="mt-2 flex flex-wrap gap-1.5">
                        {tools.map((t) => {
                          const enabled = draft.tool_grants.some(
                            (g) => g.tool_key === t.key && g.enabled,
                          );
                          return (
                            <button
                              key={t.key}
                              type="button"
                              onClick={() => toggleTool(t.key)}
                              className={`rounded-full border px-3 py-1 text-[11px] transition-colors ${
                                enabled
                                  ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-ink)]"
                                  : "border-[var(--border-subtle)] bg-[var(--bg-app)] text-[var(--text-secondary)]"
                              }`}
                            >
                              {t.label}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  )}

                  <div className="flex justify-end pt-2">
                    <button
                      type="button"
                      onClick={() => void handleSave()}
                      className="inline-flex items-center gap-1.5 rounded-full bg-[var(--accent)] px-4 py-2 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90"
                    >
                      <Save className="h-3.5 w-3.5" />
                      Save Changes
                    </button>
                  </div>
                </div>
              )}

              {tab === "test" && (
                <div className="mt-5 space-y-4">
                  <div className="flex gap-2">
                    <textarea
                      rows={2}
                      value={testPrompt}
                      onChange={(e) => setTestPrompt(e.target.value)}
                      placeholder={`Ask ${selected.name} to run a task…`}
                      className="flex-1 rounded-2xl border border-[var(--border-strong)] bg-[var(--bg-app)] px-3.5 py-2.5 text-xs text-[var(--text-primary)]"
                    />
                    <button
                      type="button"
                      disabled={running || !testPrompt.trim()}
                      onClick={() => void handleRunTest()}
                      className="inline-flex items-center gap-1.5 self-end rounded-full bg-[var(--accent)] px-4 py-2 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-40"
                    >
                      <Play className="h-3.5 w-3.5" />
                      {running ? "Running…" : `Run ${selected.name}`}
                    </button>
                  </div>

                  <div className="space-y-2.5">
                    {runs.map((r) => (
                      <div
                        key={r.id}
                        className="rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-app)] p-4 text-xs"
                      >
                        <div className="flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                          <span className="font-medium text-[var(--text-primary)]">
                            {r.input_prompt}
                          </span>
                          <span>
                            {r.status} · {r.tokens_used} tok
                          </span>
                        </div>
                        {r.final_output && (
                          <p className="mt-2 whitespace-pre-wrap text-[var(--text-primary)]">
                            {r.final_output}
                          </p>
                        )}
                        {r.error_message && (
                          <p className="mt-2 text-[var(--danger)]">{r.error_message}</p>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {tab === "versions" && (
                <div className="mt-5 space-y-2">
                  {versions.map((v) => (
                    <div
                      key={v.id}
                      className="flex items-center justify-between rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-app)] px-4 py-3 text-xs"
                    >
                      <div className="flex items-center gap-2.5">
                        <History className="h-3.5 w-3.5 text-[var(--text-muted)]" />
                        <span className="font-semibold">v{v.version}</span>
                        <span className="text-[var(--text-secondary)]">
                          {v.change_note || "Snapshot"}
                        </span>
                      </div>
                      <button
                        type="button"
                        onClick={() =>
                          void ipc
                            .rollbackAgentVersion(selected.id, v.version)
                            .then((rolled) => {
                              setAgents((prev) =>
                                prev.map((a) => (a.id === rolled.id ? rolled : a)),
                              );
                              setDraft(agentToDraft(rolled));
                              setStatus(`Rolled back to v${v.version}.`);
                            })
                            .catch((err) => setStatus(toAppError(err).message))
                        }
                        className="inline-flex items-center gap-1 rounded-full border border-[var(--border-strong)] px-3 py-1 text-[11px] hover:bg-[var(--bg-hover)]"
                      >
                        <RotateCcw className="h-3 w-3" />
                        Restore
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </section>
          )}
        </AsyncView>
      </div>
    </div>
  );
}
