-- Phase 4: Agents, Avatars, Versioning, Tool/Skill/MCP Grants & Runs (SPEC §6)

CREATE TABLE IF NOT EXISTS avatars (
    id                TEXT PRIMARY KEY,
    kind              TEXT NOT NULL CHECK (kind IN ('library', 'uploaded', 'ai_generated')),
    library_key       TEXT,
    primary_color     TEXT NOT NULL DEFAULT '#1f2937',
    accent_color      TEXT NOT NULL DEFAULT '#ebe6dc',
    storage_rel_path  TEXT,
    mime_type         TEXT,
    generation_prompt TEXT,
    created_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS agents (
    id                  TEXT PRIMARY KEY,
    slug                TEXT NOT NULL UNIQUE,
    name                TEXT NOT NULL,
    avatar_id           TEXT REFERENCES avatars(id) ON DELETE SET NULL,
    description         TEXT NOT NULL DEFAULT '',
    personality         TEXT NOT NULL DEFAULT '',
    role                TEXT NOT NULL DEFAULT 'assistant',
    specialization      TEXT NOT NULL DEFAULT '',
    system_prompt       TEXT NOT NULL DEFAULT '',
    provider_id         TEXT REFERENCES providers(id) ON DELETE SET NULL,
    model_id            TEXT REFERENCES models(id) ON DELETE SET NULL,
    memory_enabled      INTEGER NOT NULL DEFAULT 1 CHECK (memory_enabled IN (0, 1)),
    memory_scope_json   TEXT NOT NULL DEFAULT '["agent","project"]',
    max_steps           INTEGER NOT NULL DEFAULT 8,
    max_tokens_per_run  INTEGER NOT NULL DEFAULT 16000,
    budget_limit_usd    REAL,
    current_version     INTEGER NOT NULL DEFAULT 1,
    presence_state      TEXT NOT NULL DEFAULT 'idle' CHECK (presence_state IN (
        'idle', 'thinking', 'working', 'communicating', 'waiting', 'paused', 'completed', 'failed'
    )),
    is_template_origin  INTEGER NOT NULL DEFAULT 0 CHECK (is_template_origin IN (0, 1)),
    archived_at         TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_agents_archived ON agents(archived_at, updated_at DESC);

CREATE TABLE IF NOT EXISTS agent_versions (
    id            TEXT PRIMARY KEY,
    agent_id      TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    version       INTEGER NOT NULL,
    snapshot_json TEXT NOT NULL,
    change_note   TEXT NOT NULL DEFAULT '',
    created_at    TEXT NOT NULL,
    UNIQUE(agent_id, version)
);

CREATE TABLE IF NOT EXISTS agent_tool_grants (
    agent_id    TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    tool_key    TEXT NOT NULL,
    enabled     INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    config_json TEXT NOT NULL DEFAULT '{}',
    PRIMARY KEY (agent_id, tool_key)
);

CREATE TABLE IF NOT EXISTS agent_skill_assignments (
    agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    skill_id TEXT NOT NULL,
    enabled  INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    PRIMARY KEY (agent_id, skill_id)
);

CREATE TABLE IF NOT EXISTS agent_mcp_assignments (
    agent_id         TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    mcp_server_id    TEXT NOT NULL,
    tool_filter_json TEXT NOT NULL DEFAULT '[]',
    enabled          INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    PRIMARY KEY (agent_id, mcp_server_id)
);

CREATE TABLE IF NOT EXISTS agent_runs (
    id              TEXT PRIMARY KEY,
    agent_id        TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    agent_version   INTEGER NOT NULL DEFAULT 1,
    project_id      TEXT REFERENCES projects(id) ON DELETE SET NULL,
    conversation_id TEXT REFERENCES conversations(id) ON DELETE SET NULL,
    parent_run_id   TEXT,
    status          TEXT NOT NULL CHECK (status IN (
        'idle', 'thinking', 'working', 'communicating', 'waiting', 'paused', 'completed', 'failed', 'cancelled', 'interrupted'
    )),
    input_prompt    TEXT NOT NULL,
    final_output    TEXT,
    steps_used      INTEGER NOT NULL DEFAULT 0,
    tokens_used     INTEGER NOT NULL DEFAULT 0,
    cost_usd        REAL NOT NULL DEFAULT 0.0,
    trace_json      TEXT NOT NULL DEFAULT '[]',
    error_message   TEXT,
    started_at      TEXT NOT NULL,
    ended_at        TEXT
);

CREATE INDEX IF NOT EXISTS idx_agent_runs_agent ON agent_runs(agent_id, started_at DESC);
