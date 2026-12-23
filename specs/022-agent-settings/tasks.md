# Tasks: Ajustes generales a través del agente remoto

## Phase 1: Setup
- [x] T001 Crear `agent/migrations/V7__settings.sql` y registrarla

## Phase 2: Foundational
- [x] T002 Crear `agent/src/domain/settings.rs` con DTOs `camelCase`

## Phase 3: US1 - Consultar y editar (P1)
- [x] T003 [US1] `domain::settings::get_all`, test
- [x] T004 [US1] `domain::settings::set_many` (upsert, R1), tests
- [x] T005 [US1] Despachar `GET/PUT /api/settings` en `dispatch.rs`, con test `dispatch()` camelCase

## Phase 4: Polish
- [x] T006 `cargo test`/`clippy`/`fmt` limpios
- [x] T007 `dotnet test` — no regresión
- [x] T008 Validación en vivo con agente real

---

## Estado final (2026-08-25): T001–T008 completadas

- `cargo test`: 95/95 (5 nuevos), `clippy`/`fmt` limpios.
- Validación en vivo: 5/5 comprobaciones (GET inicial vacío, upsert crea, GET refleja, upsert
  actualiza sin duplicar).
- `dotnet test`: 640/640 en verde (sin fallos esta ronda).
- Sin bugs nuevos.
