-- V9 -- importacion de extractos bancarios (specs/024-agent-bank-import). Puramente aditiva.

CREATE TABLE IF NOT EXISTS banks (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    name                 TEXT NOT NULL,
    swift_code           TEXT,
    file_helpers_config  TEXT,
    is_active            INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS bank_accounts (
    id                     INTEGER PRIMARY KEY AUTOINCREMENT,
    bank_id                INTEGER NOT NULL REFERENCES banks(id),
    account_number         TEXT,
    alias                  TEXT,
    currency               TEXT,
    is_active              INTEGER NOT NULL DEFAULT 1,
    initial_balance        REAL NOT NULL DEFAULT 0,
    initial_balance_date   TEXT
);

CREATE TABLE IF NOT EXISTS bank_account_members (
    bank_account_id  INTEGER NOT NULL REFERENCES bank_accounts(id),
    member_id        INTEGER NOT NULL,
    PRIMARY KEY (bank_account_id, member_id)
);

CREATE TABLE IF NOT EXISTS bank_statement_imports (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    bank_account_id         INTEGER NOT NULL REFERENCES bank_accounts(id),
    file_name               TEXT NOT NULL,
    import_date             TEXT NOT NULL,
    status                  TEXT NOT NULL,
    record_count            INTEGER NOT NULL DEFAULT 0,
    imported_by_member_id   INTEGER
);

CREATE TABLE IF NOT EXISTS bank_statement_records (
    id                          INTEGER PRIMARY KEY AUTOINCREMENT,
    bank_statement_import_id    INTEGER NOT NULL REFERENCES bank_statement_imports(id),
    transaction_date            TEXT NOT NULL,
    value_date                  TEXT,
    description                 TEXT,
    amount                      REAL NOT NULL,
    balance                     REAL,
    status                      TEXT NOT NULL DEFAULT 'Pending',
    import_hash                 TEXT
);
CREATE INDEX IF NOT EXISTS idx_bsr_import_id ON bank_statement_records(bank_statement_import_id);
CREATE INDEX IF NOT EXISTS idx_bsr_import_hash ON bank_statement_records(import_hash);

ALTER TABLE tickets ADD COLUMN bank_statement_record_id INTEGER;
