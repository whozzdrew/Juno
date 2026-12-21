import { useEffect, useRef, useState } from "react";
import {
  Copy,
  Download,
  History,
  Play,
  Plus,
  RotateCcw,
  Save,
  Trash2,
  Upload,
} from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { AgentAvatar } from "@/features/agents/AgentAvatar";
import { AVATAR_LIBRARY_KEYS } from "@/features/agents/avatarConstants";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AgentExportBundle,
  AgentRecord,
  AgentRunRecord,
  AgentToolGrant,
  AgentVersionRecord,
  AppError,
  AvatarInput,
  BuiltinToolMeta,
  ModelRecord,
} from "@/types/ipc";

type StudioTab = "profile" | "avatar" | "versions" | "test";

interface DraftState {
  name: string;
  role: string;
  specialization: string;
  description: string;
  personality: string;
  system_prompt: string;
  model_id: string | null;
  memory_enabled: boolean;
  max_steps: number;
  max_tokens_per_run: number;
  budget_limit_usd: number | null;
  avatar_library_key: string;
  avatar_primary_color: string;
  avatar_accent_color: string;
  avatar_upload_base64: string | null;
  avatar_upload_mime: string | null;
  tool_grants: AgentToolGrant[];
  change_note: string;
}

function agentToDraft(agent: AgentRecord): DraftState {
  return {
    name: agent.name,
    role: agent.role,
    specialization: agent.specialization,
    description: agent.description,
    personality: agent.personality,
    system_prompt: agent.system_prompt,
    model_id: agent.model_id,
    memory_enabled: agent.memory_enabled,
    max_steps: agent.max_steps,
    max_tokens_per_run: agent.max_tokens_per_run,
    budget_limit_usd: agent.budget_limit_usd,
    avatar_library_key: agent.avatar?.library_key ?? "orbit",
    avatar_primary_color: agent.avatar?.primary_color ?? "#1f2937",
    avatar_accent_color: agent.avatar?.accent_color ?? "#ebe6dc",
    avatar_upload_base64: null,
    avatar_upload_mime: null,
    tool_grants: agent.tool_grants,
    change_note: "",
  };
}

