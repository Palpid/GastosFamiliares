-- V13 -- conciliación bancaria avanzada (specs/039-advanced-bank-reconciliation). Puramente
-- aditiva: no toca bank_reconciliations de V12 (specs/038) en absoluto.

ALTER TABLE bank_accounts ADD COLUMN account_type TEXT NOT NULL DEFAULT 'Checking';

ALTER TABLE bank_statement_records ADD COLUMN movement_type TEXT NOT NULL DEFAULT 'Expense';
ALTER TABLE bank_statement_records ADD COLUMN lifecycle_status TEXT NOT NULL DEFAULT 'Confirmed';
ALTER TABLE bank_statement_records ADD COLUMN superseded_by_record_id INTEGER;

ALTER TABLE tickets ADD COLUMN payment_account_id INTEGER;

CREATE TABLE IF NOT EXISTS internal_transfers (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    outgoing_record_id   INTEGER NOT NULL UNIQUE REFERENCES bank_statement_records(id),
    incoming_record_id   INTEGER NOT NULL UNIQUE REFERENCES bank_statement_records(id),
    created_at           TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS reconciliation_groups (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    match_type         TEXT NOT NULL,
    match_confidence   REAL,
    match_reason       TEXT,
    status             TEXT NOT NULL DEFAULT 'Confirmed',
    total_difference   REAL NOT NULL DEFAULT 0,
    created_at         TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS reconciliation_group_items (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    group_id         INTEGER NOT NULL REFERENCES reconciliation_groups(id),
    item_type        TEXT NOT NULL,
    item_id          INTEGER NOT NULL,
    amount_applied   REAL NOT NULL,
    UNIQUE (item_type, item_id)
);
CREATE INDEX IF NOT EXISTS idx_reconciliation_group_items_group_id ON reconciliation_group_items(group_id);

CREATE TABLE IF NOT EXISTS credit_card_settlements (
    id                       INTEGER PRIMARY KEY AUTOINCREMENT,
    credit_card_account_id   INTEGER NOT NULL REFERENCES bank_accounts(id),
    settlement_record_id     INTEGER NOT NULL UNIQUE REFERENCES bank_statement_records(id),
    amount                   REAL NOT NULL,
    is_partial               INTEGER NOT NULL DEFAULT 0,
    created_at               TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS credit_card_settlement_items (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    settlement_id    INTEGER NOT NULL REFERENCES credit_card_settlements(id),
    item_type        TEXT NOT NULL,
    item_id          INTEGER NOT NULL,
    amount_applied   REAL NOT NULL,
    UNIQUE (item_type, item_id)
);
CREATE INDEX IF NOT EXISTS idx_credit_card_settlement_items_settlement_id ON credit_card_settlement_items(settlement_id);
