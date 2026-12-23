# Implementation Plan: Informes oficiales y filtros comunes

**Branch**: `041-common-report-filters` | **Date**: 2026-09-01 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/041-common-report-filters/spec.md`

## Summary

Generaliza el filtro mínimo actual de `specs/026` (periodo + artículo) a un filtro común de 15
dimensiones aplicable a cualquier informe (US1); añade el informe de ingresos/gastos/ahorro con
comparación periodo anterior e interanual, excluyendo por construcción transferencias internas y
liquidaciones de tarjeta (US2); amplía los informes de categoría/artículo/proveedor ya existentes
con evolución temporal y comparación de precio entre establecimientos (US3); y añade una vista de
solo lectura de gastos recurrentes detectados por periodicidad, nunca aplicada automáticamente
(US4). Todo dentro de `agent/src/domain/reports.rs` + `frontend/src/reports/`, sin tablas nuevas.

## Technical Context

**Language/Version**: Rust (agente), TypeScript/React 19 (frontend)

**Primary Dependencies**: `rusqlite` — sin dependencias nuevas; reutiliza `ChartSeries`/`ReportRow`
ya existentes

**Storage**: SQLite local del agente — sin migración nueva, todo sobre columnas/tablas ya
existentes (ver data-model.md)

**Testing**: `cargo test` (agente), `npm run build`/`lint` (frontend) — mismo patrón que specs
anteriores

**Target Platform**: agente Windows (única plataforma de build activa)

**Project Type**: extensión de `domain::reports` y `frontend/src/reports` ya existentes — ningún
componente nuevo

**Performance Goals**: sin requisitos específicos — mismo volumen de datos (uso familiar) que el
resto del sistema de informes

**Constraints**: FR-005 exige que un filtro no aplicable a un informe se descarte sin error —
cada función de informe debe ignorar los campos de `ReportFilter` que no use, nunca fallar por
recibirlos

**Scale/Scope**: 4 tipos de informe nuevos + ampliación del filtro de los 5 existentes + 1 vista
de recurrentes; sin límite de escala distinto del ya asumido por el resto del sistema

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Código del agente Rust/frontend — Principios I y IV no rigen todavía (transición arquitectónica).
Del resto:

- **Principio II (acceso a datos explícito, sin ORM)**: cumple — SQL explícito en `reports.rs`,
  mismo patrón ya usado; sin migración nueva.
- **Principio VII (cambio mínimo, extender contratos)**: cumple — se extiende `ReportFilter` y el
  despacho genérico de `/api/reports` ya existente (specs/026), en vez de crear un sistema de
  informes paralelo. La única ruta nueva de verdad es `GET /api/recurring-expenses` (US4, sin
  equivalente posible dentro del despacho genérico de informes por periodo).

**Resultado**: PASS, sin excepciones nuevas.

## Project Structure

### Documentation (this feature)

```text
specs/041-common-report-filters/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── rpc-operations.md
└── tasks.md
```

### Source Code (repository root)

```text
agent/src/
├── domain/
│   ├── reports.rs                 # ReportFilter ampliado, 4 tipos de informe nuevos
│   └── recurring_expenses.rs      # NUEVO: detección de recurrentes (US4)
└── rpc/dispatch.rs                # GET /api/recurring-expenses (US4)

frontend/src/reports/
├── ReportLayout.tsx               # barra de filtros común (US1)
├── IngresosGastosAhorroReport.tsx # NUEVO (US2)
├── EvolucionCategoriaReport.tsx   # NUEVO (US3)
├── ComparacionPrecioReport.tsx    # NUEVO (US3)
├── InformeProveedorReport.tsx     # NUEVO (US3)
└── RecurringExpensesView.tsx      # NUEVO (US4)

mcp-gateway/bin/mcp-server/src/tools.rs  # gastos_list_recurring_expenses (US4)
```

**Structure Decision**: extiende `domain::reports` y `frontend/src/reports` ya existentes; un
único módulo de dominio nuevo (`recurring_expenses.rs`, mismo patrón `DomainError`/`pub fn` puro
ya usado en specs anteriores) y una única tool MCP nueva.

## Complexity Tracking

*Sin violaciones que justificar — Constitution Check en PASS.*
