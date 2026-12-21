import { ArrowUpRight, Command, MessageSquare, Search, Settings, ShieldCheck } from "lucide-react";
import { JunoMark } from "@/components/ui/JunoMark";
import { greetingForHour } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";

export function HomeView() {
  const overview = useAppStore((s) => s.overview);
  const settings = useAppStore((s) => s.settings);
  const platform = useAppStore((s) => s.platform);
  const backendError = useAppStore((s) => s.backendError);
  const setActiveNav = useAppStore((s) => s.setActiveNav);
  const setActiveSettingsSection = useAppStore((s) => s.setActiveSettingsSection);
  const setCommandLauncherOpen = useAppStore((s) => s.setCommandLauncherOpen);
  const setGlobalSearchOpen = useAppStore((s) => s.setGlobalSearchOpen);

  const greeting = greetingForHour(new Date().getHours(), settings.general.display_name);

  const metrics = [
    {
      label: "Pending approvals",
      value: overview ? String(overview.pending_approvals) : "—",
      note: overview
        ? overview.pending_approvals > 0
          ? "Awaiting review"
          : "Queue clear"
        : "Waiting for backend",
    },
    {
      label: "Active jobs",
      value: overview ? String(overview.active_jobs) : "—",
      note: overview
        ? overview.active_jobs > 0
          ? "Running in background"
          : "Idle"
        : "Waiting for backend",
    },
    {
      label: "Providers connected",
      value: overview ? String(overview.providers_configured) : "—",
      note: overview ? "Settings → AI Providers" : "Unavailable",
    },
    {
      label: "Audit events",
      value: overview ? String(overview.audit_entries) : "—",
      note: overview ? "Hash-chained SQLite log" : "Unavailable",
    },
    {
      label: "Indexed memories",
      value: overview ? String(overview.memory_items_count) : "—",
      note: overview ? "FTS5 active" : "Unavailable",
    },
    {
      label: "Projects",
      value: overview ? String(overview.projects_count) : "—",
      note: overview ? "Active workspaces" : "Unavailable",
    },
  ];

  const platformPhases = [
    { label: "Foundation, Security & SQLite", status: "Active" },
    { label: "Chat, Providers, Router & Memory", status: "Active" },
    { label: "Voice & WhisperFlow Pill", status: "Active" },
    { label: "Agents, Swarms & Visual Chains", status: "Active" },
    { label: "Computer Control & Multi-Tab Browser", status: "Active" },
    { label: "MCP, Skills, DevEnv & Productivity", status: "Active" },
    { label: "Local API, CLI & v0.1.0 Hardening", status: "Active" },
  ];

  return (
    <div className="mx-auto max-w-4xl px-8 py-10 space-y-10">
      {/* Calm Grokbot-style Welcome Hero */}
      <section className="flex flex-col items-center text-center space-y-5 pt-2">
        <JunoMark size="lg" variant="badge" />
        <div className="space-y-1.5">
          <h2 className="text-3xl font-semibold tracking-tight text-[var(--text-primary)]">
            {greeting}
          </h2>
          <p className="text-xs text-[var(--text-secondary)]">
            {overview
              ? `Local SQLite store ready (${overview.db_status.journal_mode.toUpperCase()}, schema v${overview.db_status.schema_version}).`
              : backendError?.code === "NotInDesktopRuntime"
                ? "Running in browser preview mode without the Tauri Rust backend attached."
                : "Connecting to Juno's local desktop core…"}
          </p>
        </div>

        {/* Floating Liquid Glass Quick-Message Launcher */}
        <button
          type="button"
          onClick={() => setActiveNav("chat")}
          className="liquid-glass flex w-full max-w-xl items-center justify-between gap-3 rounded-full border border-[var(--border-strong)] px-5 py-3 text-left text-sm text-[var(--text-muted)] hover:border-[var(--ring)] hover:text-[var(--text-primary)] transition-all"
        >
          <span className="flex items-center gap-2.5">
            <MessageSquare className="h-4 w-4 text-[var(--text-secondary)]" />
            <span>Message Juno or hold Fn to talk…</span>
          </span>
          <span className="inline-flex h-7 w-7 items-center justify-center rounded-full bg-[var(--accent)] text-[var(--accent-ink)]">
            <ArrowUpRight className="h-3.5 w-3.5" />
          </span>
        </button>

        <div className="flex flex-wrap justify-center gap-2">
          <button
            type="button"
            onClick={() => setCommandLauncherOpen(true)}
            className="inline-flex items-center gap-1.5 rounded-full bg-[var(--accent)] px-3.5 py-1.5 text-xs font-medium text-[var(--accent-ink)] hover:opacity-90"
          >
            <Command className="h-3.5 w-3.5" />
            Command Launcher
          </button>
          <button
            type="button"
            onClick={() => setGlobalSearchOpen(true)}
            className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
          >
            <Search className="h-3.5 w-3.5" />
            Search
          </button>
          <button
            type="button"
            onClick={() => {
              setActiveSettingsSection("security");
              setActiveNav("settings");
            }}
            className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            Security
          </button>
          <button
            type="button"
            onClick={() => setActiveNav("settings")}
            className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-1.5 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
          >
            <Settings className="h-3.5 w-3.5" />
            Settings
          </button>
        </div>
      </section>

      {/* Airy Rounded Status Cards */}
      <section aria-label="Operational status" className="space-y-3">
        <div className="flex items-center justify-between px-1">
          <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
            Live Operational State
          </h3>
          <span className="text-[11px] text-[var(--text-muted)]">
            {platform
              ? `${platform.os_version} · Keychain ${platform.keychain_backend}`
              : backendError?.code === "NotInDesktopRuntime"
                ? "Browser preview"
                : "Backend disconnected"}
          </span>
        </div>

        <div className="grid grid-cols-2 gap-3 md:grid-cols-3">
          {metrics.map((m) => (
            <div
              key={m.label}
              className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5 py-4"
            >
              <p className="text-xs text-[var(--text-secondary)]">{m.label}</p>
              <p className="mt-1.5 text-2xl font-semibold tracking-tight text-[var(--text-primary)] tabular-nums">
                {m.value}
              </p>
              <p className="mt-1 text-[11px] text-[var(--text-muted)]">{m.note}</p>
            </div>
          ))}
        </div>
      </section>

      {/* Activity & Platform Status */}
      <section className="grid gap-4 md:grid-cols-5">
        <div className="md:col-span-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6">
          <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
            Recent Activity
          </h3>
          {!overview ? (
            <div className="mt-4 py-6 text-center">
              <p className="text-sm font-medium text-[var(--text-primary)]">
                Unavailable outside desktop core
              </p>
              <p className="mt-1 text-xs text-[var(--text-secondary)] max-w-sm mx-auto">
                Launch the Juno desktop app to inspect real SQLite audit activity, jobs, and
                approvals.
              </p>
            </div>
          ) : overview.audit_entries > 0 ? (
            <p className="mt-3 text-xs text-[var(--text-secondary)]">
              {overview.audit_entries} audit event{overview.audit_entries === 1 ? "" : "s"} recorded
              in the local database. Open Settings → Security to inspect the hash-chained trail.
            </p>
          ) : (
            <div className="mt-4 py-6 text-center">
              <p className="text-sm font-medium text-[var(--text-primary)]">No activity yet</p>
              <p className="mt-1 text-xs text-[var(--text-secondary)] max-w-sm mx-auto">
                Real conversations, agent runs, approvals, and background jobs will appear here as
                you use Juno.
              </p>
            </div>
          )}
        </div>

        <div className="md:col-span-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6">
          <h3 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
            Platform Status (v0.1.0)
          </h3>
          <ul className="mt-3 space-y-2.5">
            {platformPhases.map((entry) => (
              <li
                key={entry.label}
                className="flex items-center justify-between gap-2 text-xs text-[var(--text-secondary)]"
              >
                <span className="truncate">{entry.label}</span>
                <span className="font-mono text-[10.5px] text-[var(--success)] shrink-0">
                  {entry.status}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </section>
    </div>
  );
}
