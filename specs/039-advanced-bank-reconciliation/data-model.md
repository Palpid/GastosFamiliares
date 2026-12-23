# Data Model: Conciliación bancaria avanzada

## `bank_accounts` (existente, V9) — columna nueva

| Columna | Tipo | Notas |
|---|---|---|
| `account_type` | TEXT NOT NULL DEFAULT `'Checking'` | `'Checking' \| 'CreditCard'` (FR-001). Todas las cuentas existentes quedan `'Checking'` automáticamente. |

## `bank_statement_records` (existente, V9) — columnas nuevas

| Columna | Tipo | Notas |
|---|---|---|
| `movement_type` | TEXT NOT NULL DEFAULT `'Expense'` | `'Expense' \| 'Income' \| 'Refund' \| 'Transfer'` (FR-017) |
| `lifecycle_status` | TEXT NOT NULL DEFAULT `'Confirmed'` | `'Provisional' \| 'Confirmed' \| 'Cancelled' \| 'Superseded'` (FR-018) |
| `superseded_by_record_id` | INTEGER NULL | apunta al registro confirmado que sustituye a este provisional (FR-019) |

## `tickets` (existente, V9) — columna nueva

| Columna | Tipo | Notas |
|---|---|---|
| `payment_account_id` | INTEGER NULL, `REFERENCES bank_accounts(id)` | cuenta/tarjeta con la que se pagó, independiente de si existe un `bank_statement_record` para esa compra (modo B de FR-003) |

## `internal_transfers` (nueva)

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK | |
| `outgoing_record_id` | INTEGER NOT NULL UNIQUE, `REFERENCES bank_statement_records(id)` | movimiento de salida |
| `incoming_record_id` | INTEGER NOT NULL UNIQUE, `REFERENCES bank_statement_records(id)` | movimiento de entrada |
| `created_at` | TEXT NOT NULL DEFAULT `CURRENT_TIMESTAMP` | |

Ambas `UNIQUE`: un movimiento es como mucho una pata de una única transferencia (FR-007).

## `reconciliation_groups` (nueva) + `reconciliation_group_items` (nueva)

Generaliza la conciliación N:M (US3) sin tocar `bank_reconciliations` de `specs/038` (R1).

**`reconciliation_groups`**

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK | |
| `match_type` | TEXT NOT NULL | `'Automatic' \| 'Manual'` |
| `match_confidence` | REAL NULL | solo si `match_type = 'Automatic'` |
| `match_reason` | TEXT NULL | texto corto de qué coincidió (FR-015, R6) |
| `status` | TEXT NOT NULL DEFAULT `'Confirmed'` | `'Proposed' \| 'Confirmed' \| 'Excluded'` (FR-013) |
| `total_difference` | REAL NOT NULL DEFAULT `0` | diferencia entre la suma de ítems y el importe "ancla" (FR-012, también usado por R5 para discrepancias de FR-019) |
| `created_at` | TEXT NOT NULL DEFAULT `CURRENT_TIMESTAMP` | |

**`reconciliation_group_items`**

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK | |
| `group_id` | INTEGER NOT NULL, `REFERENCES reconciliation_groups(id)` | |
| `item_type` | TEXT NOT NULL | `'BankStatementRecord' \| 'Ticket'` |
| `item_id` | INTEGER NOT NULL | id de `bank_statement_records` o `tickets` según `item_type` |
| `amount_applied` | REAL NOT NULL | importe de ese ítem aplicado a la conciliación (FR-011) |

`UNIQUE(item_type, item_id)` — un movimiento o ticket pertenece como mucho a un grupo activo a la
vez (mismo espíritu 1:1-por-elemento que `bank_reconciliations`, generalizado a N elementos por
grupo).

## `credit_card_settlements` (nueva) + `credit_card_settlement_items` (nueva)

**`credit_card_settlements`**

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK | |
| `credit_card_account_id` | INTEGER NOT NULL, `REFERENCES bank_accounts(id)` | debe tener `account_type = 'CreditCard'` |
| `settlement_record_id` | INTEGER NOT NULL UNIQUE, `REFERENCES bank_statement_records(id)` | el cargo de la liquidación en la cuenta corriente vinculada |
| `amount` | REAL NOT NULL | importe liquidado |
| `is_partial` | INTEGER NOT NULL DEFAULT `0` | `true` si no cubre todo el saldo pendiente (FR-005) |
| `created_at` | TEXT NOT NULL DEFAULT `CURRENT_TIMESTAMP` | |

**`credit_card_settlement_items`**

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK | |
| `settlement_id` | INTEGER NOT NULL, `REFERENCES credit_card_settlements(id)` | |
| `item_type` | TEXT NOT NULL | `'BankStatementRecord'` (modo A, R2) \| `'Ticket'` (modo B, R2) |
| `item_id` | INTEGER NOT NULL | |
| `amount_applied` | REAL NOT NULL | |

`UNIQUE(item_type, item_id)` — una compra se liquida una sola vez (FR-004).

## Fórmulas de lectura

- **Saldo pendiente de una cuenta de tarjeta de crédito** (R3): suma de `total`/`amount` de todas
  las compras atribuidas a la cuenta (`tickets.payment_account_id = id`, o
  `bank_statement_records.bank_account_id = id` con `movement_type = 'Expense'`) cuyo `(item_type,
  item_id)` no aparece en ningún `credit_card_settlement_items`.
- **Estado de conciliación de un elemento** (FR-013/FR-014, unifica 038 y esta spec): sin
  conciliar si no aparece ni en `bank_reconciliations` (038) ni en `reconciliation_group_items` ni
  en `credit_card_settlement_items`; en caso contrario, el estado del grupo/liquidación
  correspondiente (o `'Reconciled'` directo si es un caso simple 1:1 de 038).
- **Ingresos/gastos totales** (FR-008, SC-002): excluyen todo movimiento presente en
  `internal_transfers` (como saliente o entrante) y todo movimiento que sea el
  `settlement_record_id` de una `credit_card_settlements` (FR-004 — el cargo de liquidación no es
  un gasto nuevo).

## Relaciones

```text
bank_accounts (account_type=CreditCard) ──1:N── credit_card_settlements ──1:N── credit_card_settlement_items ──(BankStatementRecord|Ticket)

bank_statement_records ──1:1 (par)── internal_transfers

reconciliation_groups ──1:N── reconciliation_group_items ──(BankStatementRecord|Ticket)

bank_statement_records.superseded_by_record_id ──0:1── bank_statement_records (self)
```
