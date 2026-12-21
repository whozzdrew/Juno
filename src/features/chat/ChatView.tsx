import { useCallback, useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import {
  ArrowUp,
  Bookmark,
  Copy,
  Download,
  GitFork,
  Mic,
  Plus,
  RefreshCw,
  Square,
  Volume2,
} from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { JunoMark } from "@/components/ui/JunoMark";
import { ChatSidebar } from "@/features/chat/ChatSidebar";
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

  const [conversations, setConversations] = useState<ConversationRecord[]>([]);
  const [folders, setFolders] = useState<ConversationFolder[]>([]);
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

  const handleSend = async (overrideContent?: string, regenerate = false) => {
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
      };
      if (regenerate) {
        await ipc.regenerateChatReply(input, onChunk);
      } else {
        await ipc.sendChatMessage(input, onChunk);
      }
      await loadMessages(targetConvId);
      setConversations(await ipc.listConversations());
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setStreamingMsgId(null);
      setStreamingText("");
    }
  };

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

  return (
    <div className="flex h-full min-h-0">
      <ChatSidebar
        conversations={conversations}
        folders={folders}
        activeId={activeId}
        onSelect={setActiveId}
        onNewChat={() => void handleNewChat()}
        onDelete={(id) =>
          void ipc.deleteConversation(id).then(() => {
            setConversations((prev) => prev.filter((c) => c.id !== id));
            if (activeId === id) {
              setActiveId(null);
              setMessages([]);
              setAttachments([]);
            }
          })
        }
        onCreateFolder={(name) =>
          void ipc.createChatFolder(name).then((f) => setFolders((prev) => [...prev, f]))
        }
      />

      <div className="flex min-w-0 flex-1 flex-col">
        {/* Clean Chat header */}
        <div className="flex h-12 shrink-0 items-center justify-between gap-3 px-6">
          <div className="flex items-center gap-2 min-w-0">
            <select
              aria-label="Model selector"
              value={selectedModelId}
              onChange={(e) => setSelectedModelId(e.target.value)}
              className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-elevated)]/70 px-3 py-1 text-xs font-medium text-[var(--text-primary)] max-w-[240px] focus:border-[var(--border-strong)] focus:outline-none"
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
                Connect a provider
              </button>
            )}
          </div>
          {activeId && (
            <div className="flex items-center gap-1.5">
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

        {/* Message stream */}
        <div className="surface-scroll flex-1 px-6 py-6">
          <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error} onRetry={() => void loadBootstrap()}>
            {messages.length === 0 && !streamingMsgId ? (
              <div className="mx-auto flex max-w-lg flex-col items-center py-16 text-center">
                <JunoMark size="md" variant="badge" />
                <h2 className="mt-4 text-base font-semibold text-[var(--text-primary)]">
                  Start a real conversation
                </h2>
                <p className="mt-1 text-xs text-[var(--text-secondary)]">
                  Connect an API provider or local Ollama instance in Settings → AI Providers. Type{" "}
                  <span className="font-mono">/</span> to inspect available slash commands.
                </p>
              </div>
            ) : (
              <div className="mx-auto max-w-2xl space-y-4">
                {messages.map((m) => (
                  <motion.article
                    key={m.id}
                    initial={{ opacity: 0, y: 8, scale: 0.985 }}
                    animate={{ opacity: 1, y: 0, scale: 1 }}
                    transition={{ type: "spring", stiffness: 420, damping: 32 }}
                    className={
                      m.role === "user"
                        ? "group ml-auto max-w-[80%] rounded-[22px] bg-[var(--bubble-user)] px-4 py-2.5 text-[13.5px] text-[var(--bubble-user-ink)] shadow-sm"
                        : "group flex items-start gap-2.5 max-w-[88%]"
                    }
                  >
                    {m.role !== "user" && (
                      <div className="mt-0.5 shrink-0">
                        <JunoMark size="sm" variant="badge" />
                      </div>
                    )}
                    <div
                      className={
                        m.role === "user"
                          ? "min-w-0 space-y-1"
                          : "min-w-0 flex-1 space-y-1.5 rounded-[20px] bg-[var(--bubble-assistant)] px-4 py-3"
                      }
                    >
                      {m.role === "user" ? (
                        <p className="whitespace-pre-wrap">{m.content}</p>
                      ) : (
                        <MarkdownMessage content={m.content || (m.error_message ? "" : "…")} />
                      )}
                      {m.error_message && (
                        <p className="text-xs text-[var(--danger)]">{m.error_message}</p>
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
                    <JunoMark size="sm" variant="badge" />
                    <div className="min-w-0 flex-1 rounded-[20px] bg-[var(--bubble-assistant)] px-4 py-3">
                      <MarkdownMessage content={streamingText || "Streaming…"} />
                    </div>
                  </motion.article>
                )}
              </div>
            )}
          </AsyncView>
        </div>

        {/* Floating Liquid Glass Pill Composer (Grokbot-style) */}
        <div className="bg-[var(--bg-app)] px-5 pb-4 pt-2">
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
            {status && <p className="px-2 text-[11px] text-[var(--text-secondary)]">{status}</p>}
            <div className="liquid-glass flex items-end gap-2 rounded-[26px] border border-[var(--border-strong)] px-2.5 py-2">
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
                className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
              >
                <Plus className="h-4 w-4" />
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
                placeholder="Message Juno…"
                className="max-h-40 flex-1 resize-none bg-transparent py-1.5 text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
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
    </div>
  );
}
