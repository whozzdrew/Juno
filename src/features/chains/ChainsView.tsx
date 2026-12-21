import { useCallback, useEffect, useRef, useState } from "react";
import {
  Background,
  Controls,
  ReactFlow,
  addEdge,
  useEdgesState,
  useNodesState,
  type Connection,
  type Edge,
  type Node,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import { Play, Plus, Save, Sparkles, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  ChainGraph,
  ChainNodeTypeMeta,
  ChainRecord,
  ChainRunRecord,
} from "@/types/ipc";

interface FlowNodeData extends Record<string, unknown> {
  label: string;
  nodeType: string;
  config: Record<string, unknown>;
}

function graphToFlow(graph: ChainGraph): { nodes: Node<FlowNodeData>[]; edges: Edge[] } {
  return {
    nodes: graph.nodes.map((n) => ({
      id: n.id,
      position: { x: n.x, y: n.y },
      data: { label: `${n.label} (${n.node_type})`, nodeType: n.node_type, config: n.config },
    })),
    edges: graph.edges.map((e) => ({
      id: e.id,
      source: e.source,
      target: e.target,
      label: e.condition ?? undefined,
    })),
  };
}

function flowToGraph(nodes: Node<FlowNodeData>[], edges: Edge[]): ChainGraph {
  return {
    nodes: nodes.map((n) => ({
      id: n.id,
      node_type: n.data.nodeType,
      label: n.data.label.replace(/\s*\([^)]+\)$/, ""),
      x: Math.round(n.position.x),
      y: Math.round(n.position.y),
      config: n.data.config ?? {},
    })),
    edges: edges.map((e) => ({
      id: e.id,
      source: e.source,
      target: e.target,
      condition: typeof e.label === "string" && e.label.trim() ? e.label.trim() : null,
    })),
  };
}

