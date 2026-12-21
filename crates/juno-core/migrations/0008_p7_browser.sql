-- Phase 7: Built-in Multi-Tab Browser, Isolated Profiles & Automation (SPEC §10)

CREATE TABLE IF NOT EXISTS browser_profiles (
    id                   TEXT PRIMARY KEY,
    name                 TEXT NOT NULL,
    storage_rel_path     TEXT NOT NULL,
    is_external_cdp      INTEGER NOT NULL DEFAULT 0 CHECK (is_external_cdp IN (0, 1)),
    cdp_endpoint         TEXT,
    allowed_domains_json TEXT NOT NULL DEFAULT '[]',
    denied_domains_json  TEXT NOT NULL DEFAULT '[]',
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS browser_tabs (
    id                   TEXT PRIMARY KEY,
    profile_id           TEXT NOT NULL REFERENCES browser_profiles(id) ON DELETE CASCADE,
    title                TEXT NOT NULL DEFAULT 'New Tab',
    url                  TEXT NOT NULL DEFAULT 'about:blank',
    is_active            INTEGER NOT NULL DEFAULT 0 CHECK (is_active IN (0, 1)),
    sort_order           INTEGER NOT NULL DEFAULT 0,
    last_screenshot_path TEXT,
    updated_at           TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_browser_tabs_profile ON browser_tabs(profile_id, sort_order ASC);

CREATE TABLE IF NOT EXISTS browser_bookmarks (
    id          TEXT PRIMARY KEY,
    profile_id  TEXT NOT NULL REFERENCES browser_profiles(id) ON DELETE CASCADE,
    folder      TEXT NOT NULL DEFAULT 'Bookmarks',
    title       TEXT NOT NULL,
    url         TEXT NOT NULL,
    favicon_url TEXT,
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS browser_history (
    id         TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES browser_profiles(id) ON DELETE CASCADE,
    url        TEXT NOT NULL,
    title      TEXT NOT NULL,
    visited_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_browser_history_visited ON browser_history(profile_id, visited_at DESC);

CREATE TABLE IF NOT EXISTS browser_downloads (
    id               TEXT PRIMARY KEY,
    profile_id       TEXT NOT NULL REFERENCES browser_profiles(id) ON DELETE CASCADE,
    url              TEXT NOT NULL,
    storage_rel_path TEXT,
    filename         TEXT NOT NULL,
    mime_type        TEXT,
    size_bytes       INTEGER NOT NULL DEFAULT 0,
    status           TEXT NOT NULL CHECK (status IN ('pending', 'completed', 'failed', 'cancelled')),
    error_message    TEXT,
    started_at       TEXT NOT NULL,
    ended_at         TEXT
);
