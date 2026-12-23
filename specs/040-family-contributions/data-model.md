# Data Model: Entidad familiar — aportaciones y atribución del gasto

## `bank_accounts` (existente, V9) — columna nueva

| Columna | Tipo | Notas |
|---|---|---|
| `is_family_account` | INTEGER NOT NULL DEFAULT `0` | atributo explícito (FR-007, R3) — no inferido de `bank_account_members` |

## `family_contributions` (nueva)

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK | |
| `member_id` | INTEGER NOT NULL, `REFERENCES members(id)` | quien aporta |
| `amount` | REAL NOT NULL | puede ser negativo (reintegro, FR-018) |
| `contribution_date` | TEXT NOT NULL | fecha real del movimiento (transferencia, pago, o devolución) |
| `source_type` | TEXT NOT NULL | `'Transfer' \| 'DirectPayment' \| 'Reintegro'` |
| `source_ref_type` | TEXT NULL | `'InternalTransfer' \| 'Ticket'` — opcional, solo si hay un registro bancario/ticket de origen |
| `source_ref_id` | INTEGER NULL | id del `internal_transfers` (specs/039) o `tickets` de origen, según `source_ref_type` |
| `status` | TEXT NOT NULL DEFAULT `'Confirmed'` | `'Proposed' \| 'Confirmed'` — solo `Proposed` cuando `source_type = 'DirectPayment'` (FR-008, R4); una transferencia registrada explícitamente o un reintegro nacen ya `Confirmed` |
| `created_at` | TEXT NOT NULL DEFAULT `CURRENT_TIMESTAMP` | |

Solo las filas `Confirmed` cuentan en el informe de aportaciones (FR-002).

## `ticket_line_attributions` (nueva)

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK | |
| `ticket_line_id` | INTEGER NOT NULL, `REFERENCES ticket_lines(id)` | |
| `member_id` | INTEGER NOT NULL, `REFERENCES members(id)` | |
| `proportion` | REAL NOT NULL DEFAULT `1.0` | parte de la línea atribuida a este miembro (0-1); varias filas por línea si se atribuye a varios miembros (FR-013, partes iguales si no se indica otra proporción) |

`UNIQUE(ticket_line_id, member_id)` — un miembro aparece como mucho una vez por línea.

## Fórmulas de lectura (informe nuevo, US1)

- **Aportación de un miembro en un periodo** (FR-002): `SUM(family_contributions.amount) WHERE
  member_id = ? AND status = 'Confirmed' AND contribution_date BETWEEN ? AND ?` (incluye
  reintegros negativos, R5).
- **% de aportación**: aportación del miembro / suma de aportaciones de todos los miembros del
  periodo.
- **Participación en ingresos** (FR-003): `SUM(contribution_splits.amount) WHERE member_id = ?
  AND ticket.type = 'Ingreso' AND ticket.ticket_date BETWEEN ? AND ?` — reutiliza el mecanismo
  existente de ingresos (sin cambios), simplemente sin contarlo como aportación salvo que además
  exista una fila `family_contributions` que lo reconozca como tal (FR-010).
- **Gasto atribuido de un miembro en un periodo** (FR-004): para cada ticket de gasto del
  periodo — suma de `ticket_line_attributions` donde ese miembro está atribuido (por su
  `proportion` sobre el `line_total` de esa línea) **más** su porcentaje de `expense_splits`
  aplicado sobre `ticket.total − SUM(line_total de líneas con alguna atribución)` (R6 — el
  reparto general nunca se aplica sobre el total completo si hay líneas atribuidas).
- **% de gasto atribuido**: gasto atribuido del miembro / suma de gasto atribuido de todos los
  miembros del periodo.
- **Sin campo de balance/saldo** (FR-006) — el informe nunca calcula ni expone
  `aportación − gasto`.

## Relaciones

```text
members ──1:N── family_contributions (source_ref → internal_transfers | tickets, opcional)

bank_accounts (is_family_account) ──── (destino de las transferencias que generan family_contributions)

ticket_lines ──1:N── ticket_line_attributions ──N:1── members
    │
    └── sin atribución individual → sigue el reparto general de expense_splits (sin cambio)
```
