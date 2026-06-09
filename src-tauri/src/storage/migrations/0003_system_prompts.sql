-- 0003: User-defined system prompt presets.
-- The four built-in presets (default/coder/translator/analyzer) live in
-- code (`PRESET_PROMPTS` in `system-prompts.ts`) and are always
-- available. This table only stores *additional* custom presets
-- that the user creates from the UI.

CREATE TABLE IF NOT EXISTS system_prompts (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,
    description     TEXT,
    body            TEXT NOT NULL,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_system_prompts_updated ON system_prompts(updated_at DESC);
