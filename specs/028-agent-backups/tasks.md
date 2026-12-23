# Tasks: Copias de seguridad en el agente remoto

## Phase 1: Foundational
- [x] T001 Crear `agent/src/domain/backups.rs` con DTOs `camelCase`

## Phase 2: US1 - Disparar y listar (P1)
- [x] T002 [US1] `create_backup` (`VACUUM INTO`, R1), tests
- [x] T003 [US1] `list_backups` (orden descendente, tamaño), tests
- [x] T004 [US1] Despachar `GET /api/backups`, `POST /api/backups/trigger` en `dispatch.rs`, con
  test `dispatch()` camelCase

## Phase 3: US2 - Restaurar (P1)
- [x] T005 [US2] `restore_backup` — rechaza recorrido de rutas (FR-010) y fichero inexistente, tests
- [x] T006 [US2] Despachar `POST /api/backups/{filename}/restore` en `dispatch.rs`

## Phase 4: US3 - Retención, ajustes, programación (P2)
- [x] T007 [US3] `get_settings`/`update_settings` (reutiliza `domain::settings`, valida
  `telegramChannelId` FR-008), `get_status` (R2), tests
- [x] T008 [US3] `apply_retention` (FR-005, borra copias más antiguas que `RetentionDays`), tests
- [x] T009 [US3] Despachar `GET/PUT /api/backups/settings`, `GET /api/backups/status` en `dispatch.rs`
- [x] T010 [US3] `run_daily_loop` (FR-006, R3: 3:00 diaria, respeta `Backup:Enabled`, conexión
  propia como `specs/023`), lanzada desde `main.rs`

## Phase 5: Polish
- [x] T011 `cargo test`/`clippy`/`fmt` limpios
- [x] T012 `dotnet test` — no regresión
- [x] T013 Validación en vivo con agente real (quickstart.md)
