# Tasks: Dashboard analítico a través del agente remoto

## Phase 1: Foundational
- [x] T001 Crear `agent/src/domain/dashboard.rs` con DTOs `camelCase`

## Phase 2: US1 - Resumen agregado (P1)
- [x] T002 [US1] `get_total_spent`, `get_pending_count`, `get_previous_period_total` (R2), tests
- [x] T003 [US1] `get_category_breakdown`, `get_member_splits` (FR-003 balance), tests
- [x] T004 [US1] `get_top_products`, `get_provider_breakdown`, `get_temporal_evolution`, tests
- [x] T005 [US1] `get_summary` (compone todo, FR-002 % solo si hay anterior != 0, SC-001 vacío
  válido), tests
- [x] T006 [US1] Despachar `GET /api/dashboard/summary` en `dispatch.rs`, con test `dispatch()`
  camelCase

## Phase 3: Polish
- [x] T007 `cargo test`/`clippy`/`fmt` limpios
- [x] T008 `dotnet test` — no regresión
- [x] T009 Validación en vivo con agente real

---

## Estado final (2026-08-25): T001–T009 completadas

- `cargo test`: 146/146 (7 nuevos), `clippy`/`fmt` limpios.
- Validación en vivo: 5/5 comprobaciones (rango vacío válido SC-001, rango con datos reales,
  changePercentage null sin periodo anterior FR-002).
- `dotnet test`: 640/640 en verde.
- Bug real encontrado y corregido ANTES de portar esta capacidad (durante el análisis de
  `bank_import.rs` para reutilizar el mismo patrón de nombre de miembro): `get_review` de
  `specs/024-agent-bank-import` leía `username` en vez de `name` para `ImportReviewMember` — con un
  test de regresión añadido (`review_usa_el_nombre_para_mostrar_no_el_username`), documentado en el
  commit de esta ronda por ser el hallazgo que lo motivó.
