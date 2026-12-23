# Implementation Plan: Conciliación bancaria explícita

**Branch**: `038-bank-reconciliation` | **Date**: 2026-08-30 | **Spec**: [spec.md](./spec.md)

## Summary

Nueva tabla `bank_reconciliations` (movimiento↔ticket, origen automático/manual + confianza)
que se convierte en el modelo canónico de conciliación — tanto el flujo nuevo (vincular a un
ticket existente, FR-001) como el flujo clásico ya existente (confirmar un movimiento crea un
ticket nuevo, `confirm_one` en `bank_import.rs`) insertan una fila aquí, así que toda
conciliación (nueva o clásica) es auditable de forma uniforme (US3). `tickets.bank_statement_
record_id` se mantiene como puntero denormalizado 1:1 (ya usado por consultas/tests
existentes) y se actualiza en la misma transacción que `bank_reconciliations`. Sugerencias
automáticas (US2, FR-004/FR-005) son una consulta de solo lectura, sin persistir nada hasta que
el usuario confirma explícitamente (Assumptions: no hay conciliación automática silenciosa).
Vincular a un gasto periódico existente (US4, FR-012–FR-015) genera el ticket de la ocurrencia
vigente reutilizando la lógica ya existente de `generate_one`, lo concilia en el mismo paso, y
avanza `next_date` — así la generación automática diaria (`generate_due_expenses`) nunca produce
un duplicado para esa ocurrencia.

## Technical Context

**Storage**: `V12__bank_reconciliation.sql` — tabla `bank_reconciliations` (`bank_statement_
record_id` UNIQUE, `ticket_id` UNIQUE — ambas UNIQUE codifican directamente el 1:1 en ambos
sentidos de FR-003) + nuevo valor de estado `'Reconciled'` para `bank_statement_records.status`
(distingue "vinculado a ticket existente" de `'Imported'` = "ticket nuevo creado", sin romper
los estados actuales — Key Entities de spec.md). Ninguna migración de datos: la tabla nace
vacía (Assumptions de spec.md).

**Vínculo a `PeriodicExpense` (Historia 4, FR-012–FR-015)**: reincorporado a `spec.md` el
2026-08-30 tras planificación inicial (se había omitido en la primera redacción). `generate_one`
(`periodic_expenses.rs`) es privada y usa siempre `expense.next_date`/`expense.amount` — se
extrae de ahí un helper compartido parametrizado por fecha/importe/`entry_method`/
`bank_statement_record_id` (R6 de research.md), reutilizado tanto por la generación diaria
existente (fecha/importe del propio gasto periódico) como por el vínculo manual nuevo
(fecha/importe del movimiento bancario). Después de crear el ticket se llama a
`advance_next_date` y se inserta la misma fila en `bank_reconciliations` que el resto de esta
spec — sin modelo de datos nuevo, tal como pide FR-010 para los tickets ya generados.

**Transporte**: mismo despacho RPC genérico ya usado por `/api/bank-imports/*`
(`specs/024-agent-bank-import`) — nuevas rutas bajo el mismo prefijo más una ruta corta bajo
`/api/tickets/{id}` para US1 Escenario 2 (FR-011).

**Testing**: `cargo test` (dominio: unicidad 1:1, umbral del 10% de FR-009, ventana ±3 días y
orden de FR-004/FR-005 y FR-015, deshacer FR-008, generación+avance de `next_date` al vincular a
gasto periódico FR-013, rechazo de FR-014) + test `dispatch()` de extremo a extremo, mismo patrón
que `bank_import.rs`.

## Constitution Check

Sin violaciones. Extiende contratos existentes (tabla nueva puramente aditiva, nuevo valor de
`status`, campo nuevo opcional en `TicketResponse`) en vez de romperlos — Principio VII. No
introduce dependencias nuevas. Reutiliza el mismo módulo de dominio/despacho RPC que
`specs/024-agent-bank-import`, mismo criterio que esa ronda.

## Project Structure

```text
agent/
├── migrations/V12__bank_reconciliation.sql
├── src/domain/
│   ├── bank_reconciliation.rs   # nuevo: link ticket/periodic-expense, suggest, unlink, lectura por ticket
│   ├── bank_import.rs           # confirm_one inserta también una fila en bank_reconciliations (Manual)
│   ├── periodic_expenses.rs     # generate_one refactorizada: helper compartido reutilizado por link-a-gasto-periódico (US4)
│   └── tickets.rs               # TicketResponse gana bank_statement_record_id (FR-011)
└── src/rpc/dispatch.rs          # + rutas bajo /api/bank-imports/* y /api/tickets/{id}/reconciliation
```

## Complexity Tracking

Sin violaciones que justificar.
