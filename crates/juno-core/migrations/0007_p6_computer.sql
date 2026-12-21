-- Phase 6: Computer Control & AI Cursor Overlay (SPEC §9)

CREATE TABLE IF NOT EXISTS computer_sessions (
    id                TEXT PRIMARY KEY,
    project_id        TEXT REFERENCES projects(id) ON DELETE SET NULL,
    agent_id          TEXT REFERENCES agents(id) ON DELETE SET NULL,
    status            TEXT NOT NULL CHECK (status IN (
        'active', 'paused', 'taken_over', 'stopped', 'completed', 'failed', 'interrupted'
    )),
    active_display_id TEXT,
    active_app        TEXT,
    objective         TEXT NOT NULL,
    started_at        TEXT NOT NULL,
    ended_at          TEXT,
    error_message     TEXT
);

CREATE INDEX IF NOT EXISTS idx_computer_sessions_started ON computer_sessions(started_at DESC);

CREATE TABLE IF NOT EXISTS computer_actions (
    id                    TEXT PRIMARY KEY,
    session_id            TEXT NOT NULL REFERENCES computer_sessions(id) ON DELETE CASCADE,
    seq                   INTEGER NOT NULL,
    action_type           TEXT NOT NULL,
    target_app            TEXT,
    target_label          TEXT,
    x                     REAL,
    y                     REAL,
    x2                    REAL,
    y2                    REAL,
    payload_redacted_json TEXT NOT NULL DEFAULT '{}',
    screenshot_rel_path   TEXT,
    verification_status   TEXT NOT NULL DEFAULT 'unverified' CHECK (verification_status IN (
        'unverified', 'verified', 'failed', 'skipped'
    )),
    approval_id           TEXT REFERENCES approval_requests(id) ON DELETE SET NULL,
    status                TEXT NOT NULL CHECK (status IN (
        'pending', 'running', 'waiting_approval', 'completed', 'failed', 'cancelled'
    )),
    error_message         TEXT,
    duration_ms           INTEGER,
    created_at            TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_computer_actions_session ON computer_actions(session_id, seq ASC);