export function ChainsView() {
  const [catalog, setCatalog] = useState<ChainNodeTypeMeta[]>([]);
  const [chains, setChains] = useState<ChainRecord[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [name, setName] = useState("Untitled Chain");
  const [description, setDescription] = useState("");
  const [nodes, setNodes, onNodesChange] = useNodesState<Node<FlowNodeData>>([]);
  const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>([]);
  const [runs, setRuns] = useState<ChainRunRecord[]>([]);
  const [runInput, setRunInput] = useState("Summarize local priorities");
  const [nlPrompt, setNlPrompt] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const nextNodeSeqRef = useRef(1);

  useEffect(() => {
    let cancelled = false;
    Promise.all([ipc.listChainNodeCatalog(), ipc.listChains()])
      .then(([cat, list]) => {
        if (cancelled) return;
        setCatalog(cat);
        setChains(list);
        if (list[0]) {
          setSelectedId(list[0].id);
          setName(list[0].name);
          setDescription(list[0].description);
          const flow = graphToFlow(list[0].graph);
          setNodes(flow.nodes);
          setEdges(flow.edges);
          void ipc.listChainRuns(list[0].id, 10).then((r) => {
            if (!cancelled) setRuns(r);
          });
        } else {
          // Initialize a starter 2-node chain on canvas (unsaved until Save clicked).
          const starter: ChainGraph = {
            nodes: [
              { id: "n1", node_type: "prompt", label: "Input Prompt", x: 80, y: 120, config: { template: "{{input}}" } },
              { id: "n2", node_type: "output", label: "Final Output", x: 380, y: 120, config: {} },
            ],
            edges: [{ id: "e1", source: "n1", target: "n2", condition: null }],
          };
          const flow = graphToFlow(starter);
          setNodes(flow.nodes);
          setEdges(flow.edges);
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
  }, [setEdges, setNodes]);

  const onConnect = useCallback(
    (params: Connection) => setEdges((eds) => addEdge(params, eds)),
    [setEdges],
  );

  const loadChain = (c: ChainRecord) => {
    setSelectedId(c.id);
    setName(c.name);
    setDescription(c.description);
    const flow = graphToFlow(c.graph);
    setNodes(flow.nodes);
    setEdges(flow.edges);
    setStatus(null);
    void ipc.listChainRuns(c.id, 10).then(setRuns).catch(() => undefined);
  };

  const handleAddNode = (meta: ChainNodeTypeMeta) => {
    const seq = nextNodeSeqRef.current++;
    const id = `n${nodes.length + 1}_${seq}`;
    setNodes((prev) => [
      ...prev,
      {
        id,
        position: { x: 100 + prev.length * 40, y: 80 + (prev.length % 4) * 70 },
        data: { label: `${meta.label} (${meta.node_type})`, nodeType: meta.node_type, config: {} },
      },
    ]);
  };

  const handleSave = async () => {
    setStatus(null);
    try {
      const saved = await ipc.saveChain({
        id: selectedId,
        project_id: null,
        name,
        description,
        graph: flowToGraph(nodes, edges),
      });
      setSelectedId(saved.id);
      setChains((prev) => {
        const exists = prev.some((c) => c.id === saved.id);
        return exists ? prev.map((c) => (c.id === saved.id ? saved : c)) : [saved, ...prev];
      });
      setStatus(`Saved chain '${saved.name}' (v${saved.version}).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleRun = async () => {
    if (!selectedId) {
      setStatus("Save the chain first before running.");
      return;
    }
    setStatus(null);
    try {
      const run = await ipc.runChain(selectedId, { text: runInput });
      setRuns((prev) => [run, ...prev]);
      setStatus(`Chain run ${run.status} (${run.node_runs.length} nodes executed).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleGenerateNl = async () => {
    if (!nlPrompt.trim()) return;
    setStatus(null);
    try {
      const draft = await ipc.generateChainFromNl(nlPrompt.trim());
      const flow = graphToFlow(draft);
      setNodes(flow.nodes);
      setEdges(flow.edges);
      setSelectedId(null);
      setName(nlPrompt.trim().slice(0, 48));
      setStatus("Draft chain generated from natural language. Review and click Save.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleDelete = async () => {
    if (!selectedId) return;
    try {
      await ipc.deleteChain(selectedId);
      setChains((prev) => prev.filter((c) => c.id !== selectedId));
      setSelectedId(null);
      setStatus("Chain deleted.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="flex h-full flex-col lg:flex-row">
      {/* Left Palette & Saved Chains */}
      <aside className="surface-scroll w-full shrink-0 space-y-4 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 lg:w-[270px] lg:border-b-0 lg:border-r">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
            Chains ({chains.length})
          </h2>
          <button
            type="button"
            onClick={() => {
              setSelectedId(null);
              setName("New Chain");
              setDescription("");
              setNodes([]);
              setEdges([]);
              setRuns([]);
            }}
            className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2 py-1 text-xs font-medium text-[var(--accent-ink)]"
          >
            <Plus className="h-3.5 w-3.5" />
            New
          </button>
        </div>

        <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
          <ul className="space-y-1">
            {chains.map((c) => (
              <li key={c.id}>
                <button
                  type="button"
                  onClick={() => loadChain(c)}
                  className={`w-full rounded-lg px-2.5 py-1.5 text-left text-xs ${
                    selectedId === c.id
                      ? "bg-[var(--bg-elevated)] font-medium text-[var(--text-primary)]"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  {c.name} <span className="font-mono text-[10px] text-[var(--text-muted)]">v{c.version}</span>
                </button>
              </li>
            ))}
          </ul>

          <div className="border-t border-[var(--border-subtle)] pt-3">
            <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
              20 Node Types (SPEC §8)
            </h3>
            <div className="grid grid-cols-2 gap-1.5">
              {catalog.map((meta) => (
                <button
                  key={meta.node_type}
                  type="button"
                  title={meta.description}
                  onClick={() => handleAddNode(meta)}
                  className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-2 py-1.5 text-left text-[11px] text-[var(--text-primary)] hover:border-[var(--border-strong)]"
                >
                  <span className="truncate">{meta.label}</span>
                  {!meta.executable_now && (
                    <span className="font-mono text-[9px] text-[var(--text-muted)]">
                      P{meta.phase}
                    </span>
                  )}
                </button>
              ))}
            </div>
          </div>
        </AsyncView>
      </aside>

      {/* Center Canvas & Toolbar */}
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex flex-wrap items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2.5">
          <input
            type="text"
            value={name}
            aria-label="Chain name"
            onChange={(e) => setName(e.target.value)}
            className="w-44 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)]"
          />
          <input
            type="text"
            value={nlPrompt}
            onChange={(e) => setNlPrompt(e.target.value)}
            placeholder="Generate chain from natural language…"
            className="min-w-[180px] flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
          />
          <button
            type="button"
            onClick={() => void handleGenerateNl()}
            disabled={!nlPrompt.trim()}
            className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)] disabled:opacity-50"
          >
            <Sparkles className="h-3.5 w-3.5" />
            Draft NL
          </button>
          <button
            type="button"
            onClick={() => void handleSave()}
            className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-xs font-medium text-[var(--accent-ink)]"
          >
            <Save className="h-3.5 w-3.5" />
            Save
          </button>
          <button
            type="button"
            onClick={() => void handleRun()}
            className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
          >
            <Play className="h-3.5 w-3.5" />
            Run
          </button>
          {selectedId && (
            <button
              type="button"
              onClick={() => void handleDelete()}
              aria-label="Delete chain"
              className="rounded-lg border border-[var(--border-strong)] p-1 text-[#df6c65]"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        {status && (
          <p
            role="status"
            className="border-b border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-4 py-1.5 text-xs text-[var(--text-secondary)]"
          >
            {status}
          </p>
        )}

        <div className="min-h-[320px] flex-1 bg-[var(--bg-app)]">
          <ReactFlow
            nodes={nodes}
            edges={edges}
            onNodesChange={onNodesChange}
            onEdgesChange={onEdgesChange}
            onConnect={onConnect}
            fitView
          >
            <Background />
            <Controls />
          </ReactFlow>
        </div>

        {/* Bottom Run & Debugger Drawer */}
        <div className="max-h-56 overflow-auto border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 space-y-2">
          <div className="flex items-center gap-2">
            <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
              Run Input
            </span>
            <input
              type="text"
              value={runInput}
              onChange={(e) => setRunInput(e.target.value)}
              className="flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
            />
          </div>
          {runs.length > 0 && (
            <div className="space-y-1.5">
              {runs.slice(0, 3).map((r) => (
                <div
                  key={r.id}
                  className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-2 text-[11px]"
                >
                  <div className="flex items-center justify-between font-mono text-[var(--text-muted)]">
                    <span>{r.status}</span>
                    <span>{r.node_runs.length} nodes</span>
                  </div>
                  {r.output_json && (
                    <pre className="mt-1 truncate text-[var(--text-secondary)]">
                      {JSON.stringify(r.output_json)}
                    </pre>
                  )}
                  {r.error_message && <p className="mt-1 text-[#df6c65]">{r.error_message}</p>}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
