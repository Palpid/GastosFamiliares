-- V11 -- servidor MCP integrado en la plataforma (specs/037-agent-mcp-server): vínculo entre un
-- Member local y su cuenta de Keycloak, y el ajuste "MCP activado" por Member (FR-001).
-- Puramente aditiva (data-model.md).

ALTER TABLE members ADD COLUMN email TEXT;
ALTER TABLE members ADD COLUMN mcp_enabled INTEGER NOT NULL DEFAULT 0;

CREATE TABLE member_keycloak_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    member_id INTEGER NOT NULL REFERENCES members(id),
    keycloak_sub TEXT NOT NULL UNIQUE,
    linked_at TEXT NOT NULL
);
CREATE INDEX idx_member_keycloak_links_member_id ON member_keycloak_links(member_id);
