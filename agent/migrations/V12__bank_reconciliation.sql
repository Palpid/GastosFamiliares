-- V12 -- conciliación bancaria explícita (specs/038-bank-reconciliation). Puramente aditiva.

CREATE TABLE IF NOT EXISTS bank_reconciliations (
    id                          INTEGER PRIMARY KEY AUTOINCREMENT,
    bank_statement_record_id    INTEGER NOT NULL UNIQUE REFERENCES bank_statement_records(id),
    ticket_id                   INTEGER NOT NULL UNIQUE REFERENCES tickets(id),
    match_type                  TEXT NOT NULL,
    match_confidence            REAL,
    created_at                  TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Nuevo valor de bank_statement_records.status: 'Reconciled' (vincular a ticket existente,
-- FR-001/US1) — se añade junto a los ya existentes (Pending, Imported, Rejected, Duplicate),
-- ninguno se elimina ni se reinterpreta.
