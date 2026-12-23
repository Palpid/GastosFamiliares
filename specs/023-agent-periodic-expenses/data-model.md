# Data Model: Gastos periódicos a través del agente remoto

## `periodic_expenses` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `name` | `TEXT NOT NULL` | |
| `description` | `TEXT` | |
| `amount` | `REAL NOT NULL` | |
| `periodicity` | `TEXT NOT NULL` | `Weekly`\|`Monthly`\|`Quarterly`\|`Yearly` |
| `next_date` | `TEXT NOT NULL` | ISO 8601 (`YYYY-MM-DD`), comparable lexicográficamente igual que `tickets.ticket_date` |
| `category_id` | `INTEGER` | |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | |

## `periodic_expense_expense_splits` / `periodic_expense_contribution_splits` (nuevas, misma forma)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `periodic_expense_id` | `INTEGER NOT NULL REFERENCES periodic_expenses(id)` | |
| `member_id` | `INTEGER NOT NULL` | |
| `percentage` | `REAL NOT NULL` | |
| `amount` | `REAL NOT NULL` | |

Repartos predefinidos — se copian tal cual a `expense_splits`/`contribution_splits` del ticket
generado (mismas tablas ya existentes desde `specs/018`, con `ticket_id` en vez de
`periodic_expense_id`).
