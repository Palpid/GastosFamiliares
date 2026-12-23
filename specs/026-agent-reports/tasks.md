# Tasks: Informes y exportación CSV a través del agente remoto

## Phase 1: Foundational
- [x] T001 Crear `agent/src/domain/reports.rs` con DTOs `camelCase` (R1: filas ordenadas)

## Phase 2: US1 - Consultar informes (P1)
- [x] T002 [US1] `default_date_range` (FR-002), tests
- [x] T003 [US1] Los 5 constructores de informe (`aportacion_vs_gasto`, `evolucion_temporal` con
  `groupBy`, `top_productos`, `top_categorias`, `consumo_articulo` con `articleId`), tests
- [x] T004 [US1] `get_report(type, filter)` despacha por tipo, tests
- [x] T005 [US1] Despachar `GET /api/reports/{type}` en `dispatch.rs`, con test `dispatch()` camelCase

## Phase 3: US2 - Exportar CSV (P2)
- [x] T006 [US2] `export_csv` — BOM, cabecera en orden, escapado de comas/comillas/saltos de línea
  (FR-003), vacío válido sin datos (FR-004), tests
- [x] T007 [US2] Despachar `GET /api/reports/{type}/export` en `dispatch.rs`

## Phase 4: Polish
- [x] T008 `cargo test`/`clippy`/`fmt` limpios
- [x] T009 `dotnet test` — no regresión
- [x] T010 Validación en vivo con agente real

---

## Estado final (2026-08-25): T001–T010 completadas

- `cargo test`: 155/155 (8 nuevos), `clippy`/`fmt` limpios.
- Bug real encontrado y corregido durante los propios tests (antes de la validación en vivo): los
  importes en CSV salían como "50.0" en vez de "50" (serde_json clasifica todo `f64` como número
  en coma flotante) — el backend .NET usa `decimal`, que no arrastra ceros decimales sobrantes.
  Corregido con formateo explícito que imita el comportamiento de `decimal.ToString()`.
- Validación en vivo: 5/5 comprobaciones (rango por defecto FR-002, informe con datos reales,
  exportación con BOM+filas FR-003, exportación vacía válida FR-004).
- `dotnet test`: 640/640 en verde.
