# Implementation Plan: Gestión de miembros a través del agente remoto

**Branch**: `019-agent-member-management` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Extender la tabla `members` del agente (ya existente desde `specs/017` T008) con los campos de
`specs/012-member-management` y añadir el CRUD completo por el despacho RPC genérico, reutilizando
el patrón consolidado en `specs/018-agent-ticket-lifecycle` (puerto de dominio + rutas con `{id}` +
`require_session`).

## Technical Context

**Language/Version**: Rust (sin cambios sobre `agent/Cargo.toml`)

**Storage**: SQLite — migración aditiva `V4__members_full.sql` (`ALTER TABLE members ADD COLUMN`)

**Testing**: `cargo test` (unit) + un test de `dispatch()` de extremo a extremo por cada struct
JSON nuevo (lección de `specs/018`: los tests de dominio puro no detectan bugs de
(de)serialización — ver su "Estado final")

**Constraints**: no modifica columnas ya usadas por `agent/src/auth/login.rs`
(`id`/`username`/`password_hash`/`role`/`is_active`) — solo añade columnas nuevas

## Constitution Check

Mismo análisis que `specs/018-agent-ticket-lifecycle/plan.md`: Principio V ya excepcionado para
esta arquitectura; migración aditiva por analogía al Principio II; Principio VII cumplido (cero
cambios en .NET/frontend salvo, si se decide, cablear `members.*` de `client.ts` igual que se hizo
con `tickets.*` — ver Addendum de tasks.md). Sin violaciones.

## Project Structure

```text
agent/
├── migrations/V4__members_full.sql       # nueva — extiende members (name, type, telegram_id, permissions, monthly_income)
├── src/domain/members.rs                  # nuevo — puerto de dominio (list/get/create/update/set_password/delete)
└── src/rpc/dispatch.rs                    # se extiende con las rutas /api/members*
```

**Structure Decision**: mismo patrón que `agent/src/domain/tickets.rs` — módulo de dominio nuevo,
dispatch extendido, sin tocar `worker/`.
