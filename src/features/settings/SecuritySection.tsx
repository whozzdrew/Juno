import { useCallback, useEffect, useRef, useState } from "react";
import { ShieldCheck, ShieldAlert, Trash2 } from "lucide-react";
import { AsyncView } from "@/components/ui/AsyncView";
import { ipc, toAppError } from "@/lib/ipc";
import { formatTimestamp } from "@/lib/utils";
import { useAppStore } from "@/stores/appStore";
import type {
  AppError,
  AuditEntry,
  AuditVerification,
  DomainPolicySummary,
  PermissionDomain,
  PermissionRule,
  RuleDecision,
} from "@/types/ipc";

export function SecuritySection() {
  const [domains, setDomains] = useState<DomainPolicySummary[]>([]);
  const [rules, setRules] = useState<PermissionRule[]>([]);
  const [audits, setAudits] = useState<AuditEntry[]>([]);
  const [verification, setVerification] = useState<AuditVerification | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppError | null>(null);

  const approvals = useAppStore((s) => s.approvals);
  const decideApproval = useAppStore((s) => s.decideApproval);
  const refreshOperationalState = useAppStore((s) => s.refreshOperationalState);
  const fetchSeqRef = useRef(0);

  const fetchAll = useCallback(async () => {
    const seq = ++fetchSeqRef.current;
    try {
      const [d, r, a] = await Promise.all([
        ipc.listPermissionDomains(),
        ipc.listPermissionRules(false),
        ipc.listAuditLogs(undefined, 50),
      ]);
      if (seq !== fetchSeqRef.current) return;
      setDomains(d);
      setRules(r);
      setAudits(a);
      setError(null);
    } catch (err) {
      if (seq !== fetchSeqRef.current) return;
      setError(toAppError(err));
    } finally {
      if (seq === fetchSeqRef.current) setLoading(false);
    }
  }, []);

  const load = useCallback(() => {
    setLoading(true);
    setError(null);
    return fetchAll();
  }, [fetchAll]);

  useEffect(() => {
    const seq = ++fetchSeqRef.current;
    Promise.all([
      ipc.listPermissionDomains(),
      ipc.listPermissionRules(false),
      ipc.listAuditLogs(undefined, 50),
    ])
      .then(([d, r, a]) => {
        if (seq === fetchSeqRef.current) {
          setDomains(d);
          setRules(r);
          setAudits(a);
          setError(null);
        }
      })
      .catch((err) => {
        if (seq === fetchSeqRef.current) setError(toAppError(err));
      })
      .finally(() => {
        if (seq === fetchSeqRef.current) setLoading(false);
      });
    return () => {
      fetchSeqRef.current += 1;
    };
  }, []);

  const changeDomain = async (domain: PermissionDomain, decision: RuleDecision) => {
    try {
      await ipc.setDomainPolicy(domain, decision, "Updated from Security Settings");
      await load();
      await refreshOperationalState();
    } catch (err) {
      setError(toAppError(err));
    }
  };

  const revokeRule = async (ruleId: string) => {
    try {
      await ipc.revokePermissionRule(ruleId);
      await load();
      await refreshOperationalState();
    } catch (err) {
      setError(toAppError(err));
    }
  };

  const verifyChain = async () => {
    try {
      const res = await ipc.verifyAuditChain();
      setVerification(res);
    } catch (err) {
      setError(toAppError(err));
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h3 className="text-base font-semibold text-[var(--text-primary)]">Security</h3>
        <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
          Rust-enforced policy across all 13 permission domains, explicit trusted rules, pending
          approvals, and the append-only SHA-256 hash-chained audit trail.
        </p>
      </div>

      <AsyncView
        state={loading ? "loading" : error ? "error" : "ready"}
        error={error}
        onRetry={() => void load()}
      >
        <div className="space-y-6">
          {/* 13 Permission Domains */}
          <section className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
            <div className="border-b border-[var(--border-subtle)] px-4 py-3">
              <h4 className="text-xs font-medium text-[var(--text-primary)]">
                Permission domains ({domains.length})
              </h4>
              <p className="text-[11px] text-[var(--text-muted)]">
                Explicit Deny always overrides Allow. Browser and Computer Control stay strictly
                isolated.
              </p>
            </div>
            <div className="divide-y divide-[var(--border-subtle)]">
              {domains.map((dom) => (
                <div
                  key={dom.domain}
                  className="flex flex-col gap-2 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
                >
                  <div>
                    <p className="text-xs font-medium text-[var(--text-primary)]">{dom.label}</p>
                    {dom.isolated_note && (
                      <p className="text-[11px] text-[var(--text-muted)]">{dom.isolated_note}</p>
                    )}
                  </div>
                  <select
                    aria-label={`${dom.label} default policy`}
                    value={dom.default_decision === "allow_rule" ? "allow" : dom.default_decision}
                    onChange={(e) =>
                      void changeDomain(dom.domain, e.target.value as RuleDecision)
                    }
                    className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-app)] px-2.5 py-1 text-xs text-[var(--text-primary)]"
                  >
                    <option value="ask">Ask (approval gate)</option>
                    <option value="allow">Allow</option>
                    <option value="deny">Deny</option>
                  </select>
                </div>
              ))}
            </div>
          </section>

          {/* Active Rules */}
          <section className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
            <div className="border-b border-[var(--border-subtle)] px-4 py-3">
              <h4 className="text-xs font-medium text-[var(--text-primary)]">
                Active policy & trusted rules ({rules.length})
              </h4>
            </div>
            {rules.length === 0 ? (
              <p className="px-4 py-6 text-xs text-[var(--text-muted)]">
                No custom rules configured. Default ask-before-acting policy is enforced.
              </p>
            ) : (
              <ul className="divide-y divide-[var(--border-subtle)]">
                {rules.map((rule) => (
                  <li key={rule.id} className="flex items-center justify-between gap-3 px-4 py-2.5">
                    <div className="min-w-0">
                      <p className="text-xs text-[var(--text-primary)] font-mono truncate">
                        {rule.domain} · {rule.resource_pattern} ({rule.action})
                      </p>
                      <p className="text-[10.5px] text-[var(--text-muted)]">
                        {rule.scope_type} · {rule.decision} · {formatTimestamp(rule.created_at)}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() => void revokeRule(rule.id)}
                      aria-label={`Revoke rule ${rule.id}`}
                      className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:border-[var(--danger)] hover:text-[var(--danger)]"
                    >
                      <Trash2 className="h-3 w-3" />
                      Revoke
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>

          {/* Pending Approvals */}
          {approvals.length > 0 && (
            <section className="rounded-xl border border-[var(--accent-warm)]/40 bg-[var(--bg-surface)] p-4 space-y-2.5">
              <h4 className="text-xs font-medium text-[var(--text-primary)]">
                Pending approvals ({approvals.length})
              </h4>
              {approvals.map((req) => (
                <div
                  key={req.id}
                  className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-2.5"
                >
                  <div>
                    <p className="text-xs font-medium text-[var(--text-primary)]">
                      {req.action} — <span className="font-mono">{req.resource}</span>
                    </p>
                    <p className="text-[10.5px] text-[var(--text-muted)]">
                      {req.category} · {req.domain}
                    </p>
                  </div>
                  <div className="flex gap-2">
                    <button
                      type="button"
                      onClick={() =>
                        void decideApproval(req.id, "approve_once").then(() => load())
                      }
                      className="rounded-md bg-[var(--accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--accent-ink)]"
                    >
                      Approve once
                    </button>
                    <button
                      type="button"
                      onClick={() => void decideApproval(req.id, "deny").then(() => load())}
                      className="rounded-md border border-[var(--border-strong)] px-2.5 py-1 text-[11px] text-[var(--text-secondary)]"
                    >
                      Deny
                    </button>
                  </div>
                </div>
              ))}
            </section>
          )}

          {/* Hash-chained Audit Log */}
          <section className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] overflow-hidden">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] px-4 py-3">
              <div>
                <h4 className="text-xs font-medium text-[var(--text-primary)]">
                  Audit log ({audits.length} recent)
                </h4>
                <p className="text-[11px] text-[var(--text-muted)]">
                  Append-only, secret-redacted, SHA-256 hash-chained records.
                </p>
              </div>
              <button
                type="button"
                onClick={() => void verifyChain()}
                className="rounded-lg border border-[var(--border-strong)] bg-[var(--bg-elevated)] px-2.5 py-1 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              >
                Verify chain integrity
              </button>
            </div>

            {verification && (
              <div className="flex items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-app)] px-4 py-2 text-xs">
                {verification.valid ? (
                  <>
                    <ShieldCheck className="h-4 w-4 text-[var(--success)]" />
                    <span className="text-[var(--text-primary)]">
                      Chain valid ({verification.entries_checked} entries verified).
                    </span>
                  </>
                ) : (
                  <>
                    <ShieldAlert className="h-4 w-4 text-[var(--danger)]" />
                    <span className="text-[var(--danger)]">
                      Tampering detected: {verification.reason}
                    </span>
                  </>
                )}
              </div>
            )}

            {audits.length === 0 ? (
              <p className="px-4 py-6 text-xs text-[var(--text-muted)]">
                No audit entries recorded yet.
              </p>
            ) : (
              <ul className="divide-y divide-[var(--border-subtle)] max-h-[300px] surface-scroll">
                {audits.map((entry) => (
                  <li key={entry.id} className="px-4 py-2.5 text-xs">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-[var(--text-primary)] truncate">
                        #{entry.seq} {entry.domain}.{entry.action} [{entry.decision}]
                      </span>
                      <span className="text-[10.5px] text-[var(--text-muted)] shrink-0">
                        {formatTimestamp(entry.ts)}
                      </span>
                    </div>
                    <p className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                      {entry.redacted_summary}
                    </p>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      </AsyncView>
    </div>
  );
}
