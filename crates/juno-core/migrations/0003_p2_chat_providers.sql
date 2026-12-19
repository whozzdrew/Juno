-- Juno Phase 2 Schema: AI Chat, Folders, Branching, Compare, Attachments, Saved Responses, Pricing & Router
-- Forward-only, checksummed. Never edit shipped migrations.

CREATE TABLE IF NOT EXISTS conversation_folders (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_conversation_folders_project
    ON conversation_folders (project_id, sort_order ASC);

CREATE TABLE IF NOT EXISTS conversations (
    id                  TEXT PRIMARY KEY,
    title               TEXT NOT NULL,
    folder_id           TEXT REFERENCES conversation_folders(id) ON DELETE SET NULL,
    project_id          TEXT REFERENCES projects(id) ON DELETE SET NULL,
    provider_id         TEXT REFERENCES providers(id) ON DELETE SET NULL,
    model_id            TEXT REFERENCES models(id) ON DELETE SET NULL,
    routing_mode        TEXT NOT NULL DEFAULT 'auto' CHECK (routing_mode IN ('auto', 'manual')),
    reasoning_mode      TEXT,
    custom_instructions TEXT,
    execution_mode      TEXT NOT NULL DEFAULT 'normal',
    archived_at         TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_conversations_updated
    ON conversations (updated_at DESC)
    WHERE archived_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_conversations_folder ON conversations (folder_id);
CREATE INDEX IF NOT EXISTS idx_conversations_project ON conversations (project_id);

CREATE TABLE IF NOT EXISTS messages (
    id                   TEXT PRIMARY KEY,
    row_id               INTEGER UNIQUE,
    conversation_id      TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    parent_message_id    TEXT REFERENCES messages(id) ON DELETE SET NULL,
    compare_group_id     TEXT,
    role                 TEXT NOT NULL CHECK (role IN ('system', 'user', 'assistant', 'tool')),
    content              TEXT NOT NULL DEFAULT '',
    status               TEXT NOT NULL DEFAULT 'completed' CHECK (status IN ('streaming', 'completed', 'cancelled', 'error')),
    error_message        TEXT,
    execution_mode       TEXT,
    provider_id          TEXT,
    model_id             TEXT,
    input_tokens         INTEGER NOT NULL DEFAULT 0 CHECK (input_tokens >= 0),
    output_tokens        INTEGER NOT NULL DEFAULT 0 CHECK (output_tokens >= 0),
    cached_tokens        INTEGER NOT NULL DEFAULT 0 CHECK (cached_tokens >= 0),
    latency_ms           INTEGER CHECK (latency_ms IS NULL OR latency_ms >= 0),
    cost_usd             REAL CHECK (cost_usd IS NULL OR cost_usd >= 0.0),
    cost_kind            TEXT NOT NULL DEFAULT 'unknown' CHECK (cost_kind IN ('estimated', 'confirmed', 'unknown')),
    used_memory_ids_json TEXT NOT NULL DEFAULT '[]',
    voice_session_id     TEXT,
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_messages_conversation
    ON messages (conversation_id, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_messages_parent ON messages (parent_message_id);
CREATE INDEX IF NOT EXISTS idx_messages_compare ON messages (compare_group_id);

CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    content,
    content='messages',
    content_rowid='row_id'
);

CREATE TRIGGER IF NOT EXISTS trg_messages_ai
AFTER INSERT ON messages
WHEN NEW.row_id IS NOT NULL AND NEW.content != ''
BEGIN
    INSERT INTO messages_fts(rowid, content) VALUES (NEW.row_id, NEW.content);
END;

CREATE TRIGGER IF NOT EXISTS trg_messages_ad
AFTER DELETE ON messages
WHEN OLD.row_id IS NOT NULL AND OLD.content != ''
BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, content) VALUES ('delete', OLD.row_id, OLD.content);
END;

CREATE TRIGGER IF NOT EXISTS trg_messages_au
AFTER UPDATE ON messages
BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, content)
    SELECT 'delete', OLD.row_id, OLD.content
    WHERE OLD.row_id IS NOT NULL AND OLD.content != '';

    INSERT INTO messages_fts(rowid, content)
    SELECT NEW.row_id, NEW.content
    WHERE NEW.row_id IS NOT NULL AND NEW.content != '';
END;

CREATE TABLE IF NOT EXISTS attachments (
    id               TEXT PRIMARY KEY,
    conversation_id  TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    message_id       TEXT REFERENCES messages(id) ON DELETE SET NULL,
    filename         TEXT NOT NULL,
    mime_type        TEXT NOT NULL,
    kind             TEXT NOT NULL CHECK (kind IN ('image', 'pdf', 'document', 'code', 'other')),
    size_bytes       INTEGER NOT NULL CHECK (size_bytes >= 0),
    sha256           TEXT NOT NULL,
    storage_rel_path TEXT NOT NULL,
    extracted_text   TEXT,
    created_at       TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_attachments_conversation ON attachments (conversation_id);
CREATE INDEX IF NOT EXISTS idx_attachments_message ON attachments (message_id);

CREATE TABLE IF NOT EXISTS saved_responses (
    id              TEXT PRIMARY KEY,
    conversation_id TEXT REFERENCES conversations(id) ON DELETE SET NULL,
    message_id      TEXT REFERENCES messages(id) ON DELETE SET NULL,
    title           TEXT NOT NULL,
    content         TEXT NOT NULL,
    tags_json       TEXT NOT NULL DEFAULT '[]',
    created_at      TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_saved_responses_created ON saved_responses (created_at DESC);

CREATE TABLE IF NOT EXISTS model_pricing (
    id                   TEXT PRIMARY KEY,
    provider_kind        TEXT NOT NULL,
    model_pattern        TEXT NOT NULL,
    input_cost_per_mtok  REAL NOT NULL CHECK (input_cost_per_mtok >= 0.0),
    output_cost_per_mtok REAL NOT NULL CHECK (output_cost_per_mtok >= 0.0),
    source               TEXT NOT NULL DEFAULT 'catalog_est' CHECK (source IN ('provider', 'manual', 'catalog_est')),
    updated_at           TEXT NOT NULL,
    UNIQUE (provider_kind, model_pattern)
);

CREATE TABLE IF NOT EXISTS router_config (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    default_model_id    TEXT REFERENCES models(id) ON DELETE SET NULL,
    fallback_chain_json TEXT NOT NULL DEFAULT '[]',
    prefer_local        INTEGER NOT NULL DEFAULT 0 CHECK (prefer_local IN (0, 1)),
    max_cost_per_mtok   REAL CHECK (max_cost_per_mtok IS NULL OR max_cost_per_mtok >= 0.0),
    updated_at          TEXT NOT NULL
);

INSERT INTO router_config (id, default_model_id, fallback_chain_json, prefer_local, max_cost_per_mtok, updated_at)
SELECT 1, NULL, '[]', 0, NULL, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
WHERE NOT EXISTS (SELECT 1 FROM router_config WHERE id = 1);
