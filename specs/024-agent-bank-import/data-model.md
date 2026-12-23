# Data Model: Importación de extractos bancarios a través del agente remoto

## `banks` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `name` | `TEXT NOT NULL` | |
| `swift_code` | `TEXT` | |
| `file_helpers_config` | `TEXT` | opaco, no usado por el parseo de esta ronda (research.md R1) |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | |

## `bank_accounts` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `bank_id` | `INTEGER NOT NULL REFERENCES banks(id)` | |
| `account_number` | `TEXT` | |
| `alias` | `TEXT` | |
| `currency` | `TEXT` | |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | |
| `initial_balance` | `REAL NOT NULL DEFAULT 0` | |
| `initial_balance_date` | `TEXT` | ISO 8601 |

## `bank_account_members` (nueva, N:M)

| Columna | Tipo |
|---|---|
| `bank_account_id` | `INTEGER NOT NULL REFERENCES bank_accounts(id)` |
| `member_id` | `INTEGER NOT NULL` |

`PRIMARY KEY (bank_account_id, member_id)`.

## `bank_statement_imports` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `bank_account_id` | `INTEGER NOT NULL REFERENCES bank_accounts(id)` | |
| `file_name` | `TEXT NOT NULL` | |
| `import_date` | `TEXT NOT NULL` | |
| `status` | `TEXT NOT NULL` | `Pending`\|`Parsing`\|`Parsed`\|`Failed` |
| `record_count` | `INTEGER NOT NULL DEFAULT 0` | |
| `imported_by_member_id` | `INTEGER` | |

## `bank_statement_records` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `bank_statement_import_id` | `INTEGER NOT NULL REFERENCES bank_statement_imports(id)` | |
| `transaction_date` | `TEXT NOT NULL` | |
| `value_date` | `TEXT` | |
| `description` | `TEXT` | |
| `amount` | `REAL NOT NULL` | |
| `balance` | `REAL` | |
| `status` | `TEXT NOT NULL DEFAULT 'Pending'` | `Pending`\|`Imported`\|`Rejected`\|`Duplicate` |
| `import_hash` | `TEXT` | research.md R2 |

## `tickets` (extiende `V3__tickets_full.sql`)

| Columna | Tipo | Nota |
|---|---|---|
| `bank_statement_record_id` | `INTEGER` | nueva — vínculo 1:1 con el registro origen (FR-004) |
