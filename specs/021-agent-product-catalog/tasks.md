# Tasks: Catálogo de productos a través del agente remoto

## Phase 1: Setup
- [x] T001 Crear `agent/migrations/V6__product_catalog.sql` (`categories` + extiende
  `generic_articles`) y registrarla

## Phase 2: Foundational
- [x] T002 Crear `agent/src/domain/catalog.rs` con DTOs `camelCase`

## Phase 3: US1 - Categorías y artículos genéricos (P1)
- [x] T003 [US1] `domain::catalog::{list,get,create,update}_category`, tests
- [x] T004 [US1] `domain::catalog::create_generic_article` — rechaza nombre duplicado (R2, `Conflict`),
  origen no reconocido → `Manual` (R3), tests
- [x] T005 [US1] `domain::catalog::{list,get,update}_generic_article` (incluye `equivalenceCount`), tests
- [x] T006 [US1] Despachar `/api/categories*`, `/api/genericarticles*` en `dispatch.rs`, con test
  `dispatch()` camelCase por operación de escritura

## Phase 4: US2 - Equivalencias (P2)
- [x] T007 [US2] `domain::catalog::{list_equivalences,create_equivalence,delete_equivalence}`, tests
- [x] T008 [US2] Despachar `/api/articleequivalences*` en `dispatch.rs`

## Phase 5: Polish
- [x] T009 `cargo test`/`clippy`/`fmt` limpios
- [x] T010 `dotnet test` — no regresión
- [x] T011 Validación en vivo con agente real

---

## Estado final (2026-08-25): T001–T011 completadas

- `cargo test`: 90/90 (13 nuevos), `clippy`/`fmt` limpios.
- Validación en vivo: 12/12 comprobaciones.
- `dotnet test`: 124/125 en WebApi.Tests (1 fallo distinto al de rondas anteriores,
  `LocationsControllerTests.GetByProviderId_ReturnsOnlyLocationsForProvider`, InternalServerError) —
  3ª ronda consecutiva con un fallo distinto en el mismo proyecto de tests sin ningún cambio de
  `.cs` de por medio (confirmado por `git diff`), lo que apunta a contención/aislamiento entre
  tests de ese proyecto (probablemente SQLite compartida entre tests en paralelo), no a una
  regresión real causada por estos ports. Resto de proyectos (Domain/Application/Infrastructure):
  todos en verde.
- Sin bugs nuevos en el código del agente.
