-- Juno Phase 3 Schema: Voice sessions & cached voice profiles
-- Forward-only, checksummed. Never edit shipped migrations.

CREATE TABLE IF NOT EXISTS voice_sessions (
    id              TEXT PRIMARY KEY,
    conversation_id TEXT REFERENCES conversations(id) ON DELETE SET NULL,
    mode            TEXT NOT NULL CHECK (mode IN ('ptt_hold', 'ptt_toggle', 'continuous')),
    started_at      TEXT NOT NULL,
    ended_at        TEXT,
    duration_ms     INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
    stt_provider    TEXT,
    tts_provider    TEXT,
    voice_id        TEXT,
    transcript      TEXT,
    status          TEXT NOT NULL CHECK (status IN ('active', 'completed', 'cancelled', 'error')),
    error_message   TEXT
);

CREATE INDEX IF NOT EXISTS idx_voice_sessions_started
    ON voice_sessions (started_at DESC);

CREATE TABLE IF NOT EXISTS voice_profiles (
    id            TEXT PRIMARY KEY,
    provider_kind TEXT NOT NULL,
    voice_id      TEXT NOT NULL,
    display_name  TEXT NOT NULL,
    language      TEXT NOT NULL DEFAULT 'en-US',
    gender_hint   TEXT NOT NULL DEFAULT 'unknown' CHECK (gender_hint IN ('feminine', 'masculine', 'neutral', 'unknown')),
    quality       TEXT NOT NULL DEFAULT 'standard' CHECK (quality IN ('compact', 'enhanced', 'premium', 'neural', 'standard')),
    is_default    INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    updated_at    TEXT NOT NULL,
    UNIQUE (provider_kind, voice_id)
);
