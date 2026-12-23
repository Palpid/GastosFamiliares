-- V3 -- ciclo de vida completo de tickets (specs/018-agent-ticket-lifecycle), extiende el
-- subconjunto mínimo de V2 (specs/017-remote-local-agent T040) con líneas, repartos, catálogo de
-- artículos genéricos y un placeholder mínimo de miembros. Puramente aditiva (Principio II por
-- analogía, ver plan.md Constitution Check) -- nunca DROP/DELETE de columnas o tablas existentes.

ALTER TABLE tickets ADD COLUMN image_path TEXT;
-- CURRENT_TIMESTAMP (no una expresión arbitraria como datetime('now')) es el único default no
-- constante que SQLite acepta en ADD COLUMN de forma portable entre versiones.
ALTER TABLE tickets ADD COLUMN received_date TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP;
ALTER TABLE tickets ADD COLUMN registered_by_member_id INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tickets ADD COLUMN processing_status TEXT NOT NULL DEFAULT 'Pending';
ALTER TABLE tickets ADD COLUMN validation_status TEXT NOT NULL DEFAULT 'Pending';
ALTER TABLE tickets ADD COLUMN provider_id INTEGER;
ALTER TABLE tickets ADD COLUMN location_id INTEGER;
ALTER TABLE tickets ADD COLUMN ticket_number TEXT;
ALTER TABLE tickets ADD COLUMN cashier TEXT;
ALTER TABLE tickets ADD COLUMN tax_base REAL NOT NULL DEFAULT 0;
ALTER TABLE tickets ADD COLUMN vat_total REAL NOT NULL DEFAULT 0;
ALTER TABLE tickets ADD COLUMN type TEXT NOT NULL DEFAULT 'Gasto';
ALTER TABLE tickets ADD COLUMN entry_method TEXT NOT NULL DEFAULT 'Manual';
ALTER TABLE tickets ADD COLUMN confidence REAL;

-- Corrección frente a research.md R2: `members` NO es una tabla nueva — ya existe desde
-- V1__initial_schema.sql (subconjunto mínimo de specs/012-member-management para el login local,
-- T008 de specs/017-remote-local-agent), con columnas `id`/`username`/`password_hash`/`role`/
-- `is_active`. expense_splits/contribution_splits referencian su `id` directamente, sin duplicar
-- la tabla ni añadir una columna `name` que no existía en el diseño original.

CREATE TABLE IF NOT EXISTS ticket_lines (
    id                     INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id              INTEGER NOT NULL REFERENCES tickets(id),
    original_text          TEXT NOT NULL,
    specific_article       TEXT,
    generic_article        TEXT,
    category               TEXT,
    quantity               REAL NOT NULL,
    unit                   TEXT,
    unit_price             REAL NOT NULL,
    line_total             REAL NOT NULL,
    vat_rate               REAL NOT NULL,
    confidence             REAL,
    generic_article_code   TEXT,
    article_type           TEXT,
    has_vat_breakdown      INTEGER,
    tax_base               REAL,
    vat_amount             REAL,
    requires_review        INTEGER,
    classification_source  TEXT
);
CREATE INDEX IF NOT EXISTS idx_ticket_lines_ticket_id ON ticket_lines(ticket_id);

CREATE TABLE IF NOT EXISTS expense_splits (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id  INTEGER NOT NULL REFERENCES tickets(id),
    member_id  INTEGER NOT NULL REFERENCES members(id),
    percentage REAL NOT NULL,
    amount     REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_expense_splits_ticket_id ON expense_splits(ticket_id);

CREATE TABLE IF NOT EXISTS contribution_splits (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id  INTEGER NOT NULL REFERENCES tickets(id),
    member_id  INTEGER NOT NULL REFERENCES members(id),
    percentage REAL NOT NULL,
    amount     REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_contribution_splits_ticket_id ON contribution_splits(ticket_id);

CREATE TABLE IF NOT EXISTS generic_articles (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    category_id INTEGER
);

CREATE TABLE IF NOT EXISTS article_equivalences (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    specific_text       TEXT NOT NULL UNIQUE,
    generic_article_id  INTEGER NOT NULL REFERENCES generic_articles(id)
);
