# Implementation Plan: Conciliación bancaria avanzada

**Branch**: `039-advanced-bank-reconciliation` | **Date**: 2026-08-31 | **Spec**: [spec.md](./spec.md)

## Summary

Generaliza `specs/038-bank-reconciliation` (conciliación 1:1 movimiento↔ticket) para cubrir los
tres casos que 038 dejó fuera a propósito: tarjetas de crédito (cuenta con saldo pendiente +
liquidaciones), transferencias internas entre cuentas propias, y conciliación N:M/parcial con
explicabilidad. Se hace **sin tocar** `bank_reconciliations` de 038 (sigue siendo el camino
rápido para el caso 1:1, que sigue funcionando exactamente igual) — todo lo nuevo vive en tablas
adicionales que 038 no conocía, y la vista de "estado de conciliación" de un elemento combina
ambos orígenes en lectura.

## Technical Context

**Storage**: `V13__advanced_bank_reconciliation.sql`, puramente aditiva:

- `bank_accounts` gana `account_type` (`'Checking' | 'CreditCard'`, default `'Checking'` —
  compatible con todas las cuentas existentes) y `bank_statement_records` gana `movement_type`
  (`'Expense' | 'Income' | 'Refund' | 'Transfer'`, default `'Expense'`, FR-017) y
  `lifecycle_status` (`'Provisional' | 'Confirmed' | 'Cancelled' | 'Superseded'`, default
  `'Confirmed'` — compatible con todo lo ya importado, FR-018) + `superseded_by_record_id`
  nullable (FR-019).
- `tickets` gana `payment_account_id` nullable (FK a `bank_accounts`) — permite marcar con qué
  cuenta/tarjeta se pagó un ticket **sin** que exista un movimiento bancario importado para esa
  compra (modo B de FR-003, cuando solo hay cargo agregado de la liquidación).
- `internal_transfers` (nueva): un par de movimientos (salida + entrada) marcados como la misma
  transferencia — FR-007/FR-008.
- `reconciliation_groups` + `reconciliation_group_items` (nuevas): generalización N:M de la
  conciliación — un grupo (`match_type`, `match_confidence`, `match_reason` para FR-015,
  `total_difference` para FR-012) con N ítems (`BankStatementRecord` o `Ticket`, cada uno con su
  `amount_applied`) — cubre US3 completa sin tocar `bank_reconciliations` de 038.
- `credit_card_settlements` + `credit_card_settlement_items` (nuevas): una liquidación de tarjeta
  (vinculada al movimiento bancario que la representa) con N ítems liquidados (compras, como
  `BankStatementRecord` del extracto de tarjeta —modo A— o como `Ticket` vía
  `payment_account_id` —modo B—), cada uno marcado como saldado en un único settlement.

**Saldo pendiente de una cuenta de tarjeta de crédito** (lectura, no columna almacenada, mismo
espíritu que `get_balance` de `specs/024`): suma de los importes de compras (tickets con
`payment_account_id` = esa cuenta, o registros del extracto de tarjeta si existe) que no
aparecen todavía en ningún `credit_card_settlement_items`.

**Transporte**: mismo despacho RPC genérico. Nuevas rutas bajo `/api/bank-accounts/{id}/
credit-card*`, `/api/internal-transfers*`, `/api/reconciliation-groups*`.

**Testing**: `cargo test` (dominio: saldo pendiente con/sin liquidación parcial, exclusión de
transferencias de los totales, conciliación N:M con diferencia FR-012, discrepancia de FR-019
sin ajuste automático) + test `dispatch()` de extremo a extremo por historia de usuario.

## Constitution Check

Sin violaciones. Todo el esquema es aditivo (columnas nuevas con default compatible, tablas
nuevas) — ninguna tabla ni columna existente de `specs/024`/`specs/038` cambia de forma ni de
comportamiento. Reutiliza el mismo despacho RPC genérico y el mismo patrón de dominio
(`agent/src/domain/*.rs` + `dispatch.rs`) que el resto del agente Rust.

## Project Structure

```text
agent/
├── migrations/V13__advanced_bank_reconciliation.sql
├── src/domain/
│   ├── banks.rs                    # + account_type, saldo pendiente de tarjeta
│   ├── bank_import.rs              # + movement_type/lifecycle_status en BankStatementRecordResponse
│   ├── internal_transfers.rs       # nuevo: marcar/deshacer transferencia FR-007/FR-008
│   ├── reconciliation_groups.rs    # nuevo: conciliación N:M + explicabilidad (US3, US4)
│   ├── credit_card_settlements.rs  # nuevo: liquidaciones de tarjeta (US1)
│   └── tickets.rs                  # + payment_account_id
└── src/rpc/dispatch.rs             # + rutas de las 3 tablas nuevas
```

## Complexity Tracking

Sin violaciones que justificar. Nota de alcance: 6 tablas nuevas/columnas es más superficie que
rondas anteriores, pero refleja la complejidad real del dominio (tarjeta de crédito +
transferencias + N:M son tres problemas distintos, no uno) — el propio documento de evolución que
originó esta spec ya los agrupaba como "Fase 1" completa, no como incrementos separables sin
perder coherencia entre sí (una liquidación de tarjeta es, en esencia, un caso particular de
conciliación N:M aplicado a un tipo de cuenta concreto).
