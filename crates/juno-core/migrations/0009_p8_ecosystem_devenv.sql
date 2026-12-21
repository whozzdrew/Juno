-- Phase 8: Ecosystem (Skills, MCP, REST/OpenAPI/Webhooks) & Dev Environment (SPEC §11, §12, §20)

CREATE TABLE IF NOT EXISTS skills (
    id                        TEXT PRIMARY KEY,
    slug                      TEXT NOT NULL UNIQUE,
    name                      TEXT NOT NULL,
    description               TEXT NOT NULL DEFAULT '',
    version                   TEXT NOT NULL DEFAULT '1.0.0',
    author                    TEXT NOT NULL DEFAULT '',
    source_type               TEXT NOT NULL CHECK (source_type IN ('local', 'git', 'marketplace', 'authored')),
    source_uri                TEXT NOT NULL DEFAULT '',
    install_rel_path          TEXT NOT NULL,
    manifest_json             TEXT NOT NULL DEFAULT '{}',
    declared_permissions_json TEXT NOT NULL DEFAULT '[]',
    trust_status              TEXT NOT NULL DEFAULT 'unreviewed' CHECK (trust_status IN ('unreviewed', 'reviewed', 'blocked')),
    enabled                   INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    updated_at                TEXT NOT NULL,
    installed_at              TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS skill_reviews (
    id                  TEXT PRIMARY KEY,
    skill_id            TEXT NOT NULL REFERENCES skills(id) ON DELETE CASCADE,
    reviewer            TEXT NOT NULL,
    rating              INTEGER,
    comment             TEXT NOT NULL DEFAULT '',
    source_registry_url TEXT,
    fetched_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mcp_servers (
    id                   TEXT PRIMARY KEY,
    name                 TEXT NOT NULL,
    transport            TEXT NOT NULL CHECK (transport IN ('stdio', 'streamable_http', 'sse')),
    command              TEXT,
    args_json            TEXT NOT NULL DEFAULT '[]',
    url                  TEXT,
    env_secret_refs_json TEXT NOT NULL DEFAULT '{}',
    auth_secret_ref      TEXT,
    enabled              INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    health_status        TEXT NOT NULL DEFAULT 'unknown',
    last_error           TEXT,
    last_connected_at    TEXT,
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mcp_tools (
    server_id         TEXT NOT NULL REFERENCES mcp_servers(id) ON DELETE CASCADE,
    tool_name         TEXT NOT NULL,
    description       TEXT NOT NULL DEFAULT '',
    input_schema_json TEXT NOT NULL DEFAULT '{}',
    requires_approval INTEGER NOT NULL DEFAULT 0 CHECK (requires_approval IN (0, 1)),
    discovered_at     TEXT NOT NULL,
    PRIMARY KEY (server_id, tool_name)
);

CREATE TABLE IF NOT EXISTS mcp_logs (
    id               TEXT PRIMARY KEY,
    server_id        TEXT NOT NULL REFERENCES mcp_servers(id) ON DELETE CASCADE,
    direction        TEXT NOT NULL CHECK (direction IN ('in', 'out', 'stderr', 'sys')),
    level            TEXT NOT NULL DEFAULT 'info',
    redacted_payload TEXT NOT NULL,
    latency_ms       INTEGER,
    status           TEXT NOT NULL DEFAULT 'ok',
    created_at       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mcp_logs_server ON mcp_logs(server_id, created_at DESC);

CREATE TABLE IF NOT EXISTS integrations (
    id                TEXT PRIMARY KEY,
    kind              TEXT NOT NULL CHECK (kind IN ('rest_api', 'openapi', 'webhook', 'external_app')),
    name              TEXT NOT NULL,
    base_url          TEXT NOT NULL DEFAULT '',
    auth_type         TEXT NOT NULL DEFAULT 'none',
    secret_ref        TEXT,
    config_enc        BLOB,
    openapi_spec_json TEXT,
    enabled           INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    health_status     TEXT NOT NULL DEFAULT 'unknown',
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS api_endpoints (
    id                TEXT PRIMARY KEY,
    integration_id    TEXT NOT NULL REFERENCES integrations(id) ON DELETE CASCADE,
    name              TEXT NOT NULL,
    method            TEXT NOT NULL,
    path              TEXT NOT NULL,
    schema_json       TEXT NOT NULL DEFAULT '{}',
    mutating          INTEGER NOT NULL DEFAULT 0 CHECK (mutating IN (0, 1)),
    requires_approval INTEGER NOT NULL DEFAULT 0 CHECK (requires_approval IN (0, 1))
);

CREATE TABLE IF NOT EXISTS webhooks (
    id                TEXT PRIMARY KEY,
    integration_id    TEXT REFERENCES integrations(id) ON DELETE CASCADE,
    direction         TEXT NOT NULL CHECK (direction IN ('inbound', 'outbound')),
    name              TEXT NOT NULL,
    url_or_path       TEXT NOT NULL,
    hmac_secret_ref   TEXT,
    enabled           INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    last_triggered_at TEXT
);

CREATE TABLE IF NOT EXISTS dev_sessions (
    id               TEXT PRIMARY KEY,
    project_id       TEXT REFERENCES projects(id) ON DELETE SET NULL,
    kind             TEXT NOT NULL CHECK (kind IN ('pty', 'code_exec', 'git')),
    title            TEXT NOT NULL,
    cwd              TEXT NOT NULL,
    shell_or_runtime TEXT NOT NULL,
    sandbox_mode     TEXT NOT NULL CHECK (sandbox_mode IN ('docker', 'restricted_host')),
    status           TEXT NOT NULL,
    started_at       TEXT NOT NULL,
    ended_at         TEXT
);

CREATE TABLE IF NOT EXISTS dev_execution_traces (
    id                   TEXT PRIMARY KEY,
    run_id               TEXT,
    trace_type           TEXT NOT NULL CHECK (trace_type IN ('prompt', 'tool', 'llm', 'mcp', 'code')),
    span_id              TEXT NOT NULL,
    parent_span_id       TEXT,
    label                TEXT NOT NULL,
    redacted_input_json  TEXT NOT NULL DEFAULT '{}',
    redacted_output_json TEXT NOT NULL DEFAULT '{}',
    input_tokens         INTEGER NOT NULL DEFAULT 0,
    output_tokens        INTEGER NOT NULL DEFAULT 0,
    duration_ms          INTEGER NOT NULL DEFAULT 0,
    status               TEXT NOT NULL,
    created_at           TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_dev_traces_created ON dev_execution_traces(created_at DESC);
