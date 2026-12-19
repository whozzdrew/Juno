import { useState } from "react";
import { FolderPlus, MessageSquarePlus, Trash2 } from "lucide-react";
import { cn } from "@/lib/utils";
import type { ConversationFolder, ConversationRecord } from "@/types/ipc";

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
    <aside className="flex h-full w-[248px] shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-sidebar)]">
      <div className="p-3 space-y-2 border-b border-[var(--border-subtle)]">
        <div className="flex gap-1.5">
          <button
            type="button"
            onClick={onNewChat}
            className="flex flex-1 items-center justify-center gap-1.5 rounded-lg bg-[var(--accent)] px-2.5 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
          >
            <MessageSquarePlus className="h-3.5 w-3.5" />
            New chat
          </button>
          <button
            type="button"
            aria-label="New folder"
            title="New folder"
            onClick={() => setAddingFolder((v) => !v)}
            className="rounded-lg border border-[var(--border-strong)] p-1.5 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          >
            <FolderPlus className="h-3.5 w-3.5" />
          </button>
        </div>
        {addingFolder && (
          <form
            className="flex gap-1"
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
              className="flex-1 min-w-0 rounded-md border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
            />
            <button
              type="submit"
              className="rounded-md bg-[var(--bg-elevated)] px-2 py-1 text-[11px] text-[var(--text-primary)]"
            >
              Add
            </button>
          </form>
        )}
        <input
          type="text"
          aria-label="Filter conversations"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
          placeholder="Filter chats…"
          className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
        />
      </div>

      <div className="surface-scroll flex-1 p-2 space-y-2">
        {folders.length > 0 && (
          <div className="space-y-1">
            {folders.map((f) => (
              <div key={f.id} className="px-2 py-1 text-[10.5px] font-medium uppercase tracking-wider text-[var(--text-muted)]">
                {f.name}
              </div>
            ))}
          </div>
        )}

        {visible.length === 0 ? (
          <p className="px-2 py-6 text-center text-xs text-[var(--text-muted)]">
            No conversations yet.
          </p>
        ) : (
          <ul className="space-y-0.5">
            {visible.map((c) => {
              const active = c.id === activeId;
              return (
                <li key={c.id} className="group flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => onSelect(c.id)}
                    className={cn(
                      "flex-1 min-w-0 truncate rounded-lg px-2.5 py-1.5 text-left text-xs transition-colors",
                      active
                        ? "bg-[var(--bg-elevated)] font-medium text-[var(--text-primary)]"
                        : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]",
                    )}
                  >
                    {c.title}
                  </button>
                  <button
                    type="button"
                    aria-label={`Delete conversation ${c.title}`}
                    onClick={() => onDelete(c.id)}
                    className="hidden group-hover:inline-flex rounded p-1 text-[var(--text-muted)] hover:text-[var(--danger)]"
                  >
                    <Trash2 className="h-3 w-3" />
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
