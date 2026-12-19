import { ToggleRow } from "@/features/settings/GeneralAppearanceSections";
import { useAppStore } from "@/stores/appStore";

function ReadOnlyStatusRow({
  label,
  description,
  badge,
}: {
  label: string;
  description: string;
  badge: string;
}) {
  return (
    <div className="flex items-start justify-between gap-6 py-3.5">
      <div>
        <p className="text-[13px] font-medium text-[var(--text-primary)]">{label}</p>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">{description}</p>
      </div>
      <span className="mt-0.5 shrink-0 rounded-full border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-2.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)]">
        {badge}
      </span>
    </div>
  );
}

export function PrivacySection() {
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const p = settings.privacy;

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Privacy</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Juno is local-first. Secrets stay exclusively in OS credential storage and are never
          written to SQLite, logs, or exports.
        </p>
      </div>

      <div className="divide-y divide-[var(--border-subtle)] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-5">
        <ToggleRow
          label="Local-only mode"
          description="Blocks outbound cloud AI provider requests in Rust. Only loopback endpoints (such as local Ollama on 127.0.0.1 / localhost) are permitted while enabled."
          checked={p.local_only_mode}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              privacy: { ...p, local_only_mode: next },
            })
          }
        />
        <ReadOnlyStatusRow
          label="Redact secrets in logs & audit trail"
          description="API keys, tokens (Bearer, Authorization, sk-, ghp_, xox-, AIza, AKIA, nvapi-), URL credentials, and registered runtime secrets are always scrubbed before writing logs, audit entries, or exports. This security invariant cannot be disabled."
          badge="Always on"
        />
        <ToggleRow
          label="Include system diagnostics in diagnostics export"
          description="When enabled, Diagnostics JSON export includes OS/platform capabilities, overview counts, storage breakdown, startup recovery report, and audit chain integrity (zero secrets). When disabled, it exports metadata and settings only. Settings JSON export never includes diagnostics."
          checked={p.include_diagnostics_in_export}
          onChange={(next) =>
            void updateSettings({
              ...settings,
              privacy: { ...p, include_diagnostics_in_export: next },
            })
          }
        />
      </div>
    </div>
  );
}
