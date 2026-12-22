import { useEffect, useState } from "react";
import {
  Bookmark,
  ExternalLink,
  Globe,
  History,
  Plus,
  Send,
  ShieldCheck,
  Sparkles,
  X,
} from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type {
  AppError,
  BrowserBookmarkRecord,
  BrowserHistoryRecord,
  BrowserProfileRecord,
  BrowserTabRecord,
  ExtractedPageData,
} from "@/types/ipc";

/**
 * Clean ChatGPT-Operator-style Built-in Browser:
 * - Chrome/Arc-style top tab strip + centered rounded address bar
 * - One-click Live Native Webview window + clean reader/DOM inspector viewport
 * - Floating bottom "Ask Juno about this page" bar + approval-gated form submit
 */
export function BrowserView() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const [profiles, setProfiles] = useState<BrowserProfileRecord[]>([]);
  const [activeProfileId, setActiveProfileId] = useState<string>("");
  const [tabs, setTabs] = useState<BrowserTabRecord[]>([]);
  const [activeTabId, setActiveTabId] = useState<string | null>(null);
  const [urlInput, setUrlInput] = useState("https://example.com");
  const [dom, setDom] = useState<ExtractedPageData | null>(null);
  const [bookmarks, setBookmarks] = useState<BrowserBookmarkRecord[]>([]);
  const [history, setHistory] = useState<BrowserHistoryRecord[]>([]);
  const [drawer, setDrawer] = useState<"none" | "bookmarks" | "history">("none");
  const [agentPrompt, setAgentPrompt] = useState("");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listBrowserProfiles()
      .then(async (p) => {
        if (cancelled) return;
        setProfiles(p);
        const profId = p[0]?.id ?? "";
        setActiveProfileId(profId);
        if (profId) {
          const [t, b, h] = await Promise.all([
            ipc.listBrowserTabs(profId),
            ipc.listBrowserBookmarks(profId),
            ipc.listBrowserHistory(profId, 25),
          ]);
          if (cancelled) return;
          setTabs(t);
          setActiveTabId(t[0]?.id ?? null);
          if (t[0]?.url) setUrlInput(t[0].url);
          setBookmarks(b);
          setHistory(h);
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

  const navigateAndExtract = async (targetUrl?: string) => {
    const raw = (targetUrl ?? urlInput).trim();
    if (!raw || !activeProfileId) return;
    const normalized = /^https?:\/\//i.test(raw) ? raw : `https://${raw}`;
    setUrlInput(normalized);
    setBusy(true);
    setStatus(null);
    try {
      let tabId = activeTabId;
      if (!tabId) {
        const created = await ipc.openBrowserTab(activeProfileId, normalized);
        setTabs((prev) => [...prev, created]);
        setActiveTabId(created.id);
        tabId = created.id;
      } else {
        const updated = await ipc.navigateBrowserTab(tabId, normalized);
        setTabs((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
      }
      const extracted = await ipc.extractBrowserPageDom(activeProfileId, normalized);
      setDom(extracted);
      setHistory(await ipc.listBrowserHistory(activeProfileId, 25).catch(() => history));
    } catch (err) {
      setStatus(toAppError(err).message);
    } finally {
      setBusy(false);
    }
  };

  const handleOpenLiveWebview = async () => {
    const raw = urlInput.trim();
    if (!raw) return;
    const normalized = /^https?:\/\//i.test(raw) ? raw : `https://${raw}`;
    try {
      await ipc.openBrowserWebviewWindow(normalized, dom?.title || "Juno Browser");
      setStatus(`Opened live isolated webview for ${normalized}`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleBookmark = async () => {
    if (!activeProfileId || !urlInput.trim()) return;
    try {
      const bm = await ipc.addBrowserBookmark(
        activeProfileId,
        dom?.title || urlInput.trim(),
        urlInput.trim(),
      );
      setBookmarks((prev) => [bm, ...prev]);
      setStatus(`Bookmarked ${bm.title}`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleCloseTab = async (tabId: string) => {
    try {
      await ipc.closeBrowserTab(tabId);
      setTabs((prev) => {
        const next = prev.filter((t) => t.id !== tabId);
        if (activeTabId === tabId) setActiveTabId(next[0]?.id ?? null);
        return next;
      });
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="flex h-full flex-col overflow-hidden bg-[var(--bg-app)]">
      {/* Sleek Arc/Chrome-style top tab bar + centered address bar */}
      <div className="border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 pt-3 pb-3">
        <div className="mx-auto max-w-5xl space-y-2.5">
          {/* Tab strip */}
          <div className="flex items-center gap-1.5 overflow-x-auto">
            {tabs.map((tab) => (
              <div
                key={tab.id}
                onClick={() => {
                  setActiveTabId(tab.id);
                  setUrlInput(tab.url);
                }}
                className={`group flex max-w-[200px] cursor-pointer items-center gap-2 rounded-full px-3 py-1 text-xs transition-colors ${
                  activeTabId === tab.id
                    ? "bg-[var(--bg-app)] font-medium text-[var(--text-primary)] shadow-xs border border-[var(--border-subtle)]"
                    : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                <Globe className="h-3 w-3 shrink-0 opacity-60" />
                <span className="truncate">{tab.title || tab.url}</span>
                <button
                  type="button"
                  aria-label={`Close ${tab.title || tab.url}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    void handleCloseTab(tab.id);
                  }}
                  className="rounded-full p-0.5 opacity-0 hover:bg-[var(--bg-hover)] group-hover:opacity-100"
                >
                  <X className="h-2.5 w-2.5" />
                </button>
              </div>
            ))}
            <button
              type="button"
              aria-label="New tab"
              onClick={() => {
                setActiveTabId(null);
                setDom(null);
                setUrlInput("https://");
              }}
              className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>

          {/* Centered rounded address bar */}
          <div className="flex flex-wrap items-center gap-2">
            <div className="flex min-w-[240px] flex-1 items-center gap-2 rounded-full border border-[var(--border-strong)] bg-[var(--bg-app)] px-4 py-1.5 shadow-xs focus-within:border-[var(--ring)]">
              <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-[var(--success)]" />
              <input
                type="url"
                aria-label="Browser address bar"
                value={urlInput}
                onChange={(e) => setUrlInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void navigateAndExtract();
                }}
                placeholder="Enter URL or search…"
                className="flex-1 bg-transparent text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
              />
              <button
                type="button"
                disabled={busy}
                onClick={() => void navigateAndExtract()}
                className="rounded-full bg-[var(--accent)] px-3.5 py-1 text-[11.5px] font-medium text-[var(--accent-ink)] hover:opacity-90 disabled:opacity-50"
              >
                {busy ? "Loading…" : "Navigate & Extract"}
              </button>
            </div>

            <button
              type="button"
              onClick={() => void handleOpenLiveWebview()}
              className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-strong)] bg-[var(--bg-app)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              title="Open full interactive Tauri webview window"
            >
              <ExternalLink className="h-3.5 w-3.5" />
              Live Window
            </button>

            <button
              type="button"
              aria-label="Bookmark page"
              onClick={() => void handleBookmark()}
              className="inline-flex h-8 w-8 items-center justify-center rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              <Bookmark className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              aria-label="Toggle history"
              onClick={() => setDrawer((d) => (d === "history" ? "none" : "history"))}
              className={`inline-flex h-8 w-8 items-center justify-center rounded-full border border-[var(--border-subtle)] ${
                drawer === "history"
                  ? "bg-[var(--accent)] text-[var(--accent-ink)]"
                  : "bg-[var(--bg-app)] text-[var(--text-secondary)]"
              }`}
            >
              <History className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </div>

      {/* Main clean browser viewport */}
      <div className="min-h-0 flex-1 overflow-y-auto px-6 py-6">
        <div className="mx-auto max-w-4xl space-y-5">
          {status && (
            <p
              role="status"
              className="rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2 text-xs text-[var(--text-secondary)]"
            >
              {status}
            </p>
          )}

          {drawer === "history" && (
            <div className="rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
              <div className="mb-2 flex items-center justify-between text-xs font-semibold text-[var(--text-primary)]">
                <span>Recent History &amp; Bookmarks</span>
                <button
                  type="button"
                  onClick={() => setDrawer("none")}
                  className="text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                >
                  Close
                </button>
              </div>
              <div className="grid gap-1.5 sm:grid-cols-2">
                {bookmarks.map((b) => (
                  <button
                    key={b.id}
                    type="button"
                    onClick={() => {
                      setDrawer("none");
                      void navigateAndExtract(b.url);
                    }}
                    className="flex items-center gap-2 rounded-xl bg-[var(--bg-app)] px-3 py-2 text-left text-xs hover:bg-[var(--bg-hover)]"
                  >
                    <Bookmark className="h-3 w-3 shrink-0 text-[var(--accent-warm)]" />
                    <span className="truncate font-medium">{b.title}</span>
                  </button>
                ))}
                {history.slice(0, 6).map((h) => (
                  <button
                    key={h.id}
                    type="button"
                    onClick={() => {
                      setDrawer("none");
                      void navigateAndExtract(h.url);
                    }}
                    className="flex items-center gap-2 rounded-xl bg-[var(--bg-app)] px-3 py-2 text-left text-xs hover:bg-[var(--bg-hover)]"
                  >
                    <History className="h-3 w-3 shrink-0 text-[var(--text-muted)]" />
                    <span className="truncate">{h.title || h.url}</span>
                  </button>
                ))}
              </div>
            </div>
          )}

          <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
            {!dom ? (
              <div className="flex flex-col items-center justify-center rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-6 py-16 text-center">
                <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-[var(--bg-elevated)]">
                  <Globe className="h-6 w-6 text-[var(--text-secondary)]" />
                </div>
                <h3 className="mt-4 text-base font-semibold text-[var(--text-primary)]">
                  Juno Isolated Browser
                </h3>
                <p className="mt-1 max-w-md text-xs text-[var(--text-secondary)]">
                  Enter any URL above to browse safely with zero privileged IPC, or open a full
                  live webview window. Profile:{" "}
                  <span className="font-medium text-[var(--text-primary)]">
                    {profiles.find((p) => p.id === activeProfileId)?.name ?? "Default"}
                  </span>
                  .
                </p>
                <div className="mt-5 flex flex-wrap justify-center gap-2">
                  {["https://example.com", "https://news.ycombinator.com", "https://github.com"].map(
                    (sample) => (
                      <button
                        key={sample}
                        type="button"
                        onClick={() => void navigateAndExtract(sample)}
                        className="rounded-full border border-[var(--border-strong)] bg-[var(--bg-app)] px-3.5 py-1.5 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      >
                        {sample.replace("https://", "")}
                      </button>
                    ),
                  )}
                </div>
              </div>
            ) : (
              <article className="space-y-5 rounded-3xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6 shadow-xs">
                <div className="flex flex-wrap items-start justify-between gap-3 border-b border-[var(--border-subtle)] pb-4">
                  <div className="min-w-0">
                    <h3 className="text-lg font-semibold text-[var(--text-primary)]">
                      {dom.title}
                    </h3>
                    <p className="mt-0.5 truncate font-mono text-[11px] text-[var(--text-muted)]">
                      {dom.url} · HTTP {dom.status_code}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleOpenLiveWebview()}
                    className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-strong)] bg-[var(--bg-app)] px-3 py-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                  >
                    <ExternalLink className="h-3 w-3" />
                    Interact in Live Window
                  </button>
                </div>

                <p className="whitespace-pre-wrap text-[13.5px] leading-relaxed text-[var(--text-primary)]">
                  {dom.text_excerpt}
                </p>

                {dom.links.length > 0 && (
                  <div className="space-y-2 pt-2">
                    <h4 className="text-xs font-semibold text-[var(--text-secondary)]">
                      Quick Links ({dom.links.length})
                    </h4>
                    <div className="flex flex-wrap gap-1.5">
                      {dom.links.slice(0, 10).map((lnk, i) => (
                        <button
                          key={`${lnk.href}-${i}`}
                          type="button"
                          onClick={() => void navigateAndExtract(lnk.href)}
                          className="max-w-[260px] truncate rounded-full border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-1 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                        >
                          {lnk.text || lnk.href}
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {dom.form_fields.length > 0 && (
                  <div className="rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-app)] p-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-xs font-semibold text-[var(--text-primary)]">
                        Detected Form Fields ({dom.form_fields.length})
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          void ipc
                            .requestBrowserFormSubmitApproval(
                              activeProfileId,
                              dom.url,
                              dom.form_fields.map((f) => f.name),
                            )
                            .then(() =>
                              setStatus("Form submission queued in ApprovalQueue for review."),
                            )
                            .catch((err) => setStatus(toAppError(err).message))
                        }
                        className="rounded-full bg-[var(--accent)] px-3 py-1 text-[11px] font-medium text-[var(--accent-ink)]"
                      >
                        Request Approval to Submit
                      </button>
                    </div>
                    <div className="mt-2 flex flex-wrap gap-1.5">
                      {dom.form_fields.map((f, idx) => (
                        <span
                          key={`${f.name}-${idx}`}
                          className="rounded-full bg-[var(--bg-surface)] px-2.5 py-0.5 font-mono text-[11px] text-[var(--text-secondary)]"
                        >
                          {f.name} ({f.input_type})
                        </span>
                      ))}
                    </div>
                  </div>
                )}
              </article>
            )}
          </AsyncView>
        </div>
      </div>

      {/* ChatGPT-Operator-style bottom agent bar */}
      <div className="border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] px-6 py-3">
        <div className="mx-auto flex max-w-3xl items-center gap-2 rounded-full border border-[var(--border-strong)] bg-[var(--bg-app)] px-4 py-1.5">
          <Sparkles className="h-4 w-4 shrink-0 text-[var(--text-muted)]" />
          <input
            type="text"
            value={agentPrompt}
            onChange={(e) => setAgentPrompt(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && agentPrompt.trim()) {
                setActiveNav("chat");
              }
            }}
            placeholder="Ask Juno to summarize, research, or act on this page…"
            className="flex-1 bg-transparent text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          <button
            type="button"
            onClick={() => setActiveNav("chat")}
            className="inline-flex items-center gap-1 rounded-full bg-[var(--accent)] px-3 py-1 text-xs font-medium text-[var(--accent-ink)]"
          >
            <Send className="h-3 w-3" />
            Ask Juno
          </button>
        </div>
      </div>
    </div>
  );
}
