import { useEffect, useState } from "react";
import {
  Bookmark,
  Download,
  ExternalLink,
  FileSearch,
  Globe,
  History,
  Plus,
  X,
} from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import type {
  AppError,
  BrowserBookmarkRecord,
  BrowserDownloadRecord,
  BrowserHistoryRecord,
  BrowserProfileRecord,
  BrowserTabRecord,
  ExtractedPageData,
} from "@/types/ipc";

type SideTab = "dom" | "bookmarks" | "history" | "downloads";

export function BrowserView() {
  const [profiles, setProfiles] = useState<BrowserProfileRecord[]>([]);
  const [profileId, setProfileId] = useState<string>("");
  const [tabs, setTabs] = useState<BrowserTabRecord[]>([]);
  const [activeTabId, setActiveTabId] = useState<string | null>(null);
  const [urlInput, setUrlInput] = useState("https://example.com");
  const [bookmarks, setBookmarks] = useState<BrowserBookmarkRecord[]>([]);
  const [history, setHistory] = useState<BrowserHistoryRecord[]>([]);
  const [downloads, setDownloads] = useState<BrowserDownloadRecord[]>([]);
  const [extracted, setExtracted] = useState<ExtractedPageData | null>(null);
  const [sideTab, setSideTab] = useState<SideTab>("dom");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listBrowserProfiles()
      .then((profs) => {
        if (cancelled) return;
        setProfiles(profs);
        if (profs[0]) {
          setProfileId(profs[0].id);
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
    if (!profileId) return;
    let cancelled = false;
    Promise.all([
      ipc.listBrowserTabs(profileId),
      ipc.listBrowserBookmarks(profileId),
      ipc.listBrowserHistory(profileId, 50),
      ipc.listBrowserDownloads(profileId),
    ])
      .then(([t, b, h, d]) => {
        if (cancelled) return;
        setTabs(t);
        setBookmarks(b);
        setHistory(h);
        setDownloads(d);
        if (t[0]) {
          const act = t.find((x) => x.is_active) ?? t[0];
          setActiveTabId(act.id);
          if (act.url !== "about:blank") setUrlInput(act.url);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [profileId]);

  const handleOpenTab = async () => {
    if (!profileId) return;
    try {
      const tab = await ipc.openBrowserTab(profileId, null);
      setTabs((prev) => [...prev, tab]);
      setActiveTabId(tab.id);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleNavigate = async () => {
    if (!profileId || !urlInput.trim()) return;
    setStatus(null);
    try {
      let tabId = activeTabId;
      if (!tabId) {
        const created = await ipc.openBrowserTab(profileId, urlInput.trim());
        setTabs((prev) => [...prev, created]);
        setActiveTabId(created.id);
        tabId = created.id;
      } else {
        const updated = await ipc.navigateBrowserTab(tabId, urlInput.trim());
        setTabs((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
      }
      const dom = await ipc.extractBrowserPageDom(profileId, urlInput.trim());
      setExtracted(dom);
      setSideTab("dom");
      setHistory(await ipc.listBrowserHistory(profileId, 50));
      setStatus(`Loaded ${dom.title} (HTTP ${dom.status_code}). Untrusted DOM framed safely.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleCloseTab = async (id: string) => {
    try {
      await ipc.closeBrowserTab(id);
      const next = tabs.filter((t) => t.id !== id);
      setTabs(next);
      if (activeTabId === id) {
        setActiveTabId(next[0]?.id ?? null);
      }
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleBookmark = async () => {
    if (!profileId || !urlInput.trim()) return;
    try {
      const bm = await ipc.addBrowserBookmark(
        profileId,
        extracted?.title ?? urlInput.trim(),
        urlInput.trim(),
      );
      setBookmarks((prev) => [bm, ...prev]);
      setStatus(`Bookmarked ${bm.title}.`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  const handleDownload = async () => {
    if (!profileId || !urlInput.trim()) return;
    try {
      const dl = await ipc.downloadBrowserUrl(profileId, urlInput.trim());
      setDownloads((prev) => [dl, ...prev]);
      setSideTab("downloads");
      setStatus(`Downloaded ${dl.filename} (${dl.size_bytes} bytes).`);
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="flex h-full flex-col">
      {/* Top Tab Strip & Navigation Bar */}
      <div className="border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2.5 space-y-2">
        <div className="flex flex-wrap items-center gap-1.5">
          {profiles.length > 0 && (
            <select
              value={profileId}
              aria-label="Browser profile"
              onChange={(e) => setProfileId(e.target.value)}
              className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2 py-1 text-xs text-[var(--text-primary)]"
            >
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          )}
          {tabs.map((t) => (
            <div
              key={t.id}
              className={`inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs ${
                activeTabId === t.id
                  ? "border-[var(--accent)] bg-[var(--bg-elevated)] text-[var(--text-primary)]"
                  : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
              }`}
            >
              <button
                type="button"
                onClick={() => {
                  setActiveTabId(t.id);
                  if (t.url !== "about:blank") setUrlInput(t.url);
                }}
                className="max-w-[140px] truncate"
              >
                {t.title}
              </button>
              <button
                type="button"
                aria-label={`Close ${t.title}`}
                onClick={() => void handleCloseTab(t.id)}
                className="text-[var(--text-muted)] hover:text-[var(--text-primary)]"
              >
                <X className="h-3 w-3" />
              </button>
            </div>
          ))}
          <button
            type="button"
            onClick={() => void handleOpenTab()}
            aria-label="New tab"
            className="rounded-lg border border-[var(--border-strong)] p-1 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <input
            type="url"
            value={urlInput}
            aria-label="Browser address bar"
            onChange={(e) => setUrlInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void handleNavigate();
            }}
            placeholder="https://example.com"
            className="min-w-[220px] flex-1 rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-3 py-1.5 text-xs text-[var(--text-primary)]"
          />
          <button
            type="button"
            onClick={() => void handleNavigate()}
            className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
          >
            <FileSearch className="h-3.5 w-3.5" />
            Navigate & Extract
          </button>
          <button
            type="button"
            onClick={() =>
              void ipc
                .openBrowserWebviewWindow(profileId, urlInput.trim())
                .catch((err) => setStatus(toAppError(err).message))
            }
            className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-strong)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
          >
            <ExternalLink className="h-3.5 w-3.5" />
            Open Isolated Window
          </button>
          <button
            type="button"
            onClick={() => void handleBookmark()}
            aria-label="Bookmark page"
            className="rounded-lg border border-[var(--border-strong)] p-1.5 text-[var(--text-primary)]"
          >
            <Bookmark className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => void handleDownload()}
            aria-label="Download URL"
            className="rounded-lg border border-[var(--border-strong)] p-1.5 text-[var(--text-primary)]"
          >
            <Download className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {status && (
        <p
          role="status"
          className="border-b border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-4 py-1.5 text-xs text-[var(--text-secondary)]"
        >
          {status}
        </p>
      )}

      {/* Main Inspector & Library Tabs */}
      <div className="flex min-h-0 flex-1 flex-col p-5 space-y-4 overflow-auto">
        <div className="flex gap-1 border-b border-[var(--border-subtle)] pb-2" role="tablist">
          {(
            [
              { id: "dom", label: "DOM & Forms", icon: Globe },
              { id: "bookmarks", label: `Bookmarks (${bookmarks.length})`, icon: Bookmark },
              { id: "history", label: `History (${history.length})`, icon: History },
              { id: "downloads", label: `Downloads (${downloads.length})`, icon: Download },
            ] as const
          ).map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={sideTab === t.id}
              onClick={() => setSideTab(t.id)}
              className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                sideTab === t.id
                  ? "bg-[var(--bg-elevated)] text-[var(--text-primary)]"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
          {sideTab === "dom" &&
            (extracted ? (
              <div className="space-y-4">
                <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
                  <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                    {extracted.title}
                  </h3>
                  <p className="mt-0.5 font-mono text-[11px] text-[var(--text-muted)]">
                    {extracted.url} · HTTP {extracted.status_code} · Zero privileged IPC on external
                    pages
                  </p>
                  <p className="mt-3 text-xs leading-relaxed text-[var(--text-secondary)]">
                    {extracted.text_excerpt || "(No readable text extracted)"}
                  </p>
                </div>

                {extracted.form_fields.length > 0 && (
                  <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 space-y-2">
                    <div className="flex items-center justify-between">
                      <h4 className="text-xs font-semibold text-[var(--text-primary)]">
                        Detected Form Fields ({extracted.form_fields.length})
                      </h4>
                      <button
                        type="button"
                        onClick={() =>
                          void ipc
                            .requestBrowserFormSubmitApproval(
                              profileId,
                              extracted.url,
                              extracted.form_fields.map((f) => f.name),
                            )
                            .then((id) =>
                              setStatus(
                                `Form submit approval ${id} queued in Settings → Security.`,
                              ),
                            )
                            .catch((err) => setStatus(toAppError(err).message))
                        }
                        className="rounded-lg border border-[var(--border-strong)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                      >
                        Request Form Submit Approval
                      </button>
                    </div>
                    <ul className="grid gap-1.5 sm:grid-cols-2">
                      {extracted.form_fields.map((f, i) => (
                        <li
                          key={i}
                          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs"
                        >
                          <span className="font-mono text-[var(--text-primary)]">{f.name}</span>{" "}
                          <span className="text-[var(--text-muted)]">({f.input_type})</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}

                {extracted.links.length > 0 && (
                  <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4">
                    <h4 className="text-xs font-semibold text-[var(--text-primary)]">
                      Extracted Links ({extracted.links.length})
                    </h4>
                    <ul className="mt-2 max-h-48 space-y-1 overflow-auto text-xs">
                      {extracted.links.map((l, i) => (
                        <li key={i} className="truncate text-[var(--text-secondary)]">
                          {l.text} — <span className="font-mono text-[10px]">{l.href}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            ) : (
              <p className="text-xs text-[var(--text-muted)]">
                Enter an HTTP(S) URL and click Navigate & Extract to inspect its DOM, links, and
                forms, or open it in an isolated zero-IPC WebviewWindow.
              </p>
            ))}

          {sideTab === "bookmarks" && (
            <ul className="space-y-1.5">
              {bookmarks.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">No bookmarks saved yet.</p>
              ) : (
                bookmarks.map((b) => (
                  <li
                    key={b.id}
                    className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs"
                  >
                    <button
                      type="button"
                      onClick={() => setUrlInput(b.url)}
                      className="truncate text-left text-[var(--text-primary)] hover:underline"
                    >
                      {b.title} <span className="font-mono text-[10px] text-[var(--text-muted)]">{b.url}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void ipc
                          .deleteBrowserBookmark(b.id)
                          .then(() => setBookmarks((prev) => prev.filter((x) => x.id !== b.id)))
                      }
                      className="text-[11px] text-[#df6c65]"
                    >
                      Remove
                    </button>
                  </li>
                ))
              )}
            </ul>
          )}

          {sideTab === "history" && (
            <ul className="space-y-1.5">
              {history.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">No browsing history yet.</p>
              ) : (
                history.map((h) => (
                  <li
                    key={h.id}
                    className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs"
                  >
                    <span className="truncate text-[var(--text-primary)]">{h.url}</span>
                    <span className="font-mono text-[10px] text-[var(--text-muted)]">
                      {h.visited_at}
                    </span>
                  </li>
                ))
              )}
            </ul>
          )}

          {sideTab === "downloads" && (
            <ul className="space-y-1.5">
              {downloads.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">No downloads yet.</p>
              ) : (
                downloads.map((d) => (
                  <li
                    key={d.id}
                    className="flex items-center justify-between rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs"
                  >
                    <span className="text-[var(--text-primary)]">
                      {d.filename} ({d.size_bytes} bytes)
                    </span>
                    <span className="font-mono text-[10px] text-[var(--text-muted)]">
                      {d.status}
                    </span>
                  </li>
                ))
              )}
            </ul>
          )}
        </AsyncView>
      </div>
    </div>
  );
}
