# Implementation Plan: Gastos periódicos a través del agente remoto

**Branch**: `023-agent-periodic-expenses` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

CRUD de gastos periódicos por el despacho RPC + una tarea en segundo plano que corre cada hora
dentro del propio proceso del agente, independiente de la conexión WebSocket con el control plane.

## Technical Context

**Storage**: `V8__periodic_expenses.sql` — `periodic_expenses` + `periodic_expense_expense_splits`
+ `periodic_expense_contribution_splits` (misma forma que los repartos de ticket, con
`periodic_expense_id` en vez de `ticket_id`).

**Concurrencia**: la tarea de generación abre su **propia** conexión SQLite al mismo fichero
(`storage::open`, ya en modo WAL — múltiples conexiones al mismo fichero son seguras) en vez de
compartir la conexión de la tarea de red — evita compartir un `rusqlite::Connection` (no
`Sync`) entre tareas `tokio::spawn`, sin necesitar un `Mutex` ni cambiar la forma de `main.rs`
para el resto de rutas.

**Testing**: `cargo test` (dominio + generación, con reloj inyectado para "hoy") + test `dispatch()`
de extremo a extremo para el CRUD.

## Constitution Check

Sin violaciones — mismo análisis que rondas anteriores. La tarea en segundo plano es un `tokio::spawn`
dentro del mismo proceso (Principio V: sigue siendo un único binario, ninguna dependencia nueva).

## Project Structure

```text
agent/
├── migrations/V8__periodic_expenses.sql
├── src/domain/periodic_expenses.rs   # nuevo: CRUD + generate_due_expenses(conn, today, registered_by_member_id)
├── src/rpc/dispatch.rs               # + rutas /api/periodicexpenses*
└── src/main.rs                       # + tokio::spawn de la tarea horaria (abre su propia Connection)
```
