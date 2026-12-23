import { useCallback, useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  ArrowUp,
  Bookmark,
  Copy,
  Download,
  GitFork,
  History,
  Mic,
  Paperclip,
  Plus,
  RefreshCw,
  ShieldAlert,
  Square,
  Trash2,
  Volume2,
} from "lucide-react";
import { AgentPfp } from "@/components/ui/AgentPfp";
import { AsyncView } from "@/components/ui/AsyncView";
import { MarkdownMessage } from "@/features/chat/MarkdownMessage";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type {
  AppError,
  AttachmentRecord,
  ConversationFolder,
  ConversationRecord,
  MessageRecord,
  ModelRecord,
  SlashCommandMeta,
} from "@/types/ipc";
import type { NavId, SettingsSectionId } from "@/types/nav";

export function ChatView() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const setActiveSettingsSection = useAppStore((s) => s.setActiveSettingsSection);
  const activeAgentId = useAppStore((s) => s.activeAgentId);
  const approvals = useAppStore((s) => s.approvals);
  const decideApproval = useAppStore((s) => s.decideApproval);

  const [conversations, setConversations] = useState<ConversationRecord[]>([]);
  const [, setFolders] = useState<ConversationFolder[]>([]);
  const [models, setModels] = useState<ModelRecord[]>([]);
  const [slashCommands, setSlashCommands] = useState<SlashCommandMeta[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [messages, setMessages] = useState<MessageRecord[]>([]);
  const [attachments, setAttachments] = useState<AttachmentRecord[]>([]);
  const [selectedModelId, setSelectedModelId] = useState<string>("");
  const [draft, setDraft] = useState("");
  const [streamingMsgId, setStreamingMsgId] = useState<string | null>(null);
  const [streamingText, setStreamingText] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [historyOpen, setHistoryOpen] = useState(false);

  const fileInputRef = useRef<HTMLInputElement>(null);

  const loadBootstrap = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [convs, flds, mods, cmds] = await Promise.all([
        ipc.listConversations(),
        ipc.listChatFolders(),
        ipc.listModels(),
        ipc.listSlashCommands(),
      ]);
      setConversations(convs);
      setFolders(flds);
      setModels(mods);
      setSlashCommands(cmds);
      if (!activeId && convs[0]) setActiveId(convs[0].id);
    } catch (err) {
      setError(toAppError(err));
    } finally {
      setLoading(false);
    }
  }, [activeId]);

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      ipc.listConversations(),
      ipc.listChatFolders(),
      ipc.listModels(),
      ipc.listSlashCommands(),
    ])
      .then(([convs, flds, mods, cmds]) => {
        if (!cancelled) {
          setConversations(convs);
          setFolders(flds);
          setModels(mods);
          setSlashCommands(cmds);
          setActiveId((prev) => prev ?? (convs[0]?.id ?? null));
          setError(null);
        }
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

  const loadMessages = useCallback(async (convId: string) => {
    try {
      const [msgs, atts] = await Promise.all([
        ipc.listMessages(convId),
        ipc.listChatAttachments(convId),
      ]);
      setMessages(msgs);
      setAttachments(atts);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    if (!activeId) {
      return;
    }
    Promise.all([ipc.listMessages(activeId), ipc.listChatAttachments(activeId)])
      .then(([msgs, atts]) => {
        if (!cancelled) {
          setMessages(msgs);
          setAttachments(atts);
        }
      })
      .catch((err) => {
        if (!cancelled) setStatus(toAppError(err).message);
      });
    return () => {
      cancelled = true;
    };
  }, [activeId]);

  const handleSendRef = useRef<
    (overrideContent?: string, regenerate?: boolean, fromVoiceSessionId?: string) => Promise<void>
  >(async () => undefined);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void ipc
      .subscribeVoiceTranscripts((payload) => {
        const text = payload.transcript.trim();
        if (text) {
          void handleSendRef.current(text, false, payload.session_id);
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      unlisten?.();
    };
  }, []);

  const handleNewChat = async () => {
    try {
      const conv = await ipc.createConversation({
        title: "New chat",
        model_id: selectedModelId || null,
        routing_mode: selectedModelId ? "manual" : "auto",
      });
      setConversations((prev) => [conv, ...prev]);
      setActiveId(conv.id);
      setStatus(null);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleSend = async (
    overrideContent?: string,
    regenerate = false,
    fromVoiceSessionId?: string,
  ) => {
    const content = (overrideContent ?? draft).trim();
    if (!content) return;

    // Handle active slash commands honestly before hitting the LLM.
    if (!regenerate && content.startsWith("/")) {
      const cmdToken = content.split(/\s+/)[0] ?? "";
      const meta = slashCommands.find((c) => c.command === cmdToken);
      if (meta && !meta.active_now) {
        setStatus(`${meta.command} is available in Phase ${meta.phase} (${meta.description}).`);
        return;
      }
      if (meta?.target_nav) {
        const [nav, section] = meta.target_nav.split(":");
        if (section) setActiveSettingsSection(section as SettingsSectionId);
        if (nav) setActiveNav(nav as NavId);
        setDraft("");
        return;
      }
    }

    let targetConvId = activeId;
    if (!targetConvId) {
      try {
        const created = await ipc.createConversation({
          title: content.slice(0, 48),
          model_id: selectedModelId || null,
          routing_mode: selectedModelId ? "manual" : "auto",
        });
        setConversations((prev) => [created, ...prev]);
        setActiveId(created.id);
        targetConvId = created.id;
      } catch (err) {
        setStatus(toAppError(err).message);
        return;
      }
    }

    if (!regenerate) setDraft("");
    setStatus(null);
    setStreamingText("");
    setStreamingMsgId("pending");

    const onChunk = (chunk: {
      message_id: string;
      delta: string;
      done: boolean;
      error: string | null;
      routing_reason: string | null;
      model_display_name: string | null;
    }) => {
      setStreamingMsgId(chunk.done ? null : chunk.message_id);
      if (chunk.delta) setStreamingText((prev) => prev + chunk.delta);
      if (chunk.error) setStatus(chunk.error);
      else if (chunk.done && chunk.model_display_name) {
        setStatus(`${chunk.model_display_name} — ${chunk.routing_reason ?? "completed"}`);
      }
    };

    try {
      const input = {
        conversation_id: targetConvId,
        content,
        model_id: selectedModelId || null,
        attachment_ids: attachments.map((a) => a.id),
        // Voice mode is always orchestrated by Juno unless explicitly typing to another agent.
        agent_key: fromVoiceSessionId ? "juno" : activeAgentId,
        voice_session_id: fromVoiceSessionId ?? null,
      };
      const reply = regenerate
        ? await ipc.regenerateChatReply(input, onChunk)
        : await ipc.sendChatMessage(input, onChunk);
      await loadMessages(targetConvId);
      setConversations(await ipc.listConversations());

      // Auto-speak Juno's reply aloud when triggered via voice and auto_spoken_responses is on.
      if (fromVoiceSessionId && reply.content.trim()) {
        void ipc
          .getVoiceSettings()
          .then((vs) => {
            if (vs.auto_spoken_responses) {
              return ipc.speakTtsText(reply.content);
            }
            return undefined;
          })
          .catch(() => undefined);
      }
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setStreamingMsgId(null);
      setStreamingText("");
    }
  };
  useEffect(() => {
    handleSendRef.current = handleSend;
  });

  const handleStop = () => {
    if (streamingMsgId && streamingMsgId !== "pending") {
      void ipc.stopChatStream(streamingMsgId);
    }
  };

  const handleUpload = async (file: File) => {
    let targetConvId = activeId;
    if (!targetConvId) {
      const created = await ipc.createConversation({ title: file.name });
      setConversations((prev) => [created, ...prev]);
      setActiveId(created.id);
      targetConvId = created.id;
    }
    const reader = new FileReader();
    reader.onload = async () => {
      const result = typeof reader.result === "string" ? reader.result : "";
      const base64 = result.includes(",") ? (result.split(",")[1] ?? "") : "";
      try {
        const rec = await ipc.addChatAttachment(
          targetConvId,
          file.name,
          file.type || "application/octet-stream",
          base64,
        );
        setAttachments((prev) => [...prev, rec]);
        setStatus(`Attached ${rec.filename}.`);
      } catch (err) {
        setStatus(toAppError(err).message);
      }
    };
    reader.readAsDataURL(file);
  };

  const handleExport = async (format: "md" | "json") => {
    if (!activeId) return;
    try {
      const content =
        format === "md"
          ? await ipc.exportConversationMarkdown(activeId)
          : await ipc.exportConversationJson(activeId);
      await navigator.clipboard?.writeText(content);
      setStatus(`Copied ${format.toUpperCase()} export to clipboard.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const slashMatches =
    draft.startsWith("/") && !draft.includes(" ")
      ? slashCommands.filter((c) => c.command.startsWith(draft.toLowerCase()))
      : [];

  const isPreviewNoBackend = error?.code === "NotInDesktopRuntime";
  const showEmptyCenterpiece =
    (messages.length === 0 && !streamingMsgId && !loading && (!error || isPreviewNoBackend));

  return (
    <div className="relative flex h-full min-h-0 flex-col bg-[var(--bg-app)]">
      {/* Minimal top controls: History popover + Model selector (zero inner sidebar!) */}
      <div className="flex h-11 shrink-0 items-center justify-between gap-3 px-6">
        <div className="relative flex items-center gap-2">
          <button
            type="button"
            onClick={() => setHistoryOpen((v) => !v)}
            className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1 text-xs font-medium text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors"
          >
            <History className="h-3.5 w-3.5" />
            <span>History</span>
            {conversations.length > 0 && (
              <span className="text-[10.5px] text-[var(--text-muted)]">
                ({conversations.length})
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => void handleNewChat()}
            aria-label="New chat"
            title="New chat"
            className="inline-flex h-7 w-7 items-center justify-center rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>

          <AnimatePresence>
            {historyOpen && (
              <motion.div
                initial={{ opacity: 0, y: -6, scale: 0.96 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: -6, scale: 0.96 }}
                transition={{ type: "spring", stiffness: 460, damping: 32 }}
                className="liquid-glass absolute left-0 top-full z-40 mt-2 w-72 rounded-3xl border border-[var(--border-strong)] p-2.5 shadow-xl"
              >
                <div className="flex items-center justify-between px-2 pb-2 text-[11px] font-medium text-[var(--text-muted)]">
                  <span>Recent conversations</span>
                  <button
                    type="button"
                    onClick={() => {
                      setHistoryOpen(false);
                      void handleNewChat();
                    }}
                    className="text-[var(--text-primary)] hover:underline"
                  >
                    + New
                  </button>
                </div>
                {conversations.length === 0 ? (
                  <p className="px-2 py-5 text-center text-xs text-[var(--text-muted)]">
                    No conversations yet.
                  </p>
                ) : (
                  <ul className="max-h-64 space-y-0.5 surface-scroll">
                    {conversations.map((c) => (
                      <li key={c.id} className="group flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() => {
                            setActiveId(c.id);
                            setHistoryOpen(false);
                          }}
                          className={
                            c.id === activeId
                              ? "flex-1 truncate rounded-full bg-[var(--bg-elevated)] px-3 py-1.5 text-left text-xs font-medium text-[var(--text-primary)]"
                              : "flex-1 truncate rounded-full px-3 py-1.5 text-left text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                          }
                        >
                          {c.title}
                        </button>
                        <button
                          type="button"
                          aria-label={`Delete conversation ${c.title}`}
                          onClick={() =>
                            void ipc.deleteConversation(c.id).then(() => {
                              setConversations((prev) => prev.filter((x) => x.id !== c.id));
                              if (activeId === c.id) {
                                setActiveId(null);
                                setMessages([]);
                                setAttachments([]);
                              }
                            })
                          }
                          className="hidden group-hover:inline-flex rounded-full p-1 text-[var(--text-muted)] hover:text-[var(--danger)]"
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        <div className="flex items-center gap-2 min-w-0">
          <select
            aria-label="Model selector"
            value={selectedModelId}
            onChange={(e) => setSelectedModelId(e.target.value)}
            className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1 text-xs font-medium text-[var(--text-secondary)] hover:border-[var(--border-strong)] max-w-[200px] focus:outline-none"
          >
            <option value="">Auto router</option>
            {models.map((m) => (
              <option key={m.id} value={m.id}>
                {m.display_name}
              </option>
            ))}
          </select>
          {models.length === 0 && (
            <button
              type="button"
              onClick={() => {
                setActiveSettingsSection("ai_providers");
                setActiveNav("settings");
              }}
              className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1 text-[11.5px] font-medium text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors"
            >
              Connect provider
            </button>
          )}
          {activeId && (
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={() => void handleExport("md")}
                className="inline-flex items-center gap-1 rounded-full border border-[var(--border-subtle)] px-2.5 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                <Download className="h-3 w-3" />
                MD
              </button>
              <button
                type="button"
                onClick={() => void handleExport("json")}
                className="inline-flex items-center gap-1 rounded-full border border-[var(--border-subtle)] px-2.5 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                JSON
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Message stream / Centered Talk. Think. Ship. canvas */}
      <div className="surface-scroll flex flex-1 flex-col px-6 py-4">
        {showEmptyCenterpiece ? (
          <div className="m-auto flex max-w-md flex-col items-center text-center py-10">
            <AgentPfp agentKey={activeAgentId} size="lg" className="h-28 w-28" />
            <h2 className="mt-4 text-3xl font-semibold tracking-tight text-[var(--text-primary)] sm:text-[34px]">
              Talk. Think. <span className="text-[var(--text-muted)]">Ship.</span>
            </h2>
            <p className="mt-2 text-[14px] text-[var(--text-secondary)]">
              Your local-first AI assistant, powered by Juno.
            </p>
            {approvals.length > 0 && (
              <div className="mt-6 w-full space-y-2.5 text-left">
                {approvals.slice(0, 3).map((req) => (
                  <motion.div
                    key={req.id}
                    initial={{ opacity: 0, y: 10, scale: 0.96 }}
                    animate={{ opacity: 1, y: 0, scale: 1 }}
                    transition={{ type: "spring", stiffness: 420, damping: 30 }}
                    className="liquid-glass rounded-3xl border border-[var(--accent-warm)]/40 p-4 shadow-lg"
                  >
                    <div className="flex items-start gap-3">
                      <AgentPfp agentKey={req.actor_id ?? "sentinel"} size="sm" working />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)]">
                          <ShieldAlert className="h-3.5 w-3.5 text-[var(--accent-warm)] shrink-0" />
                          <span className="truncate">Permission needed · {req.action}</span>
                        </div>
                        <p className="mt-0.5 text-[11.5px] text-[var(--text-secondary)] truncate">
                          {req.domain} · {req.resource}
                        </p>
                        <div className="mt-3 flex flex-wrap gap-1.5">
                          <button
                            type="button"
                            onClick={() => void decideApproval(req.id, "approve_once")}
                            className="rounded-full bg-[var(--accent)] px-3 py-1 text-[11.5px] font-medium text-[var(--accent-ink)] hover:opacity-90"
                          >
                            Approve once
                          </button>
                          <button
                            type="button"
                            onClick={() => void decideApproval(req.id, "approve_and_create_rule")}
                            className="rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1 text-[11.5px] font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          >
                            Always allow
                          </button>
                          <button
                            type="button"
                            onClick={() => void decideApproval(req.id, "deny")}
                            className="rounded-full px-3 py-1 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--danger)]"
                          >
                            Deny
                          </button>
                        </div>
                      </div>
                    </div>
                  </motion.div>
                ))}
              </div>
            )}
          </div>
        ) : (
          <AsyncView
            state={loading ? "loading" : error && !isPreviewNoBackend ? "error" : "ready"}
            error={error}
            onRetry={() => void loadBootstrap()}
          >
            <div className="mx-auto w-full max-w-2xl space-y-4 py-4">
                {messages.map((m) => (
                  <motion.article
                    key={m.id}
                    initial={{ opacity: 0, y: 8, scale: 0.985 }}
                    animate={{ opacity: 1, y: 0, scale: 1 }}
                    transition={{ type: "spring", stiffness: 420, damping: 32 }}
                    className={
                      m.role === "user"
                        ? "group ml-auto w-fit max-w-[76%] rounded-[20px] border border-[var(--border-subtle)] bg-[var(--bubble-user)] px-4 py-2.5 text-[13.5px] text-[var(--bubble-user-ink)]"
                        : "group flex items-start gap-2.5 max-w-[88%]"
                    }
                  >
                    {m.role !== "user" && (
                      <div className="mt-0.5 shrink-0">
                        <AgentPfp agentKey={m.agent_key ?? "juno"} size="sm" />
                      </div>
                    )}
                    <div
                      className={
                        m.role === "user"
                          ? "min-w-0 space-y-1"
                          : "min-w-0 flex-1 space-y-1.5 rounded-[20px] bg-[var(--bubble-assistant)] px-4 py-3 overflow-hidden"
                      }
                    >
                      {m.role !== "user" && m.agent_key && m.agent_key !== "juno" && (
                        <div className="text-[11px] font-semibold capitalize text-[var(--text-secondary)]">
                          {m.agent_key}
                        </div>
                      )}
                      {m.role === "user" ? (
                        <p className="whitespace-pre-wrap break-words">{m.content}</p>
                      ) : (
                        (() => {
                          const actions: string[] = [];
                          const cleaned = m.content
                            .replace(/\[\[ACTION:([^\]]+)\]\]\n?/g, (_, label: string) => {
                              actions.push(label.trim());
                              return "";
                            })
                            .replace(/\[\[TOOL:[\s\S]*?(?:\]\]|$)/g, "")
                            .trim();
                          return (
                            <div className="space-y-2">
                              {actions.length > 0 && (
                                <div className="flex flex-wrap gap-1.5">
                                  {actions.map((act, idx) => (
                                    <span
                                      key={`${m.id}-act-${idx}`}
                                      className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]"
                                    >
                                      <span className="h-1.5 w-1.5 rounded-full bg-[var(--success)]" />
                                      {act}
                                    </span>
                                  ))}
                                </div>
                              )}
                              <MarkdownMessage
                                content={cleaned || (actions.length > 0 ? "" : m.error_message ? "" : "…")}
                              />
                            </div>
                          );
                        })()
                      )}
                      {m.error_message && (
                        <p className="text-xs text-[var(--danger)] break-words [overflow-wrap:anywhere]">
                          {m.error_message}
                        </p>
                      )}
                      <div
                        className={
                          m.role === "user"
                            ? "flex flex-wrap items-center justify-end gap-2 text-[10px] opacity-0 group-hover:opacity-75 transition-opacity"
                            : "flex flex-wrap items-center gap-2 pt-0.5 text-[10.5px] text-[var(--text-muted)] opacity-70 group-hover:opacity-100 transition-opacity"
                        }
                      >
                        {m.role !== "user" && m.status !== "completed" && <span>{m.status}</span>}
                        {m.input_tokens + m.output_tokens > 0 && (
                          <span className="tabular-nums">
                            {m.input_tokens + m.output_tokens} tok
                          </span>
                        )}
                        {m.cost_usd !== null && (
                          <span className="tabular-nums">
                            ${m.cost_usd.toFixed(5)} ({m.cost_kind})
                          </span>
                        )}
                        {m.latency_ms !== null && <span className="tabular-nums">{m.latency_ms} ms</span>}
                        <button
                          type="button"
                          aria-label="Copy message"
                          onClick={() => void navigator.clipboard?.writeText(m.content)}
                          className="rounded p-0.5 hover:text-[var(--text-primary)]"
                        >
                          <Copy className="h-3 w-3" />
                        </button>
                        {activeId && (
                          <button
                            type="button"
                            aria-label="Branch from message"
                            onClick={() =>
                              void ipc.branchConversation(activeId, m.id).then((b) => {
                                setConversations((prev) => [b, ...prev]);
                                setActiveId(b.id);
                              })
                            }
                            className="rounded p-0.5 hover:text-[var(--text-primary)]"
                          >
                            <GitFork className="h-3 w-3" />
                          </button>
                        )}
                        {m.role === "assistant" && (
                          <>
                            <button
                              type="button"
                              aria-label="Speak response aloud"
                              onClick={() =>
                                void ipc
                                  .speakTtsText(m.content)
                                  .catch((err) => setStatus(toAppError(err).message))
                              }
                              className="rounded p-0.5 hover:text-[var(--text-primary)]"
                            >
                              <Volume2 className="h-3 w-3" />
                            </button>
                            <button
                              type="button"
                              aria-label="Save response"
                              onClick={() =>
                                void ipc
                                  .saveChatResponse(
                                    activeId,
                                    m.id,
                                    m.content.slice(0, 48) || "Saved response",
                                    m.content,
                                    [],
                                  )
                                  .then(() => setStatus("Saved response."))
                              }
                              className="rounded p-0.5 hover:text-[var(--text-primary)]"
                            >
                              <Bookmark className="h-3 w-3" />
                            </button>
                            <button
                              type="button"
                              aria-label="Regenerate reply"
                              onClick={() => {
                                const lastUser = [...messages]
                                  .reverse()
                                  .find((x) => x.role === "user");
                                if (lastUser) void handleSend(lastUser.content, true);
                              }}
                              className="rounded p-0.5 hover:text-[var(--text-primary)]"
                            >
                              <RefreshCw className="h-3 w-3" />
                            </button>
                          </>
                        )}
                      </div>
                    </div>
                  </motion.article>
                ))}
                {streamingMsgId && (
                  <motion.article
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    className="flex items-start gap-2.5 max-w-[88%]"
                  >
                    <AgentPfp agentKey={activeAgentId} size="sm" working />
                    <div className="min-w-0 flex-1 space-y-1.5 rounded-[20px] bg-[var(--bubble-assistant)] px-4 py-3">
                      <div className="flex items-center gap-2 text-[11px] font-medium text-[var(--success)]">
                        <span className="h-1.5 w-1.5 rounded-full bg-[var(--success)] animate-pulse" />
                        <span className="capitalize">{activeAgentId} is working…</span>
                      </div>
                      <MarkdownMessage
                        content={
                          streamingText.replace(/\[\[TOOL:[\s\S]*?(?:\]\]|$)/g, "").trim() ||
                          (streamingText.includes("[[TOOL:")
                            ? "Running action on your Mac…"
                            : "Thinking…")
                        }
                      />
                    </div>
                  </motion.article>
                )}
                <AnimatePresence>
                  {approvals.map((req) => (
                    <motion.div
                      key={req.id}
                      initial={{ opacity: 0, y: 12, scale: 0.96 }}
                      animate={{ opacity: 1, y: 0, scale: 1 }}
                      exit={{ opacity: 0, y: -8, scale: 0.96 }}
                      transition={{ type: "spring", stiffness: 420, damping: 30 }}
                      className="liquid-glass mx-auto max-w-lg rounded-3xl border border-[var(--accent-warm)]/40 p-4 shadow-lg"
                    >
                      <div className="flex items-start gap-3">
                        <AgentPfp agentKey={req.actor_id ?? "sentinel"} size="sm" working />
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)]">
                            <ShieldAlert className="h-3.5 w-3.5 text-[var(--accent-warm)] shrink-0" />
                            <span className="truncate">Permission needed · {req.action}</span>
                          </div>
                          <p className="mt-0.5 text-[11.5px] text-[var(--text-secondary)] truncate">
                            {req.domain} · {req.resource}
                          </p>
                          <div className="mt-3 flex flex-wrap gap-1.5">
                            <button
                              type="button"
                              onClick={() => void decideApproval(req.id, "approve_once")}
                              className="rounded-full bg-[var(--accent)] px-3 py-1 text-[11.5px] font-medium text-[var(--accent-ink)] hover:opacity-90"
                            >
                              Approve once
                            </button>
                            <button
                              type="button"
                              onClick={() => void decideApproval(req.id, "approve_and_create_rule")}
                              className="rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3 py-1 text-[11.5px] font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                            >
                              Always allow
                            </button>
                            <button
                              type="button"
                              onClick={() => void decideApproval(req.id, "deny")}
                              className="rounded-full px-3 py-1 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--danger)]"
                            >
                              Deny
                            </button>
                          </div>
                        </div>
                      </div>
                    </motion.div>
                  ))}
                </AnimatePresence>
              </div>
          </AsyncView>
        )}
      </div>

      {/* Centered Floating Pill Composer (exact match to mockup!) */}
      <div className="bg-[var(--bg-app)] px-6 pb-7 pt-2">
        <div className="mx-auto max-w-2xl space-y-2">
          {slashMatches.length > 0 && (
            <div className="liquid-glass rounded-2xl border border-[var(--border-strong)] p-1.5 max-h-44 surface-scroll">
              {slashMatches.map((cmd) => (
                <button
                  key={cmd.command}
                  type="button"
                  onClick={() => setDraft(`${cmd.command} `)}
                  className="flex w-full items-center justify-between rounded-xl px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
                >
                  <span className="font-mono text-[var(--text-primary)]">{cmd.command}</span>
                  <span className="text-[11px] text-[var(--text-muted)]">
                    {cmd.active_now ? cmd.description : `Phase ${cmd.phase}`}
                  </span>
                </button>
              ))}
            </div>
          )}
          {attachments.length > 0 && (
            <div className="flex flex-wrap gap-1.5 px-2">
              {attachments.map((att) => (
                <span
                  key={att.id}
                  className="rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2.5 py-0.5 text-[11px] text-[var(--text-secondary)]"
                >
                  {att.filename}
                </span>
              ))}
            </div>
          )}
          {status && <p className="px-3 text-[11px] text-[var(--text-secondary)]">{status}</p>}
          <div className="flex items-end gap-2 rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] px-3.5 py-2 shadow-[0_4px_20px_rgba(0,0,0,0.04)] focus-within:border-[var(--ring)] transition-colors">
            <input
              ref={fileInputRef}
              type="file"
              className="hidden"
              onChange={(e) => {
                const file = e.target.files?.[0];
                if (file) void handleUpload(file);
                e.target.value = "";
              }}
            />
            <button
              type="button"
              aria-label="Attach file"
              onClick={() => fileInputRef.current?.click()}
              className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
            >
              <Paperclip className="h-4 w-4" />
            </button>
            <textarea
              rows={1}
              aria-label="Chat message"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  void handleSend();
                }
              }}
              placeholder="Ask Juno anything..."
              className="max-h-40 flex-1 resize-none bg-transparent py-1.5 text-[14px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
            />
            <button
              type="button"
              aria-label="Voice dictation"
              title="Dictate with microphone"
              onClick={() =>
                void ipc
                  .captureAndTranscribeVoice("ptt_toggle", activeId, 30)
                  .then((session) => {
                    if (session.transcript) {
                      setDraft((prev) =>
                        prev ? `${prev} ${session.transcript}` : (session.transcript ?? ""),
                      );
                    }
                  })
                  .catch((err) => setStatus(toAppError(err).message))
              }
              className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
            >
              <Mic className="h-4 w-4" />
            </button>
            {streamingMsgId ? (
              <button
                type="button"
                aria-label="Stop generation"
                onClick={handleStop}
                className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--danger)] text-white shadow-sm"
              >
                <Square className="h-3.5 w-3.5" />
              </button>
            ) : (
              <button
                type="button"
                aria-label="Send message"
                onClick={() => void handleSend()}
                disabled={!draft.trim()}
                className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--accent)] text-[var(--accent-ink)] shadow-sm transition-transform hover:scale-105 disabled:opacity-35"
              >
                <ArrowUp className="h-4 w-4" />
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
