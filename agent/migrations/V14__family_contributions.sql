-- V14 -- aportaciones familiares y atribución de gasto por línea
-- (specs/040-family-contributions). Puramente aditiva.

ALTER TABLE bank_accounts ADD COLUMN is_family_account INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS family_contributions (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    member_id         INTEGER NOT NULL REFERENCES members(id),
    amount            REAL NOT NULL,
    contribution_date TEXT NOT NULL,
    source_type       TEXT NOT NULL,
    source_ref_type   TEXT,
    source_ref_id     INTEGER,
    status            TEXT NOT NULL DEFAULT 'Confirmed',
    created_at        TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_family_contributions_member_date ON family_contributions(member_id, contribution_date);

CREATE TABLE IF NOT EXISTS ticket_line_attributions (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_line_id  INTEGER NOT NULL REFERENCES ticket_lines(id),
    member_id       INTEGER NOT NULL REFERENCES members(id),
    proportion      REAL NOT NULL DEFAULT 1.0,
    UNIQUE (ticket_line_id, member_id)
);
CREATE INDEX IF NOT EXISTS idx_ticket_line_attributions_line_id ON ticket_line_attributions(ticket_line_id);
