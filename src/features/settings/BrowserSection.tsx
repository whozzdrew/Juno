import { useEffect, useState } from "react";
import { Globe } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { useAppStore } from "@/stores/appStore";
import type { AppError, BrowserProfileRecord } from "@/types/ipc";

export function BrowserSection() {
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const [profiles, setProfiles] = useState<BrowserProfileRecord[]>([]);
  const [selectedId, setSelectedId] = useState<string>("");
  const [allowed, setAllowed] = useState("");
  const [denied, setDenied] = useState("");
  const [cdpEndpoint, setCdpEndpoint] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .listBrowserProfiles()
      .then((list) => {
        if (cancelled) return;
        setProfiles(list);
        if (list[0]) {
          setSelectedId(list[0].id);
          setAllowed(list[0].allowed_domains.join(", "));
          setDenied(list[0].denied_domains.join(", "));
          setCdpEndpoint(list[0].cdp_endpoint ?? "");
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

  const handleSave = async () => {
    if (!selectedId) return;
    setStatus(null);
    const parseList = (raw: string) =>
      raw
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
    try {
      const updated = await ipc.updateBrowserProfileDomains(
        selectedId,
        parseList(allowed),
        parseList(denied),
        cdpEndpoint.trim() || null,
      );
      setProfiles((prev) => prev.map((p) => (p.id === updated.id ? updated : p)));
      setStatus("Browser profile policy saved.");
    } catch (err) {
      setStatus(toAppError(err).message);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold text-[var(--text-primary)]">Browser</h3>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Isolated browser profiles, domain allowlists/denylists, and optional loopback-only
            Chromium CDP endpoints.
          </p>
        </div>
        <button
          type="button"
          onClick={() => setActiveNav("browser")}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
        >
          <Globe className="h-3.5 w-3.5" />
          Open Browser
        </button>
      </div>

      {status && (
        <p
          role="status"
          className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 py-2 text-xs text-[var(--text-secondary)]"
        >
          {status}
        </p>
      )}

      <AsyncView state={loading ? "loading" : error ? "error" : "ready"} error={error}>
        {profiles.length > 0 && (
          <div className="space-y-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5">
            <label className="block text-xs text-[var(--text-secondary)]">
              Allowed domains (comma-separated; empty = allow all non-denied)
              <input
                type="text"
                value={allowed}
                onChange={(e) => setAllowed(e.target.value)}
                placeholder="example.com, docs.rs"
                className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
            </label>
            <label className="block text-xs text-[var(--text-secondary)]">
              Denied domains (comma-separated)
              <input
                type="text"
                value={denied}
                onChange={(e) => setDenied(e.target.value)}
                placeholder="blocked.example"
                className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
            </label>
            <label className="block text-xs text-[var(--text-secondary)]">
              Optional external Chromium CDP endpoint (loopback-only, e.g. http://127.0.0.1:9222)
              <input
                type="url"
                value={cdpEndpoint}
                onChange={(e) => setCdpEndpoint(e.target.value)}
                placeholder="http://127.0.0.1:9222"
                className="mt-1 block w-full rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
              />
            </label>
            <button
              type="button"
              onClick={() => void handleSave()}
              className="rounded-lg bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-ink)]"
            >
              Save Browser Policy
            </button>
          </div>
        )}
      </AsyncView>
    </div>
  );
}
