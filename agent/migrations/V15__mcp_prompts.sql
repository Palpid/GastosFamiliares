-- specs/043-mcp-standard-prompts: catálogo de prompts MCP por instancia (data-model.md).
CREATE TABLE IF NOT EXISTS mcp_prompts (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    name             TEXT NOT NULL UNIQUE,
    description      TEXT,
    content          TEXT NOT NULL,
    arguments        TEXT NOT NULL DEFAULT '[]', -- JSON: [{"name","description","required"}]
    is_public        INTEGER NOT NULL DEFAULT 0,
    is_factory       INTEGER NOT NULL DEFAULT 0,
    factory_content  TEXT,                       -- solo si is_factory=1 (FR-010a)
    created_at       TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at       TEXT NOT NULL DEFAULT (datetime('now'))
);
