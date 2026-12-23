# Tasks: Proveedores y ubicaciones a través del agente remoto

## Phase 1: Setup
- [x] T001 Crear `agent/migrations/V5__providers_locations.sql` (3 tablas) y registrarla

## Phase 2: Foundational
- [x] T002 Crear `agent/src/domain/providers.rs` con DTOs `camelCase`

## Phase 3: US1 - Catálogo (P1)
- [x] T003 [US1] `domain::providers::resolve_type` (catálogo abierto, `COLLATE NOCASE`, R1), test unitario
- [x] T004 [US1] `domain::providers::{list,get,create,update}` (proveedores), tests
- [x] T005 [US1] `domain::providers::{list_locations,get_location,create_location,update_location}`, tests
- [x] T006 [US1] Despachar `GET/POST /api/providers`, `GET/PUT /api/providers/{id}`,
  `GET/POST /api/locations`, `GET/PUT /api/locations/{id}` en `dispatch.rs`, con test `dispatch()`
  camelCase por operación de escritura

## Phase 4: US2 - Borrado protegido (P2)
- [x] T007 [US2] `domain::providers::delete_provider` — cuenta ubicaciones+tickets, `Conflict` si >0 (R2), tests
- [x] T008 [US2] `domain::providers::delete_location`
- [x] T009 [US2] Despachar `DELETE /api/providers/{id}`, `DELETE /api/locations/{id}`

## Phase 5: Polish
- [x] T010 `cargo test`/`clippy`/`fmt` limpios
- [x] T011 `dotnet test` — no regresión
- [x] T012 Validación en vivo con agente real

---

## Estado final (2026-08-25): T001–T012 completadas

- `cargo test`: 77/77 (12 nuevos), `clippy`/`fmt` limpios.
- Validación en vivo: 10/10 comprobaciones (catálogo abierto de tipos con reutilización
  insensible a mayúsculas, alta de ubicación vinculada, borrado bloqueado con dependientes FR-002,
  borrado exitoso tras eliminar dependientes, 404 en ambos recursos).
- `dotnet test`: 640/640 en verde.
- Sin bugs nuevos.
