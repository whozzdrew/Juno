-- Phase 9: Productivity Suite (Secretary, Communications, Research, Creative Studio, Automation Studio)

CREATE TABLE IF NOT EXISTS tasks (
    id           TEXT PRIMARY KEY,
    project_id   TEXT REFERENCES projects(id) ON DELETE SET NULL,
    title        TEXT NOT NULL,
    description  TEXT NOT NULL DEFAULT '',
    status       TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'in_progress', 'done', 'cancelled')),
    priority     TEXT NOT NULL DEFAULT 'medium' CHECK (priority IN ('low', 'medium', 'high', 'urgent')),
    due_at       TEXT,
    completed_at TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS calendar_events (
    id          TEXT PRIMARY KEY,
    project_id  TEXT REFERENCES projects(id) ON DELETE SET NULL,
    title       TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    location    TEXT NOT NULL DEFAULT '',
    starts_at   TEXT NOT NULL,
    ends_at     TEXT NOT NULL,
    all_day     INTEGER NOT NULL DEFAULT 0 CHECK (all_day IN (0, 1)),
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS reminders (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    remind_at   TEXT NOT NULL,
    completed   INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS notes (
    id          TEXT PRIMARY KEY,
    project_id  TEXT REFERENCES projects(id) ON DELETE SET NULL,
    title       TEXT NOT NULL,
    content     TEXT NOT NULL DEFAULT '',
    tags_json   TEXT NOT NULL DEFAULT '[]',
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS contacts (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    email        TEXT NOT NULL DEFAULT '',
    handle       TEXT NOT NULL DEFAULT '',
    organization TEXT NOT NULL DEFAULT '',
    notes        TEXT NOT NULL DEFAULT '',
    created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS comm_accounts (
    id           TEXT PRIMARY KEY,
    provider     TEXT NOT NULL CHECK (provider IN ('gmail', 'outlook', 'telegram', 'discord', 'slack', 'custom_smtp')),
    display_name TEXT NOT NULL,
    address      TEXT NOT NULL,
    secret_ref   TEXT,
    enabled      INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS comm_messages (
    id          TEXT PRIMARY KEY,
    account_id  TEXT NOT NULL REFERENCES comm_accounts(id) ON DELETE CASCADE,
    direction   TEXT NOT NULL CHECK (direction IN ('inbound', 'outbound_draft', 'outbound_sent')),
    recipient   TEXT NOT NULL,
    subject     TEXT NOT NULL DEFAULT '',
    body        TEXT NOT NULL,
    approval_id TEXT REFERENCES approval_requests(id) ON DELETE SET NULL,
    status      TEXT NOT NULL CHECK (status IN ('draft', 'waiting_approval', 'sent', 'failed', 'received')),
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS research_sessions (
    id         TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    topic      TEXT NOT NULL,
    summary    TEXT NOT NULL DEFAULT '',
    status     TEXT NOT NULL DEFAULT 'active',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS research_sources (
    id           TEXT PRIMARY KEY,
    session_id   TEXT NOT NULL REFERENCES research_sessions(id) ON DELETE CASCADE,
    url          TEXT NOT NULL,
    title        TEXT NOT NULL,
    excerpt      TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    fetched_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS research_claims (
    id          TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL REFERENCES research_sessions(id) ON DELETE CASCADE,
    source_id   TEXT REFERENCES research_sources(id) ON DELETE SET NULL,
    claim_kind  TEXT NOT NULL CHECK (claim_kind IN ('sourced_fact', 'hypothesis', 'synthesis')),
    statement   TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    CHECK (claim_kind != 'sourced_fact' OR source_id IS NOT NULL)
);

CREATE TABLE IF NOT EXISTS creative_artifacts (
    id               TEXT PRIMARY KEY,
    project_id       TEXT REFERENCES projects(id) ON DELETE SET NULL,
    kind             TEXT NOT NULL CHECK (kind IN ('markdown', 'html', 'csv', 'svg', 'xlsx', 'pdf', 'docx', 'pptx')),
    title            TEXT NOT NULL,
    filename         TEXT NOT NULL,
    storage_rel_path TEXT NOT NULL,
    mime_type        TEXT NOT NULL,
    size_bytes       INTEGER NOT NULL,
    sha256           TEXT NOT NULL,
    created_at       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS workflows (
    id              TEXT PRIMARY KEY,
    project_id      TEXT REFERENCES projects(id) ON DELETE SET NULL,
    name            TEXT NOT NULL,
    description     TEXT NOT NULL DEFAULT '',
    trigger_kind    TEXT NOT NULL CHECK (trigger_kind IN ('manual', 'cron', 'event')),
    schedule_cron   TEXT,
    steps_json      TEXT NOT NULL DEFAULT '[]',
    current_version INTEGER NOT NULL DEFAULT 1,
    enabled         INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS workflow_versions (
    id          TEXT PRIMARY KEY,
    workflow_id TEXT NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
    version     INTEGER NOT NULL,
    steps_json  TEXT NOT NULL,
    change_note TEXT NOT NULL DEFAULT '',
    created_at  TEXT NOT NULL,
    UNIQUE(workflow_id, version)
);

CREATE TABLE IF NOT EXISTS workflow_runs (
    id            TEXT PRIMARY KEY,
    workflow_id   TEXT NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
    version       INTEGER NOT NULL,
    trigger_kind  TEXT NOT NULL,
    status        TEXT NOT NULL CHECK (status IN ('running', 'completed', 'failed', 'cancelled')),
    output_summary TEXT NOT NULL DEFAULT '',
    error_message TEXT,
    started_at    TEXT NOT NULL,
    ended_at      TEXT
);
