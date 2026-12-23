# Data Model: Conciliación bancaria explícita

## `bank_reconciliations` (nueva — `V12__bank_reconciliation.sql`)

| Columna | Tipo | Notas |
|---|---|---|
| `id` | INTEGER PK AUTOINCREMENT | |
| `bank_statement_record_id` | INTEGER NOT NULL UNIQUE | `REFERENCES bank_statement_records(id)` — un movimiento concilia como mucho un ticket (parte del FR-003) |
| `ticket_id` | INTEGER NOT NULL UNIQUE | `REFERENCES tickets(id)` — un ticket concilia como mucho contra un movimiento (FR-003) |
| `match_type` | TEXT NOT NULL | `'Automatic' \| 'Manual'` (FR-006) |
| `match_confidence` | REAL | solo relevante si `match_type = 'Automatic'` (Key Entities); `NULL` en manual |
| `created_at` | TEXT NOT NULL DEFAULT `CURRENT_TIMESTAMP` | |

Ambas columnas `UNIQUE` son la aplicación real de FR-003 — un `INSERT` que violaría cualquiera
de las dos falla con una restricción SQLite, mapeada a `DomainError::Conflict` con el mensaje
explícito que pide FR-003.

## `bank_statement_records` (existente, `V9`) — nuevo valor de `status`

- `'Reconciled'`: el movimiento quedó vinculado a un ticket ya existente (US1). Se añade a los
  ya existentes (`Pending`, `Parsing` a nivel de import, `Imported`, `Rejected`, `Duplicate`) sin
  eliminarlos — el flujo clásico (ticket nuevo) sigue terminando en `'Imported'`.
- Al deshacer (FR-008), el registro vuelve a `'Pending'`.

## `tickets` (existente, `V9`) — sin cambio de esquema

`bank_statement_record_id` (ya existente desde V9) se sigue usando como puntero 1:1 al
movimiento vinculado, actualizado en la misma transacción que la fila de `bank_reconciliations`
correspondiente (`NULL` de nuevo al deshacer). `TicketResponse` (DTO, no esquema) gana el campo
`bankStatementRecordId: number | null` para que FR-011 sea visible sin una consulta aparte.

## Relaciones

```text
bank_statement_records (1) ── (0..1) bank_reconciliations (0..1) ── (1) tickets
                                     │
                                     ├─ match_type: Automatic | Manual
                                     └─ match_confidence: sólo si Automatic
```

## Vínculo a `PeriodicExpense` (US4) — sin tabla nueva

No hay entidad "ocurrencia" separada: `periodic_expenses.next_date` (existente, V8) identifica en
todo momento cuál es la ocurrencia vigente. Vincular un movimiento a un gasto periódico:

1. Comprueba que `next_date` no se movió desde que se calculó la sugerencia/se abrió el formulario
   (si ya se generó un ticket por la vía diaria mientras tanto, `next_date` ya avanzó) — si avanzó,
   `DomainError::Conflict` (FR-014).
2. Crea el ticket con la fecha/importe del movimiento y los splits del gasto periódico (mismo
   helper que usa la generación diaria, `entry_method = 'BankStatement'`, `bank_statement_record_
   id` puesto directamente igual que en `confirm_one` — R6 de research.md).
3. Llama a `advance_next_date` (existente, V8/`specs/023`) para que la generación diaria no
   vuelva a crear un ticket para esta misma ocurrencia (FR-013).
4. Inserta la fila en `bank_reconciliations` igual que cualquier otro vínculo (mismo `match_type`/
   `match_confidence` que el resto de esta spec).

## Reglas de validación (derivadas de los FR)

- **FR-003**: `INSERT` en `bank_reconciliations` falla si `bank_statement_record_id` o
  `ticket_id` ya tienen una fila — `DomainError::Conflict("El ticket ya está conciliado contra
  otro movimiento" | "El movimiento ya está conciliado")`.
- **FR-009**: antes de confirmar una conciliación manual (o al presentar la sugerencia), si
  `|ticket.total - |record.amount|| / |record.amount| > 0.10` la respuesta incluye
  `amountMismatchWarning: true` — no bloquea el `INSERT`.
- **FR-004/FR-005**: candidatos = tickets sin fila en `bank_reconciliations`, con
  `ABS(ticket.total - ABS(record.amount)) < 0.01` y ventana de fecha ±3 días, ordenados por
  cercanía de importe y luego de fecha.
- **FR-008**: deshacer = `DELETE FROM bank_reconciliations WHERE ...` + `tickets.bank_statement_
  record_id = NULL` + `bank_statement_records.status = 'Pending'`, todo en una transacción.
- **FR-013/FR-014**: generar ticket + avanzar `next_date` + conciliar es una única transacción;
  si `next_date` ya avanzó respecto al valor esperado, se aborta con `Conflict` sin crear nada.
- **FR-015**: candidatos de gasto periódico = mismos criterios de importe/fecha que FR-004,
  pero sobre `periodic_expenses.next_date`/`amount` en vez de `tickets.ticket_date`/`total`, y
  solo `is_active = 1`.
