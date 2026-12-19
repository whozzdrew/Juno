import { useEffect, useRef, useState } from "react";
import { Search } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { useDialogFocus } from "@/hooks/useDialogFocus";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type { AppError, SearchHit } from "@/types/ipc";
import { NAV_ITEMS, type NavId } from "@/types/nav";

const VALID_NAV_IDS = new Set<string>(NAV_ITEMS.map((item) => item.id));

export function GlobalSearchModal() {
  const open = useAppStore((s) => s.globalSearchOpen);
  if (!open) return null;
  return <GlobalSearchDialog />;
}

function GlobalSearchDialog() {
  const setOpen = useAppStore((s) => s.setGlobalSearchOpen);
  const setActiveNav = useAppStore((s) => s.setActiveNav);

  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useDialogFocus(dialogRef, inputRef);

  useEffect(() => {
    const trimmed = query.trim();
    if (!trimmed) return;

    let cancelled = false;
    const handle = window.setTimeout(() => {
      ipc
        .searchGlobal(trimmed, 25)
        .then((res) => {
          if (!cancelled) {
            setHits(res);
            setSelectedIndex(0);
            setError(null);
          }
        })
        .catch((err) => {
          if (!cancelled) setError(toAppError(err));
        })
        .finally(() => {
          if (!cancelled) setLoading(false);
        });
    }, 160);

    return () => {
      cancelled = true;
      window.clearTimeout(handle);
    };
  }, [query]);

  const handleChange = (value: string) => {
    setQuery(value);
    if (!value.trim()) {
      setHits([]);
      setSelectedIndex(0);
      setError(null);
      setLoading(false);
    } else {
      setLoading(true);
      setError(null);
    }
  };

  const selectHit = (hit: SearchHit) => {
    if (VALID_NAV_IDS.has(hit.route_link)) {
      setActiveNav(hit.route_link as NavId);
    }
    setOpen(false);
  };

  const optionDomId = (idx: number) => `global-search-hit-${idx}`;
  const activeHit = stateReady(loading, error, query, hits) ? hits[selectedIndex] : undefined;

  const state = loading
    ? "loading"
    : error
      ? "error"
      : query.trim() && hits.length === 0
        ? "empty"
        : "ready";

  return (
    <div
      ref={dialogRef}
      tabIndex={-1}
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 pt-[14vh] px-4"
      role="dialog"
      aria-modal="true"
      aria-label="Global Search"
      onClick={() => setOpen(false)}
    >
      <div
        className="w-full max-w-xl overflow-hidden rounded-2xl border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 border-b border-[var(--border-subtle)] px-4 py-3">
          <Search className="h-4 w-4 text-[var(--text-muted)] shrink-0" />
          <input
            ref={inputRef}
            type="text"
            role="combobox"
            aria-expanded={hits.length > 0}
            aria-controls="global-search-listbox"
            aria-activedescendant={activeHit ? optionDomId(selectedIndex) : undefined}
            aria-label="Search local index"
            value={query}
            onChange={(e) => handleChange(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                setOpen(false);
              } else if (e.key === "ArrowDown" && hits.length > 0) {
                e.preventDefault();
                setSelectedIndex((i) => (i + 1) % hits.length);
              } else if (e.key === "ArrowUp" && hits.length > 0) {
                e.preventDefault();
                setSelectedIndex((i) => (i - 1 + hits.length) % hits.length);
              } else if (e.key === "Enter" && hits[selectedIndex]) {
                e.preventDefault();
                selectHit(hits[selectedIndex]);
              }
            }}
            placeholder="Search local SQLite FTS5 index…"
            className="w-full bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          <kbd className="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
            Esc
          </kbd>
        </div>

        <div className="surface-scroll max-h-[380px] p-3">
          {!query.trim() ? (
            <p className="py-10 text-center text-xs text-[var(--text-muted)]">
              Searches indexed local memory items via SQLite FTS5. Encrypted items are excluded.
              Conversations, notes, tasks, and research sources join in Phases 2 and 9.
            </p>
          ) : (
            <AsyncView
              state={state}
              error={error}
              emptyTitle="No matches found"
              emptyDescription={`No indexed items matched “${query.trim()}”.`}
            >
              <ul id="global-search-listbox" role="listbox" aria-label="Search results" className="space-y-1.5">
                {hits.map((hit, idx) => (
                  <li key={`${hit.entity_type}:${hit.entity_id}`} role="none">
                    <button
                      id={optionDomId(idx)}
                      type="button"
                      role="option"
                      aria-selected={idx === selectedIndex}
                      onMouseEnter={() => setSelectedIndex(idx)}
                      onClick={() => selectHit(hit)}
                      className={
                        idx === selectedIndex
                          ? "w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-elevated)] p-3 text-left transition-colors"
                          : "w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3 text-left hover:border-[var(--border-strong)] transition-colors"
                      }
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-medium text-[var(--text-primary)] truncate">
                          {hit.title}
                        </span>
                        <span className="text-[10px] uppercase tracking-wide text-[var(--text-muted)]">
                          {hit.entity_type}
                        </span>
                      </div>
                      <p className="mt-1 text-[11.5px] text-[var(--text-secondary)] line-clamp-2">
                        {hit.snippet.replaceAll("<mark>", "").replaceAll("</mark>", "")}
                      </p>
                    </button>
                  </li>
                ))}
              </ul>
            </AsyncView>
          )}
        </div>
      </div>
    </div>
  );
}

function stateReady(
  loading: boolean,
  error: AppError | null,
  query: string,
  hits: SearchHit[],
): boolean {
  return !loading && !error && Boolean(query.trim()) && hits.length > 0;
}
