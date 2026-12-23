-- V8 -- gastos periodicos (specs/023-agent-periodic-expenses). Puramente aditiva.

CREATE TABLE IF NOT EXISTS periodic_expenses (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    description  TEXT,
    amount       REAL NOT NULL,
    periodicity  TEXT NOT NULL,
    next_date    TEXT NOT NULL,
    category_id  INTEGER,
    is_active    INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS periodic_expense_expense_splits (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    periodic_expense_id  INTEGER NOT NULL REFERENCES periodic_expenses(id),
    member_id            INTEGER NOT NULL,
    percentage           REAL NOT NULL,
    amount               REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_pe_expense_splits_pe_id ON periodic_expense_expense_splits(periodic_expense_id);

CREATE TABLE IF NOT EXISTS periodic_expense_contribution_splits (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    periodic_expense_id  INTEGER NOT NULL REFERENCES periodic_expenses(id),
    member_id            INTEGER NOT NULL,
    percentage           REAL NOT NULL,
    amount               REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_pe_contribution_splits_pe_id ON periodic_expense_contribution_splits(periodic_expense_id);