export function AgentsView() {
  const [agents, setAgents] = useState<AgentRecord[]>([]);
  const [models, setModels] = useState<ModelRecord[]>([]);
  const [tools, setTools] = useState<BuiltinToolMeta[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<DraftState | null>(null);
  const [tab, setTab] = useState<StudioTab>("profile");
  const [versions, setVersions] = useState<AgentVersionRecord[]>([]);
  const [runs, setRuns] = useState<AgentRunRecord[]>([]);
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [testPrompt, setTestPrompt] = useState("");
  const [running, setRunning] = useState(false);
  const importInputRef = useRef<HTMLInputElement>(null);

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
    Promise.all([ipc.listAgentVersions(selectedId), ipc.listAgentRuns(selectedId, 15)])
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
        name: "New Agent",
        description: "Custom autonomous assistant.",
        personality: "Clear and thorough.",
        role: "Specialist",
        specialization: "",
        system_prompt: "You are a helpful, accurate specialist inside Juno.",
        provider_id: null,
        model_id: null,
        memory_enabled: true,
        memory_scopes: ["agent", "project"],
        max_steps: 8,
        max_tokens_per_run: 16000,
        budget_limit_usd: 0.5,
        avatar: {
          kind: "library",
          library_key: "orbit",
          primary_color: "#1f2937",
          accent_color: "#ebe6dc",
          image_base64: null,
          mime_type: null,
          generation_prompt: null,
        },
        tool_grants: [
          { tool_key: "search_memory", enabled: true, config_json: {} },
          { tool_key: "get_current_time", enabled: true, config_json: {} },
        ],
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
    const avatarPayload: AvatarInput = draft.avatar_upload_base64
      ? {
          kind: "uploaded",
          library_key: null,
          primary_color: draft.avatar_primary_color,
          accent_color: draft.avatar_accent_color,
          image_base64: draft.avatar_upload_base64,
          mime_type: draft.avatar_upload_mime ?? "image/png",
          generation_prompt: null,
        }
      : {
          kind: "library",
          library_key: draft.avatar_library_key,
          primary_color: draft.avatar_primary_color,
          accent_color: draft.avatar_accent_color,
          image_base64: null,
          mime_type: null,
          generation_prompt: null,
        };

    const chosenModel = models.find((m) => m.id === draft.model_id);
    try {
      const updated = await ipc.updateAgent(selected.id, {
        name: draft.name,
        description: draft.description,
        personality: draft.personality,
        role: draft.role,
        specialization: draft.specialization,
        system_prompt: draft.system_prompt,
        provider_id: chosenModel?.provider_id ?? null,
        model_id: draft.model_id,
        memory_enabled: draft.memory_enabled,
        memory_scopes: selected.memory_scopes,
        max_steps: draft.max_steps,
        max_tokens_per_run: draft.max_tokens_per_run,
        budget_limit_usd: draft.budget_limit_usd,
        avatar: avatarPayload,
        tool_grants: draft.tool_grants,
        change_note: draft.change_note.trim() || null,
      });
      setAgents((prev) => prev.map((a) => (a.id === updated.id ? updated : a)));
      setDraft(agentToDraft(updated));
      const vers = await ipc.listAgentVersions(updated.id);
      setVersions(vers);
      setStatus(`Saved ${updated.name} (v${updated.current_version}).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleClone = async () => {
    if (!selected) return;
    try {
      const cloned = await ipc.cloneAgent(selected.id);
      setAgents((prev) => [...prev, cloned]);
      selectAgent(cloned);
      setStatus(`Cloned as ${cloned.name}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleDelete = async () => {
    if (!selected) return;
    try {
      await ipc.deleteAgent(selected.id);
      const remaining = agents.filter((a) => a.id !== selected.id);
      setAgents(remaining);
      if (remaining[0]) {
        selectAgent(remaining[0]);
      } else {
        setSelectedId(null);
        setDraft(null);
      }
      setStatus(`Deleted ${selected.name}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleExport = async () => {
    if (!selected) return;
    try {
      const bundle = await ipc.exportAgentBundle(selected.id);
      const json = JSON.stringify(bundle, null, 2);
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(json);
        setStatus(`Copied sanitized JSON bundle for ${selected.name} to clipboard.`);
      } else {
        setStatus(`Exported sanitized JSON bundle (${json.length} bytes) for ${selected.name}.`);
      }
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleImportFile = async (file: File) => {
    try {
      const text = await file.text();
      const parsed = JSON.parse(text) as AgentExportBundle;
      const imported = await ipc.importAgentBundle(parsed);
      setAgents((prev) => [...prev, imported]);
      selectAgent(imported);
      setStatus(`Imported agent ${imported.name}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleRollback = async (version: number) => {
    if (!selected) return;
    try {
      const restored = await ipc.rollbackAgentVersion(selected.id, version);
      setAgents((prev) => prev.map((a) => (a.id === restored.id ? restored : a)));
      setDraft(agentToDraft(restored));
      setVersions(await ipc.listAgentVersions(restored.id));
      setStatus(`Rolled back ${restored.name} to v${version} (now v${restored.current_version}).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleRunTest = async () => {
    if (!selected || !testPrompt.trim() || running) return;
    setRunning(true);
    setStatus(null);
    try {
      const run = await ipc.runAgent(selected.id, testPrompt.trim());
      setRuns((prev) => [run, ...prev]);
      const refreshed = await ipc.listAgents(false);
      setAgents(refreshed);
      setTestPrompt("");
      setStatus(`Run ${run.status} (${run.steps_used} steps, ${run.tokens_used} tokens).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setRunning(false);
    }
  };

  const toggleTool = (toolKey: string) => {
    if (!draft) return;
    const exists = draft.tool_grants.find((g) => g.tool_key === toolKey);
    const nextGrants = exists
      ? draft.tool_grants.map((g) =>
          g.tool_key === toolKey ? { ...g, enabled: !g.enabled } : g,
        )
      : [...draft.tool_grants, { tool_key: toolKey, enabled: true, config_json: {} }];
    setDraft({ ...draft, tool_grants: nextGrants });
  };

  const filtered = agents.filter((a) => {
    const q = search.trim().toLowerCase();
    if (!q) return true;
    return (
      a.name.toLowerCase().includes(q) ||
      a.role.toLowerCase().includes(q) ||
      a.specialization.toLowerCase().includes(q)
    );
  });

  return (
    <div className="mx-auto flex h-full max-w-5xl flex-col px-6 pt-3 pb-6">
      {/* Top Horizontal Agent Ribbon (zero inner vertical sidebar!) */}
      <div
        aria-label="Agent directory"
        className="shrink-0 space-y-3 pb-4 border-b border-[var(--border-subtle)]"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <h2 className="text-lg font-semibold tracking-tight text-[var(--text-primary)]">
              Agents
            </h2>
            <span className="rounded-full bg-[var(--bg-elevated)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
              {agents.length}
            </span>
          </div>
          <div className="flex items-center gap-2">
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter agents…"
              aria-label="Filter agents"
              className="w-44 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)] focus:border-[var(--border-strong)] focus:outline-none"
            />
            <button
              type="button"
              onClick={() => importInputRef.current?.click()}
              title="Import sanitized agent JSON"
              aria-label="Import agent"
              className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1.5 text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]"
            >
              <Upload className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => void handleCreate()}
              className="inline-flex items-center gap-1 rounded-full bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90"
            >
              <Plus className="h-3.5 w-3.5" />
              New
            </button>
            <input
              ref={importInputRef}
              type="file"
              accept="application/json"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void handleImportFile(f);
                e.target.value = "";
              }}
            />
          </div>
        </div>

        <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
          <ul className="flex flex-wrap gap-2">
            {filtered.map((a) => {
              const active = a.id === selectedId;
              return (
                <li key={a.id}>
                  <button
                    type="button"
                    onClick={() => selectAgent(a)}
                    className={`flex items-center gap-2 rounded-full border px-3 py-1.5 text-left transition-all ${
                      active
                        ? "border-[var(--border-strong)] bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-sm"
                        : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <AgentAvatar
                      name={a.name}
                      avatar={a.avatar}
                      presence={a.presence_state}
                      size="sm"
                    />
                    <span className="text-xs font-medium text-[var(--text-primary)]">
                      {a.name}
                    </span>
                    <span className="font-mono text-[10px] text-[var(--text-muted)]">
                      v{a.current_version}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </AsyncView>
      </div>

      {/* Studio Workspace */}
      <section className="surface-scroll min-w-0 flex-1 pt-5">
        {!selected || !draft ? (
          <div className="flex h-full items-center justify-center text-xs text-[var(--text-secondary)]">
            Select an agent or create a new one to configure its persona, avatar, tools, and limits.
          </div>
        ) : (
          <div className="mx-auto max-w-4xl space-y-5">
            {/* Header */}
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] pb-4">
              <div className="flex items-center gap-3">
                <AgentAvatar
                  name={draft.name}
                  avatar={{
                    id: selected.avatar?.id ?? "preview",
                    kind: draft.avatar_upload_base64 ? "uploaded" : "library",
                    library_key: draft.avatar_library_key,
                    primary_color: draft.avatar_primary_color,
                    accent_color: draft.avatar_accent_color,
                    storage_rel_path: null,
                    mime_type: draft.avatar_upload_mime,
                    generation_prompt: null,
                    data_url: draft.avatar_upload_base64
                      ? `data:${draft.avatar_upload_mime ?? "image/png"};base64,${draft.avatar_upload_base64}`
                      : (selected.avatar?.data_url ?? null),
                    created_at: selected.created_at,
                  }}
                  presence={selected.presence_state}
                  size="lg"
                />
                <div>
                  <h2 className="text-lg font-semibold text-[var(--text-primary)]">
                    {selected.name}
                  </h2>
                  <p className="text-xs text-[var(--text-secondary)]">
                    {selected.role} · State:{" "}
                    <span className="font-mono">{selected.presence_state}</span> · v
                    {selected.current_version}
                  </p>
                </div>
              </div>

              <div className="flex flex-wrap gap-1.5">
                <button
                  type="button"
                  onClick={() => void handleSave()}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
                >
                  <Save className="h-3.5 w-3.5" />
                  Save
                </button>
                <button
                  type="button"
                  onClick={() => void handleClone()}
                  className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                >
                  <Copy className="h-3.5 w-3.5" />
                  Clone
                </button>
                <button
                  type="button"
                  onClick={() => void handleExport()}
                  className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                >
                  <Download className="h-3.5 w-3.5" />
                  Export
                </button>
                <button
                  type="button"
                  onClick={() => void handleDelete()}
                  className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[#df6c65]"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Delete
                </button>
              </div>
            </div>

            {status && (
              <p
                role="status"
                className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]"
              >
                {status}
              </p>
            )}

            {/* Studio Tabs */}
            <div className="flex gap-1 border-b border-[var(--border-subtle)] pb-2" role="tablist">
              {(
                [
                  { id: "profile", label: "Profile & Tools" },
                  { id: "avatar", label: "Avatar Studio" },
                  { id: "versions", label: `Versions (${versions.length})` },
                  { id: "test", label: `Test Sandbox (${runs.length})` },
                ] as const
              ).map((t) => (
                <button
                  key={t.id}
                  type="button"
                  role="tab"
                  aria-selected={tab === t.id}
                  onClick={() => setTab(t.id)}
                  className={`rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
                    tab === t.id
                      ? "bg-[var(--bg-elevated)] text-[var(--text-primary)]"
                      : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  {t.label}
                </button>
              ))}
            </div>

            {tab === "profile" && (
              <div className="space-y-4">
                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="text-xs text-[var(--text-secondary)]">
                    Name
                    <input
                      type="text"
                      value={draft.name}
                      onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Role
                    <input
                      type="text"
                      value={draft.role}
                      onChange={(e) => setDraft({ ...draft, role: e.target.value })}
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Specialization
                    <input
                      type="text"
                      value={draft.specialization}
                      onChange={(e) => setDraft({ ...draft, specialization: e.target.value })}
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Preferred model
                    <select
                      value={draft.model_id ?? ""}
                      onChange={(e) =>
                        setDraft({ ...draft, model_id: e.target.value || null })
                      }
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    >
                      <option value="">Auto (Model Router default)</option>
                      {models.map((m) => (
                        <option key={m.id} value={m.id}>
                          {m.display_name} ({m.model_key})
                        </option>
                      ))}
                    </select>
                  </label>
                </div>

                <label className="block text-xs text-[var(--text-secondary)]">
                  Description
                  <input
                    type="text"
                    value={draft.description}
                    onChange={(e) => setDraft({ ...draft, description: e.target.value })}
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  />
                </label>

                <label className="block text-xs text-[var(--text-secondary)]">
                  Personality
                  <input
                    type="text"
                    value={draft.personality}
                    onChange={(e) => setDraft({ ...draft, personality: e.target.value })}
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  />
                </label>

                <label className="block text-xs text-[var(--text-secondary)]">
                  System prompt
                  <textarea
                    rows={4}
                    value={draft.system_prompt}
                    onChange={(e) => setDraft({ ...draft, system_prompt: e.target.value })}
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-2 font-mono text-xs text-[var(--text-primary)]"
                  />
                </label>

                <div className="grid gap-3 sm:grid-cols-3">
                  <label className="text-xs text-[var(--text-secondary)]">
                    Max steps
                    <input
                      type="number"
                      min={1}
                      max={50}
                      value={draft.max_steps}
                      onChange={(e) =>
                        setDraft({ ...draft, max_steps: Number(e.target.value) || 8 })
                      }
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Max tokens / run
                    <input
                      type="number"
                      min={512}
                      max={500000}
                      step={512}
                      value={draft.max_tokens_per_run}
                      onChange={(e) =>
                        setDraft({
                          ...draft,
                          max_tokens_per_run: Number(e.target.value) || 16000,
                        })
                      }
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Budget limit (USD)
                    <input
                      type="number"
                      min={0}
                      step={0.05}
                      value={draft.budget_limit_usd ?? ""}
                      placeholder="No cap"
                      onChange={(e) => {
                        const v = e.target.value.trim();
                        setDraft({
                          ...draft,
                          budget_limit_usd: v === "" ? null : Number(v) || 0,
                        });
                      }}
                      className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                    />
                  </label>
                </div>

                {/* Tool Grants */}
                <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
                  <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                    Granted Built-in Tools
                  </h3>
                  <div className="mt-2.5 grid gap-2 sm:grid-cols-2">
                    {tools.map((t) => {
                      const enabled = draft.tool_grants.some(
                        (g) => g.tool_key === t.key && g.enabled,
                      );
                      return (
                        <label
                          key={t.key}
                          className="flex cursor-pointer items-start gap-2 rounded-lg border border-[var(--border-subtle)] p-2.5 text-xs"
                        >
                          <input
                            type="checkbox"
                            checked={enabled}
                            onChange={() => toggleTool(t.key)}
                            className="mt-0.5"
                          />
                          <div>
                            <p className="font-medium text-[var(--text-primary)]">{t.label}</p>
                            <p className="text-[11px] text-[var(--text-muted)]">{t.description}</p>
                          </div>
                        </label>
                      );
                    })}
                  </div>
                </div>

                <label className="block text-xs text-[var(--text-secondary)]">
                  Version change note (optional)
                  <input
                    type="text"
                    value={draft.change_note}
                    placeholder="e.g. Refined system prompt and increased step cap"
                    onChange={(e) => setDraft({ ...draft, change_note: e.target.value })}
                    className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                  />
                </label>
              </div>
            )}

            {tab === "avatar" && (
              <div className="space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
                <div>
                  <h3 className="text-xs font-semibold text-[var(--text-primary)]">
                    Built-in Avatar Library
                  </h3>
                  <div className="mt-2 flex flex-wrap gap-2">
                    {AVATAR_LIBRARY_KEYS.map((item) => (
                      <button
                        key={item.key}
                        type="button"
                        onClick={() =>
                          setDraft({
                            ...draft,
                            avatar_library_key: item.key,
                            avatar_upload_base64: null,
                          })
                        }
                        className={`rounded-lg border px-3 py-1.5 text-xs ${
                          draft.avatar_library_key === item.key && !draft.avatar_upload_base64
                            ? "border-[var(--accent)] bg-[var(--bg-elevated)] font-medium text-[var(--text-primary)]"
                            : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                        }`}
                      >
                        {item.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="text-xs text-[var(--text-secondary)]">
                    Primary background color
                    <input
                      type="color"
                      value={draft.avatar_primary_color}
                      onChange={(e) =>
                        setDraft({ ...draft, avatar_primary_color: e.target.value })
                      }
                      className="mt-1 block h-9 w-24 cursor-pointer rounded border border-[var(--border-strong)] bg-transparent"
                    />
                  </label>
                  <label className="text-xs text-[var(--text-secondary)]">
                    Accent glyph color
                    <input
                      type="color"
                      value={draft.avatar_accent_color}
                      onChange={(e) =>
                        setDraft({ ...draft, avatar_accent_color: e.target.value })
                      }
                      className="mt-1 block h-9 w-24 cursor-pointer rounded border border-[var(--border-strong)] bg-transparent"
                    />
                  </label>
                </div>

                <div>
                  <label className="block text-xs text-[var(--text-secondary)]">
                    Upload custom avatar image (PNG/JPEG/WebP, max 4 MB)
                    <input
                      type="file"
                      accept="image/png,image/jpeg,image/webp"
                      onChange={(e) => {
                        const file = e.target.files?.[0];
                        if (!file) return;
                        const reader = new FileReader();
                        reader.onload = () => {
                          const res = String(reader.result ?? "");
                          const idx = res.indexOf(",");
                          if (idx > 0) {
                            setDraft({
                              ...draft,
                              avatar_upload_base64: res.slice(idx + 1),
                              avatar_upload_mime: file.type || "image/png",
                            });
                          }
                        };
                        reader.readAsDataURL(file);
                      }}
                      className="mt-1 block text-xs text-[var(--text-secondary)]"
                    />
                  </label>
                </div>
              </div>
            )}

            {tab === "versions" && (
              <div className="space-y-2">
                {versions.length === 0 ? (
                  <p className="text-xs text-[var(--text-muted)]">No version snapshots yet.</p>
                ) : (
                  versions.map((v) => (
                    <div
                      key={v.id}
                      className="flex items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3"
                    >
                      <div>
                        <p className="text-xs font-medium text-[var(--text-primary)]">
                          <History className="mr-1.5 inline h-3.5 w-3.5 text-[var(--text-muted)]" />
                          v{v.version} — {v.change_note || "Snapshot"}
                        </p>
                        <p className="mt-0.5 font-mono text-[11px] text-[var(--text-muted)]">
                          {v.created_at}
                        </p>
                      </div>
                      {v.version !== selected.current_version && (
                        <button
                          type="button"
                          onClick={() => void handleRollback(v.version)}
                          className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                        >
                          <RotateCcw className="h-3 w-3" />
                          Rollback
                        </button>
                      )}
                    </div>
                  ))
                )}
              </div>
            )}

            {tab === "test" && (
              <div className="space-y-4">
                <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
                  <label className="block text-xs text-[var(--text-secondary)]">
                    Test prompt (runs against real configured provider & granted tools)
                    <textarea
                      rows={3}
                      value={testPrompt}
                      onChange={(e) => setTestPrompt(e.target.value)}
                      placeholder={`Ask ${selected.name} to run a real task…`}
                      className="mt-1.5 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-2 text-xs text-[var(--text-primary)]"
                    />
                  </label>
                  <div className="mt-2.5 flex justify-end">
                    <button
                      type="button"
                      disabled={running || !testPrompt.trim()}
                      onClick={() => void handleRunTest()}
                      className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)] disabled:opacity-50"
                    >
                      <Play className="h-3.5 w-3.5" />
                      {running ? "Running…" : `Run ${selected.name}`}
                    </button>
                  </div>
                </div>

                <div className="space-y-2.5">
                  {runs.length === 0 ? (
                    <p className="text-xs text-[var(--text-muted)]">
                      No runs recorded for {selected.name} yet.
                    </p>
                  ) : (
                    runs.map((r) => (
                      <div
                        key={r.id}
                        className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--text-muted)]">
                          <span className="font-mono uppercase">{r.status}</span>
                          <span>
                            {r.steps_used} steps · {r.tokens_used} tokens · ${r.cost_usd.toFixed(4)}
                          </span>
                        </div>
                        <p className="text-xs font-medium text-[var(--text-primary)]">
                          {r.input_prompt}
                        </p>
                        {r.final_output && (
                          <pre className="whitespace-pre-wrap rounded-lg bg-[var(--bg-app)] p-2.5 text-xs text-[var(--text-secondary)]">
                            {r.final_output}
                          </pre>
                        )}
                        {r.error_message && (
                          <p className="text-xs text-[#df6c65]">{r.error_message}</p>
                        )}
                      </div>
                    ))
                  )}
                </div>
              </div>
            )}
          </div>
        )}
      </section>
    </div>
  );
}
