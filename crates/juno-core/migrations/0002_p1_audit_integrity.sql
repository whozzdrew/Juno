-- Forward-only migration 0002: Audit log chain head anchor and append-only triggers.
--
-- FK interaction note: audit_logs.approval_id and audit_logs.rule_id use ON DELETE SET NULL
-- in 0001_p1_foundation.sql. With trg_audit_logs_no_update active, hard-deleting a referenced
-- approval_requests or permissions row is rejected by SQLite — matching Juno's soft-revoke
-- and status-machine lifecycle (and preventing silent hash-chain invalidation via FK nulling).
--
-- Threat-model note: audit_chain_head + triggers detect accidental edits, tail truncation,
-- full DELETE FROM audit_logs, and seq shifting inside SQLite. A local attacker with full OS
-- write access who drops triggers AND rewrites both tables consistently can still forge local
-- history; external anchoring is tracked as future Phase 10 hardening.

CREATE TABLE IF NOT EXISTS audit_chain_head (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    head_seq    INTEGER NOT NULL,
    head_hash   TEXT NOT NULL,
    entry_count INTEGER NOT NULL CHECK (entry_count >= 0),
    updated_at  TEXT NOT NULL
);

INSERT INTO audit_chain_head (id, head_seq, head_hash, entry_count, updated_at)
SELECT
    1,
    COALESCE((SELECT seq FROM audit_logs ORDER BY seq DESC LIMIT 1), 0),
    COALESCE((SELECT entry_hash FROM audit_logs ORDER BY seq DESC LIMIT 1), 'GENESIS'),
    (SELECT COUNT(*) FROM audit_logs),
    strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
WHERE NOT EXISTS (SELECT 1 FROM audit_chain_head WHERE id = 1);

CREATE TRIGGER IF NOT EXISTS trg_audit_logs_no_update
BEFORE UPDATE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs is append-only');
END;

CREATE TRIGGER IF NOT EXISTS trg_audit_logs_no_delete
BEFORE DELETE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs is append-only');
END;
