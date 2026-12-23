-- V5 -- proveedores y ubicaciones (specs/020-agent-providers-locations). Puramente aditiva.

CREATE TABLE IF NOT EXISTS provider_types (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE IF NOT EXISTS providers (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    name      TEXT NOT NULL,
    type      TEXT,
    aliases   TEXT,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS locations (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    provider_id INTEGER NOT NULL REFERENCES providers(id),
    name        TEXT NOT NULL,
    address     TEXT,
    city        TEXT,
    postal_code TEXT,
    nif         TEXT,
    phone       TEXT,
    email       TEXT,
    website     TEXT,
    type        TEXT,
    is_active   INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX IF NOT EXISTS idx_locations_provider_id ON locations(provider_id);
