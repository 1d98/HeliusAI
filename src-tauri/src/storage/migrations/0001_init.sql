-- HeliusAI initial schema (M1.T1)
-- All timestamps stored as INTEGER unix epoch seconds (UTC).
-- IDs are UUID v7 stored as TEXT.

CREATE TABLE IF NOT EXISTS providers (
    id              TEXT PRIMARY KEY,
    kind            TEXT NOT NULL CHECK (kind IN ('llamacpp','ollama','openai','anthropic','custom')),
    name            TEXT NOT NULL,
    config_json     TEXT NOT NULL DEFAULT '{}',
    created_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS local_models (
    id                  TEXT PRIMARY KEY,
    provider_id         TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
    display_name        TEXT NOT NULL,
    family              TEXT,
    hf_repo             TEXT,
    hf_file             TEXT,
    path                TEXT NOT NULL,
    size_bytes          INTEGER NOT NULL DEFAULT 0,
    quantization        TEXT,
    context_length      INTEGER NOT NULL DEFAULT 4096,
    chat_template       TEXT,
    capabilities_json   TEXT NOT NULL DEFAULT '{"tools":false,"vision":false,"jsonMode":false,"parallelToolCalls":false}'
);

CREATE INDEX IF NOT EXISTS idx_local_models_provider ON local_models(provider_id);

CREATE TABLE IF NOT EXISTS downloads (
    id              TEXT PRIMARY KEY,
    hf_repo         TEXT NOT NULL,
    hf_file         TEXT NOT NULL,
    dest_path       TEXT NOT NULL,
    status          TEXT NOT NULL CHECK (status IN ('queued','downloading','paused','completed','failed','cancelled')),
    bytes_total     INTEGER,
    bytes_done      INTEGER NOT NULL DEFAULT 0,
    error           TEXT,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_downloads_status ON downloads(status);

CREATE TABLE IF NOT EXISTS sessions (
    id              TEXT PRIMARY KEY,
    title           TEXT NOT NULL,
    provider_id     TEXT NOT NULL REFERENCES providers(id) ON DELETE RESTRICT,
    model_id        TEXT NOT NULL,
    system_prompt   TEXT,
    pinned          INTEGER NOT NULL DEFAULT 0,
    archived        INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sessions_pinned ON sessions(pinned);
CREATE INDEX IF NOT EXISTS idx_sessions_archived ON sessions(archived);
CREATE INDEX IF NOT EXISTS idx_sessions_updated ON sessions(updated_at DESC);

CREATE TABLE IF NOT EXISTS mcp_servers (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,
    transport       TEXT NOT NULL CHECK (transport IN ('stdio','sse','http')),
    enabled         INTEGER NOT NULL DEFAULT 1,
    config_json     TEXT NOT NULL DEFAULT '{}',
    created_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tool_permissions (
    tool_id         TEXT PRIMARY KEY,
    scope           TEXT NOT NULL CHECK (scope IN ('always','ask','deny')),
    constraints_json TEXT
);

CREATE TABLE IF NOT EXISTS settings (
    key             TEXT PRIMARY KEY,
    value           TEXT NOT NULL
);
