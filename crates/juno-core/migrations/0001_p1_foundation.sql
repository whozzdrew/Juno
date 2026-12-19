-- Juno Phase 1 Foundation Schema (forward-only, checksummed)
-- Conventions:
--   IDs: UUIDv7 / ULID TEXT PRIMARY KEY
--   Timestamps: ISO-8601 UTC TEXT NOT NULL
--   Booleans: INTEGER NOT NULL CHECK (x IN (0, 1))
--   Secrets: NEVER stored in plaintext in SQLite (OS Keychain only via secret_ref)

CREATE TABLE IF NOT EXISTS settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS permissions (
    id               TEXT PRIMARY KEY,
    scope_type       TEXT NOT NULL CHECK (scope_type IN ('global', 'project', 'agent')),
    scope_id         TEXT,
    domain           TEXT NOT NULL CHECK (domain IN (
        'agents',
        'browser',
        'computer',
        'files',
        'terminal',
        'mcp',
        'api',
        'network',
        'microphone',
        'message_sending',
        'integrations',
        'spending',
        'execution_limits'
    )),
    resource_pattern TEXT NOT NULL DEFAULT '*',
    action           TEXT NOT NULL DEFAULT '*',
    decision         TEXT NOT NULL CHECK (decision IN ('allow', 'deny', 'ask', 'allow_rule')),
    created_by       TEXT NOT NULL DEFAULT 'user',
    note             TEXT,
    expires_at       TEXT,
    revoked_at       TEXT,
    created_at       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_permissions_lookup
    ON permissions (domain, scope_type, scope_id)
    WHERE revoked_at IS NULL;

CREATE TABLE IF NOT EXISTS approval_requests (
    id                   TEXT PRIMARY KEY,
    category             TEXT NOT NULL CHECK (category IN (
        'sending_messages',
        'purchases_spending',
        'deleting_important_data',
        'untrusted_scripts',
        'security_changes',
        'sharing_private_info',
        'irreversible_ops'
    )),
    actor_type           TEXT NOT NULL CHECK (actor_type IN ('user', 'agent', 'swarm', 'chain', 'workflow', 'system')),
    actor_id             TEXT,
    run_id               TEXT,
    domain               TEXT NOT NULL CHECK (domain IN (
        'agents',
        'browser',
        'computer',
        'files',
        'terminal',
        'mcp',
        'api',
        'network',
        'microphone',
        'message_sending',
        'integrations',
        'spending',
        'execution_limits'
    )),
    action               TEXT NOT NULL,
    resource             TEXT NOT NULL,
    payload_summary_json TEXT NOT NULL,
    payload_sha256       TEXT NOT NULL,
    status               TEXT NOT NULL CHECK (status IN (
        'pending',
        'approved_once',
        'approved_rule_created',
        'denied',
        'expired',
        'cancelled',
        'consumed'
    )),
    rule_id              TEXT REFERENCES permissions(id) ON DELETE SET NULL,
    decision_note        TEXT,
    tainted              INTEGER NOT NULL DEFAULT 0 CHECK (tainted IN (0, 1)),
    expires_at           TEXT NOT NULL,
    created_at           TEXT NOT NULL,
    decided_at           TEXT,
    consumed_at          TEXT
);

CREATE INDEX IF NOT EXISTS idx_approval_requests_status
    ON approval_requests (status, created_at DESC);

CREATE TABLE IF NOT EXISTS audit_logs (
    seq              INTEGER PRIMARY KEY AUTOINCREMENT,
    id               TEXT NOT NULL UNIQUE,
    ts               TEXT NOT NULL,
    actor_type       TEXT NOT NULL CHECK (actor_type IN ('user', 'agent', 'swarm', 'chain', 'workflow', 'system')),
    actor_id         TEXT,
    run_id           TEXT,
    domain           TEXT NOT NULL,
    action           TEXT NOT NULL,
    resource         TEXT NOT NULL,
    decision         TEXT NOT NULL CHECK (decision IN (
        'allow',
        'deny',
        'require_approval',
        'approved_once',
        'approved_rule',
        'denied',
        'expired',
        'cancelled',
        'info'
    )),
    approval_id      TEXT REFERENCES approval_requests(id) ON DELETE SET NULL,
    rule_id          TEXT REFERENCES permissions(id) ON DELETE SET NULL,
    tainted          INTEGER NOT NULL DEFAULT 0 CHECK (tainted IN (0, 1)),
    redacted_summary TEXT NOT NULL,
    outcome          TEXT NOT NULL CHECK (outcome IN ('ok', 'error', 'cancelled', 'pending')),
    error_code       TEXT,
    prev_hash        TEXT NOT NULL,
    entry_hash       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_ts ON audit_logs (seq DESC);

CREATE TABLE IF NOT EXISTS notifications (
    id           TEXT PRIMARY KEY,
    category     TEXT NOT NULL,
    severity     TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'error', 'action')),
    title        TEXT NOT NULL,
    body         TEXT NOT NULL,
    route_link   TEXT,
    entity_type  TEXT,
    entity_id    TEXT,
    read_at      TEXT,
    dismissed_at TEXT,
    created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_notifications_active
    ON notifications (created_at DESC)
    WHERE dismissed_at IS NULL;

CREATE TABLE IF NOT EXISTS background_jobs (
    id            TEXT PRIMARY KEY,
    job_type      TEXT NOT NULL,
    label         TEXT NOT NULL,
    entity_type   TEXT,
    entity_id     TEXT,
    status        TEXT NOT NULL CHECK (status IN (
        'queued',
        'running',
        'thinking',
        'working',
        'listening',
        'paused',
        'completed',
        'failed',
        'cancelled',
        'interrupted'
    )),
    progress      REAL NOT NULL DEFAULT 0.0 CHECK (progress >= 0.0 AND progress <= 1.0),
    schedule_cron TEXT,
    next_run_at   TEXT,
    last_run_at   TEXT,
    payload_json  TEXT NOT NULL DEFAULT '{}',
    error_message TEXT,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_background_jobs_status
    ON background_jobs (status, updated_at DESC);

CREATE TABLE IF NOT EXISTS usage_events (
    id              TEXT PRIMARY KEY,
    ts              TEXT NOT NULL,
    project_id      TEXT,
    conversation_id TEXT,
    agent_id        TEXT,
    swarm_id        TEXT,
    chain_run_id    TEXT,
    workflow_run_id TEXT,
    provider_id     TEXT,
    model_id        TEXT,
    operation_type  TEXT NOT NULL,
    input_tokens    INTEGER NOT NULL DEFAULT 0 CHECK (input_tokens >= 0),
    output_tokens   INTEGER NOT NULL DEFAULT 0 CHECK (output_tokens >= 0),
    cached_tokens   INTEGER NOT NULL DEFAULT 0 CHECK (cached_tokens >= 0),
    latency_ms      INTEGER CHECK (latency_ms IS NULL OR latency_ms >= 0),
    duration_ms     INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    cost_usd        REAL CHECK (cost_usd IS NULL OR cost_usd >= 0.0),
    cost_kind       TEXT NOT NULL CHECK (cost_kind IN ('estimated', 'confirmed', 'unknown')),
    status          TEXT NOT NULL CHECK (status IN ('ok', 'error', 'cancelled')),
    error_code      TEXT,
    tool_name       TEXT
);

CREATE INDEX IF NOT EXISTS idx_usage_events_ts ON usage_events (ts DESC);
CREATE INDEX IF NOT EXISTS idx_usage_events_provider ON usage_events (provider_id, model_id);

CREATE TABLE IF NOT EXISTS providers (
    id              TEXT PRIMARY KEY,
    kind            TEXT NOT NULL CHECK (kind IN (
        'openai',
        'anthropic',
        'gemini',
        'openrouter',
        'nvidia_nim',
        'ollama',
        'custom_openai'
    )),
    display_name    TEXT NOT NULL,
    base_url        TEXT,
    secret_ref      TEXT,
    secret_last4    TEXT,
    has_secret      INTEGER NOT NULL DEFAULT 0 CHECK (has_secret IN (0, 1)),
    enabled         INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    health_status   TEXT NOT NULL DEFAULT 'unknown' CHECK (health_status IN (
        'unknown',
        'healthy',
        'degraded',
        'offline',
        'auth_error'
    )),
    last_latency_ms INTEGER,
    last_checked_at TEXT,
    last_error      TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS models (
    id                         TEXT PRIMARY KEY,
    provider_id                TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
    model_key                  TEXT NOT NULL,
    display_name               TEXT NOT NULL,
    context_window             INTEGER,
    supports_tools             INTEGER NOT NULL DEFAULT 0 CHECK (supports_tools IN (0, 1)),
    supports_vision            INTEGER NOT NULL DEFAULT 0 CHECK (supports_vision IN (0, 1)),
    supports_reasoning         INTEGER NOT NULL DEFAULT 0 CHECK (supports_reasoning IN (0, 1)),
    supports_streaming         INTEGER NOT NULL DEFAULT 1 CHECK (supports_streaming IN (0, 1)),
    supports_structured_output INTEGER NOT NULL DEFAULT 0 CHECK (supports_structured_output IN (0, 1)),
    input_cost_per_mtok        REAL,
    output_cost_per_mtok       REAL,
    pricing_source             TEXT NOT NULL DEFAULT 'unknown' CHECK (pricing_source IN (
        'provider',
        'manual',
        'catalog_est',
        'unknown'
    )),
    is_manual                  INTEGER NOT NULL DEFAULT 0 CHECK (is_manual IN (0, 1)),
    is_default                 INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    enabled                    INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    discovered_at              TEXT NOT NULL,
    UNIQUE (provider_id, model_key)
);

CREATE TABLE IF NOT EXISTS projects (
    id                  TEXT PRIMARY KEY,
    name                TEXT NOT NULL,
    description         TEXT NOT NULL DEFAULT '',
    color               TEXT,
    icon                TEXT,
    workspace_path      TEXT,
    custom_instructions TEXT,
    default_model_id    TEXT REFERENCES models(id) ON DELETE SET NULL,
    budget_limit_usd    REAL CHECK (budget_limit_usd IS NULL OR budget_limit_usd >= 0.0),
    archived_at         TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS memory_items (
    id              TEXT PRIMARY KEY,
    row_id          INTEGER UNIQUE,
    scope           TEXT NOT NULL CHECK (scope IN ('global', 'project', 'agent', 'conversation')),
    project_id      TEXT REFERENCES projects(id) ON DELETE CASCADE,
    agent_id        TEXT,
    conversation_id TEXT,
    kind            TEXT NOT NULL CHECK (kind IN (
        'preference',
        'project_context',
        'conversation_context',
        'agent_memory',
        'decision',
        'instruction',
        'document',
        'research',
        'note',
        'contact',
        'task'
    )),
    title           TEXT NOT NULL,
    content         TEXT NOT NULL DEFAULT '',
    is_encrypted    INTEGER NOT NULL DEFAULT 0 CHECK (is_encrypted IN (0, 1)),
    content_enc     BLOB,
    source_type     TEXT,
    source_id       TEXT,
    enabled         INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

-- Callers pass an explicit monotonic row_id inside the insert transaction so FTS5 stays
-- consistent even across VACUUM and without relying on SQLite recursive_triggers.
CREATE VIRTUAL TABLE IF NOT EXISTS memory_items_fts USING fts5(
    title,
    content,
    kind,
    content='memory_items',
    content_rowid='row_id'
);

-- Only index plaintext enabled rows (skip is_encrypted = 1).
CREATE TRIGGER IF NOT EXISTS trg_memory_items_ai
AFTER INSERT ON memory_items
WHEN NEW.row_id IS NOT NULL AND NEW.is_encrypted = 0 AND NEW.enabled = 1
BEGIN
    INSERT INTO memory_items_fts(rowid, title, content, kind)
    VALUES (NEW.row_id, NEW.title, NEW.content, NEW.kind);
END;

CREATE TRIGGER IF NOT EXISTS trg_memory_items_ad
AFTER DELETE ON memory_items
WHEN OLD.row_id IS NOT NULL AND OLD.is_encrypted = 0 AND OLD.enabled = 1
BEGIN
    INSERT INTO memory_items_fts(memory_items_fts, rowid, title, content, kind)
    VALUES ('delete', OLD.row_id, OLD.title, OLD.content, OLD.kind);
END;

CREATE TRIGGER IF NOT EXISTS trg_memory_items_au
AFTER UPDATE ON memory_items
BEGIN
    INSERT INTO memory_items_fts(memory_items_fts, rowid, title, content, kind)
    SELECT 'delete', OLD.row_id, OLD.title, OLD.content, OLD.kind
    WHERE OLD.row_id IS NOT NULL AND OLD.is_encrypted = 0 AND OLD.enabled = 1;

    INSERT INTO memory_items_fts(rowid, title, content, kind)
    SELECT NEW.row_id, NEW.title, NEW.content, NEW.kind
    WHERE NEW.row_id IS NOT NULL AND NEW.is_encrypted = 0 AND NEW.enabled = 1;
END;
