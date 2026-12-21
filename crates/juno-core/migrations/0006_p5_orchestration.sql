-- Phase 5: Swarms, Agent Rooms & Visual Chains (SPEC §7, §8)

CREATE TABLE IF NOT EXISTS agent_rooms (
    id         TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    swarm_id   TEXT,
    title      TEXT NOT NULL,
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS swarms (
    id                   TEXT PRIMARY KEY,
    project_id           TEXT REFERENCES projects(id) ON DELETE SET NULL,
    conversation_id      TEXT REFERENCES conversations(id) ON DELETE SET NULL,
    room_id              TEXT REFERENCES agent_rooms(id) ON DELETE SET NULL,
    goal                 TEXT NOT NULL,
    selection_mode       TEXT NOT NULL DEFAULT 'auto' CHECK (selection_mode IN ('auto', 'manual')),
    status               TEXT NOT NULL DEFAULT 'planned' CHECK (status IN (
        'planned', 'running', 'paused', 'waiting_approval', 'completed', 'failed', 'cancelled', 'interrupted'
    )),
    max_concurrency      INTEGER NOT NULL DEFAULT 3,
    budget_limit_usd     REAL,
    tokens_used          INTEGER NOT NULL DEFAULT 0,
    cost_usd             REAL NOT NULL DEFAULT 0.0,
    plan_json            TEXT NOT NULL DEFAULT '{}',
    final_output         TEXT,
    verification_summary TEXT,
    error_message        TEXT,
    created_at           TEXT NOT NULL,
    started_at           TEXT,
    ended_at             TEXT
);

CREATE INDEX IF NOT EXISTS idx_swarms_created ON swarms(created_at DESC);

CREATE TABLE IF NOT EXISTS swarm_tasks (
    id                TEXT PRIMARY KEY,
    swarm_id          TEXT NOT NULL REFERENCES swarms(id) ON DELETE CASCADE,
    agent_id          TEXT REFERENCES agents(id) ON DELETE SET NULL,
    title             TEXT NOT NULL,
    instructions      TEXT NOT NULL,
    status            TEXT NOT NULL DEFAULT 'pending' CHECK (status IN (
        'pending', 'running', 'waiting_approval', 'completed', 'failed', 'cancelled', 'skipped'
    )),
    attempt_count     INTEGER NOT NULL DEFAULT 0,
    max_retries       INTEGER NOT NULL DEFAULT 1,
    requires_approval INTEGER NOT NULL DEFAULT 0 CHECK (requires_approval IN (0, 1)),
    approval_id       TEXT REFERENCES approval_requests(id) ON DELETE SET NULL,
    output_text       TEXT,
    error_message     TEXT,
    tokens_used       INTEGER NOT NULL DEFAULT 0,
    cost_usd          REAL NOT NULL DEFAULT 0.0,
    started_at        TEXT,
    ended_at          TEXT
);

CREATE INDEX IF NOT EXISTS idx_swarm_tasks_swarm ON swarm_tasks(swarm_id);

CREATE TABLE IF NOT EXISTS swarm_task_deps (
    task_id            TEXT NOT NULL REFERENCES swarm_tasks(id) ON DELETE CASCADE,
    depends_on_task_id TEXT NOT NULL REFERENCES swarm_tasks(id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, depends_on_task_id)
);

CREATE TABLE IF NOT EXISTS swarm_messages (
    id            TEXT PRIMARY KEY,
    swarm_id      TEXT NOT NULL REFERENCES swarms(id) ON DELETE CASCADE,
    room_id       TEXT REFERENCES agent_rooms(id) ON DELETE CASCADE,
    from_agent_id TEXT,
    to_agent_id   TEXT,
    task_id       TEXT,
    msg_type      TEXT NOT NULL CHECK (msg_type IN (
        'proposal', 'message', 'decision', 'assignment', 'output', 'system'
    )),
    content       TEXT NOT NULL,
    created_at    TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_swarm_messages_swarm ON swarm_messages(swarm_id, created_at ASC);

CREATE TABLE IF NOT EXISTS chains (
    id          TEXT PRIMARY KEY,
    project_id  TEXT REFERENCES projects(id) ON DELETE SET NULL,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    graph_json  TEXT NOT NULL,
    version     INTEGER NOT NULL DEFAULT 1,
    is_template INTEGER NOT NULL DEFAULT 0 CHECK (is_template IN (0, 1)),
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chain_runs (
    id              TEXT PRIMARY KEY,
    chain_id        TEXT NOT NULL REFERENCES chains(id) ON DELETE CASCADE,
    chain_version   INTEGER NOT NULL DEFAULT 1,
    status          TEXT NOT NULL CHECK (status IN (
        'running', 'paused', 'waiting_approval', 'completed', 'failed', 'cancelled', 'interrupted'
    )),
    input_json      TEXT NOT NULL DEFAULT '{}',
    output_json     TEXT,
    current_node_id TEXT,
    error_message   TEXT,
    started_at      TEXT NOT NULL,
    ended_at        TEXT
);

CREATE INDEX IF NOT EXISTS idx_chain_runs_chain ON chain_runs(chain_id, started_at DESC);

CREATE TABLE IF NOT EXISTS chain_node_runs (
    id            TEXT PRIMARY KEY,
    chain_run_id  TEXT NOT NULL REFERENCES chain_runs(id) ON DELETE CASCADE,
    node_id       TEXT NOT NULL,
    node_type     TEXT NOT NULL,
    attempt       INTEGER NOT NULL DEFAULT 1,
    status        TEXT NOT NULL CHECK (status IN (
        'pending', 'running', 'completed', 'failed', 'skipped', 'waiting_approval'
    )),
    input_json    TEXT NOT NULL DEFAULT '{}',
    output_json   TEXT,
    error_message TEXT,
    duration_ms   INTEGER,
    started_at    TEXT NOT NULL,
    ended_at      TEXT
);

CREATE INDEX IF NOT EXISTS idx_chain_node_runs_run ON chain_node_runs(chain_run_id, started_at ASC);
