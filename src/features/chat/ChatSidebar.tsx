import { useState } from "react";
import { FolderPlus, Plus, Search, Trash2 } from "lucide-react";
import { cn } from "@/lib/utils";
import type { ConversationFolder, ConversationRecord } from "@/types/ipc";

const THREAD_AVATAR_PALETTE = [
  "bg-emerald-500/18 text-emerald-600 dark:text-emerald-300",
  "bg-amber-500/18 text-amber-600 dark:text-amber-300",
  "bg-violet-500/18 text-violet-600 dark:text-violet-300",
  "bg-sky-500/18 text-sky-600 dark:text-sky-300",
  "bg-rose-500/18 text-rose-600 dark:text-rose-300",
];

interface ChatSidebarProps {
  conversations: ConversationRecord[];
  folders: ConversationFolder[];
  activeId: string | null;
  onSelect: (id: string) => void;
  onNewChat: () => void;
  onDelete: (id: string) => void;
  onCreateFolder: (name: string) => void;
}

export function ChatSidebar({
  conversations,
  folders,
  activeId,
  onSelect,
  onNewChat,
  onDelete,
  onCreateFolder,
}: ChatSidebarProps) {
  const [filter, setFilter] = useState("");
  const [folderDraft, setFolderDraft] = useState("");
  const [addingFolder, setAddingFolder] = useState(false);

  const visible = conversations.filter((c) =>
    filter.trim() ? c.title.toLowerCase().includes(filter.trim().toLowerCase()) : true,
  );

  return (
    <aside className="liquid-sidebar flex h-full w-[256px] shrink-0 flex-col border-r border-[var(--border-subtle)]">
      <div className="p-3 space-y-2.5">
        <div className="flex items-center gap-1.5">
          <div className="relative flex-1">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              type="text"
              aria-label="Filter conversations"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Search"
              className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)]/85 py-1.5 pl-8 pr-2.5 text-xs text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--border-strong)] focus:outline-none"
            />
          </div>
          <button
            type="button"
            onClick={onNewChat}
            aria-label="New chat"
            title="New chat"
            className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[var(--accent)] text-[var(--accent-ink)] shadow-sm hover:opacity-90 transition-opacity"
          >
            <Plus className="h-4 w-4" />
          </button>
          <button
            type="button"
            aria-label="New folder"
            title="New folder"
            onClick={() => setAddingFolder((v) => !v)}
            className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] transition-colors"
          >
            <FolderPlus className="h-3.5 w-3.5" />
          </button>
        </div>

        {addingFolder && (
          <form
            className="flex gap-1.5"
            onSubmit={(e) => {
              e.preventDefault();
              if (!folderDraft.trim()) return;
              onCreateFolder(folderDraft.trim());
              setFolderDraft("");
              setAddingFolder(false);
            }}
          >
            <input
              type="text"
              value={folderDraft}
              onChange={(e) => setFolderDraft(e.target.value)}
              placeholder="Folder name"
              className="flex-1 min-w-0 rounded-xl border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
            />
            <button
              type="submit"
              className="rounded-xl bg-[var(--bg-elevated)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-primary)]"
            >
              Add
            </button>
          </form>
        )}
      </div>

      <div className="surface-scroll flex-1 px-2.5 pb-3 space-y-2">
        {folders.length > 0 && (
          <div className="space-y-0.5 px-1">
            {folders.map((f) => (
              <div
                key={f.id}
                className="px-2 py-1 text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]"
              >
                {f.name}
              </div>
            ))}
          </div>
        )}

        {visible.length === 0 ? (
          <p className="px-3 py-8 text-center text-xs text-[var(--text-muted)]">
            No conversations yet.
          </p>
        ) : (
          <ul className="space-y-1">
            {visible.map((c, idx) => {
              const active = c.id === activeId;
              const tone = THREAD_AVATAR_PALETTE[idx % THREAD_AVATAR_PALETTE.length];
              const letter = (c.title.trim()[0] ?? "J").toUpperCase();
              return (
                <li key={c.id} className="group flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => onSelect(c.id)}
                    className={cn(
                      "flex flex-1 min-w-0 items-center gap-2.5 rounded-2xl px-2.5 py-2 text-left transition-all",
                      active
                        ? "bg-[var(--bg-elevated)] text-[var(--text-primary)] shadow-[0_1px_2px_rgba(0,0,0,0.04)]"
                        : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
                    )}
                  >
                    <span
                      className={cn(
                        "flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-xs font-semibold",
                        tone,
                      )}
                    >
                      {letter}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[13px] font-medium text-[var(--text-primary)]">
                        {c.title}
                      </span>
                      <span className="block truncate text-[11px] text-[var(--text-muted)]">
                        {c.routing_mode === "auto" ? "Auto-routed" : "Pinned model"}
                      </span>
                    </span>
                  </button>
                  <button
                    type="button"
                    aria-label={`Delete conversation ${c.title}`}
                    onClick={() => onDelete(c.id)}
                    className="hidden group-hover:inline-flex rounded-full p-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--danger)]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </aside>
  );
}
