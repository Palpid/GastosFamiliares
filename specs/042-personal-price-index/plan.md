# Implementation Plan: Evolución de precios e IPC personal

**Branch**: `042-personal-price-index` | **Date**: 2026-09-03 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/042-personal-price-index/spec.md`

## Summary

Distinguir evolución del gasto de evolución de precio: normalizar el precio unitario de cada
línea de compra a la unidad canónica de su familia (masa/volumen/longitud/recuento — ya implícita
en el vocabulario fijo de `ticket_lines.unit`, sin migración de catálogo), calcular un IPC
personal tipo Laspeyres con periodo base fijo (configurable vía `settings`), descomponer el
cambio de gasto entre dos periodos en efecto-precio/efecto-cantidad/efecto-hábitos, y comparar
precio normalizado entre establecimientos. Todo calculado bajo demanda (sin tablas nuevas), en un
módulo de dominio nuevo (`domain::price_index`) con rutas RPC propias — mismo patrón ya usado por
`domain::recurring_expenses` (specs/041).

## Technical Context

**Language/Version**: Rust 2021 (agent), TypeScript/React 19 (frontend) — mismo stack que
specs/017+ ya en curso.

**Primary Dependencies**: `rusqlite` (agent, ya en uso), `serde`/`serde_json`, `time` (fechas) —
ninguna dependencia nueva.

**Storage**: SQLite local del agente (`agent/scratch-data` en dev) — sin migraciones nuevas (ver
research.md Decisión 1 y data-model.md); el único estado persistido nuevo es 2 claves en la tabla
`settings` ya existente.

**Testing**: `cargo test` (agent, unitarios + `dispatch()` de extremo a extremo, mismo patrón que
specs/026/040/041), `npm run build`/`lint` (frontend).

**Target Platform**: agente local (Windows/Linux/macOS) + control plane autoalojado + navegador,
arquitectura ya vigente de specs/017/034 (excepción documentada del Principio V).

**Project Type**: web application (agent Rust + frontend React), extensión de la app ya existente.

**Performance Goals**: N/A explícito — mismo orden de magnitud que el resto de informes (una
familia, cientos/miles de tickets), sin requisito de tiempo real.

**Constraints**: cálculo bajo demanda sin estado derivado persistido (mismo patrón que
`domain::reports`/`domain::recurring_expenses`) — cualquier corrección retroactiva de un ticket
del periodo base se refleja automáticamente sin migración de datos derivados.

**Scale/Scope**: 4 historias de usuario (2×P1, 1×P2, 1×P3), 1 módulo de dominio nuevo, 5 rutas RPC
nuevas, 6 tools MCP nuevas, páginas frontend nuevas para evolución de precio / descomposición /
IPC / comparación de establecimientos.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Esta feature se implementa enteramente en el agente Rust (`agent/`) y el frontend React
(`frontend/`), la arquitectura de destino ya aprobada por `specs/017-remote-local-agent` y vigente
en producción desde specs/026-041 (constitución, sección "Transición arquitectónica en curso") —
los Principios I/IV (arquitectura hexagonal .NET de 4 capas, TDD xUnit/NSubstitute) no aplican
aquí por diseño explícito de esa sección; se sigue en su lugar el patrón ya establecido por los
módulos Rust existentes (`domain::reports`, `domain::recurring_expenses`, `domain::settings`):

- **Principio II (persistencia explícita, migraciones aditivas)**: ✅ sin migración nueva —
  research.md Decisión 1 evita la columna de "unidad canónica" reutilizando el vocabulario ya
  existente de `ticket_lines.unit`; el único estado nuevo son 2 claves en `settings`
  (mecanismo ya existente, sin `ALTER TABLE`).
- **Principio VI (config operativa en `settings`, sin redeploy)**: ✅ el periodo base del IPC
  vive en `settings` vía el `ISettingsProvider`-equivalente ya existente
  (`domain::settings::get_one`/`set_many`), no en un fichero de configuración.
- **Principio VII (cambio mínimo, extender no romper)**: ✅ `reports.rs::comparacion_precio_articulo`
  (specs/041) no se modifica (research.md Decisión 5); esta spec añade una función nueva en un
  módulo nuevo en vez de alterar un contrato ya enviado. Reutiliza `resolve_category_subtree_names`
  si hace falta resolver categorías, y el mismo patrón de rutas `parse_*_route`/`handle_*_route`
  de `rpc/dispatch.rs`.
- **Compatibilidad**: ✅ ninguna ruta/DTO existente cambia de forma; todo lo nuevo es aditivo
  (rutas nuevas bajo `/api/price-index/*`, tools MCP nuevas).
- **Calidad y tests**: ✅ mismo patrón que specs/038-041 — tests unitarios por función +
  `dispatch()` de extremo a extremo por historia de usuario; `cargo test`/`fmt`/`clippy` y
  `npm run build`/`lint` limpios antes de dar por terminada cada fase.

Sin violaciones — no hace falta rellenar Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/042-personal-price-index/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md         # Phase 1 output
├── quickstart.md         # Phase 1 output
├── contracts/
│   └── rpc-operations.md
└── tasks.md              # Phase 2 output (/speckit-tasks, not this command)
```

### Source Code (repository root)

```text
agent/
├── src/
│   ├── domain/
│   │   ├── price_index.rs      # NUEVO — normalización, evolución, descomposición, IPC, comparación
│   │   ├── settings.rs         # sin cambio de forma — se le añaden 2 claves nuevas (PriceIndex:*)
│   │   ├── reports.rs          # sin cambio (research.md Decisión 5 — comparacion_precio_articulo intacta)
│   │   └── mod.rs              # + `pub mod price_index;`
│   └── rpc/
│       └── dispatch.rs         # + parse_price_index_route/handle_price_index_route, 5 rutas nuevas

mcp-gateway/
└── bin/mcp-server/src/tools.rs # + 6 tools nuevas + input structs + test de conteo actualizado

frontend/
└── src/
    ├── api/
    │   ├── client.ts           # + funciones priceIndex.* (settings/evolution/decomposition/ipc/comparison)
    │   └── types.ts            # + tipos de data-model.md
    └── reports/                 # o una carpeta nueva `price-index/` si el volumen de páginas lo justifica
        ├── PriceEvolutionReport.tsx        # US1
        ├── SpendDecompositionReport.tsx    # US2
        ├── PersonalIpcReport.tsx           # US3 (+ ajuste de periodo base)
        └── EstablishmentPriceComparisonReport.tsx  # US4
```

**Structure Decision**: extiende `agent/`, `mcp-gateway/`, `frontend/` ya existentes — mismo
layout que specs/026-041, sin proyectos ni carpetas de alto nivel nuevas. Módulo de dominio nuevo
(`price_index.rs`) por la variedad de formas de respuesta (no encaja en el despacho genérico de
`reports.rs`, research.md Decisión 6) — no una reestructuración, una extensión más junto a
`recurring_expenses.rs`.

## Complexity Tracking

*Sin violaciones del Constitution Check — sección no aplicable.*
