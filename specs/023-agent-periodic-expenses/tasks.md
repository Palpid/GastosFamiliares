# Tasks: Gastos periódicos a través del agente remoto

## Phase 1: Setup
- [x] T001 Crear `agent/migrations/V8__periodic_expenses.sql` (3 tablas) y registrarla

## Phase 2: Foundational
- [x] T002 Crear `agent/src/domain/periodic_expenses.rs` con DTOs `camelCase`

## Phase 3: US1 - CRUD (P1)
- [x] T003 [US1] `domain::periodic_expenses::{list,get,create,update,delete}`, tests
- [x] T004 [US1] Despachar `/api/periodicexpenses*` en `dispatch.rs`, con test `dispatch()` camelCase

## Phase 4: US2 - Generación automática (P1)
- [x] T005 [US2] `domain::periodic_expenses::advance_next_date` (R2, `time::Date`), tests por
  periodicidad
- [x] T006 [US2] `domain::periodic_expenses::generate_due_expenses(conn, today, registered_by_member_id)`
  — vencidos (FR-002), copia repartos (FR-003/FR-007), fallo no bloquea el resto ni avanza la
  fecha (FR-005/FR-006), tests
- [x] T007 [US2] `agent/src/main.rs`: `tokio::spawn` de la tarea horaria con conexión propia (R1)

## Phase 5: Polish
- [x] T008 `cargo test`/`clippy`/`fmt` limpios
- [x] T009 `dotnet test` — no regresión
- [x] T010 Validación en vivo del CRUD (quickstart.md pasos 1, 3, 4)

---

## Estado final (2026-08-25): T001–T010 completadas

- `cargo test`: 112/112 (17 nuevos), `clippy`/`fmt` limpios — incluye la lógica de fechas
  (`advance_next_date` con clamp de día en meses cortos) y el ciclo de generación completo
  (FR-002/003/005/006/007) con transacción atómica por gasto (un fallo deshace el ticket y no
  avanza `nextDate`, verificado con un caso de periodicidad inválida insertado directamente en BD).
- Validación en vivo (CRUD): 7/7 comprobaciones, incluida la validación de periodicidad en la
  frontera de la API (`create`/`update` rechazan valores desconocidos con 400, coherente con
  `Enum.Parse` del backend .NET — no solo la generación es robusta, la creación tampoco admite
  basura).
- `dotnet test`: 640/640 en verde.
- La tarea horaria en segundo plano (`tokio::spawn` en `main.rs`, conexión SQLite propia) se
  verificó en vivo solo por ausencia de fallo/pánico al arrancar (un ciclo real de una hora no es
  practicable en una sesión de validación manual) — su lógica está cubierta end-to-end por los
  tests unitarios de `generate_due_expenses` con "hoy" inyectado (research.md R2).
- Sin bugs nuevos.
