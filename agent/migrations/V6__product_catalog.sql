-- V6 -- catálogo de productos (specs/021-agent-product-catalog). Puramente aditiva: `categories`
-- es nueva, `generic_articles` se extiende (ya existía desde V3 con id/name/category_id, para la
-- normalización de línea de ticket de specs/018) -- article_equivalences no cambia.

CREATE TABLE IF NOT EXISTS categories (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    name                TEXT NOT NULL,
    description         TEXT,
    parent_category_id  INTEGER,
    is_active           INTEGER NOT NULL DEFAULT 1
);

ALTER TABLE generic_articles ADD COLUMN origin TEXT NOT NULL DEFAULT 'Manual';
ALTER TABLE generic_articles ADD COLUMN is_active INTEGER NOT NULL DEFAULT 1;
ALTER TABLE generic_articles ADD COLUMN code TEXT;
ALTER TABLE generic_articles ADD COLUMN vat_rate REAL;
ALTER TABLE generic_articles ADD COLUMN keywords TEXT;
ALTER TABLE generic_articles ADD COLUMN description TEXT;
