# Implementation Plan: Prompts MCP estándar

**Branch**: `043-mcp-standard-prompts` | **Date**: 2026-09-03 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/043-mcp-standard-prompts/spec.md`

## Summary

Exponer el primitivo "prompts" del protocolo MCP (distinto de las tools ya expuestas) a través de
`mcp-gateway`, con un catálogo de prompts editable desde el backoffice del agente (Configuración):
crear, editar, activar/desactivar (público/privado), y restaurar un prompt de fábrica a su
contenido original. El producto siembra 2 prompts de fábrica (cierre de mes, evaluación de gastos
del periodo). El contenido de un prompt es exactamente lo que se configura — sin que el sistema
calcule ni inyecte datos de negocio — con soporte de argumentos simples vía sustitución
`{{nombre}}` literal.

## Technical Context

**Language/Version**: Rust 2021 (`agent/`, `mcp-gateway/`), TypeScript/React 19 (`frontend/`) —
mismo stack que specs/017+.

**Primary Dependencies**: `rmcp` 1.8.0 (ya en `mcp-gateway`, soporta el primitivo `prompts` de
forma nativa — research.md Decisión 1), `rusqlite`, `serde`/`serde_json` — ninguna dependencia
nueva.

**Storage**: SQLite del agente — 1 migración aditiva nueva, tabla `mcp_prompts` (research.md
Decisión 3, data-model.md).

**Testing**: `cargo test` (agent + mcp-gateway, unitarios + `dispatch()`/tool-catalog de extremo a
extremo, mismo patrón que specs/026-042), `npm run build`/`lint` (frontend).

**Target Platform**: agente local + control plane autoalojado + `mcp-gateway` + cliente MCP
externo (Claude Desktop/Code u otro) — arquitectura ya vigente de specs/017/034/037.

**Project Type**: web application (agent Rust + mcp-gateway Rust + frontend React), extensión de
lo ya existente.

**Performance Goals**: N/A explícito — un catálogo de prompts de tamaño doméstico (decenas, no
miles), sin requisito de tiempo real.

**Constraints**: la sustitución de argumentos es un reemplazo literal `{{nombre}}` → valor, sin
motor de plantillas (research.md Decisión 4) — ninguna lógica condicional ni cálculo de negocio
vive en el prompt.

**Scale/Scope**: 2 historias de usuario P1 + 1 P2, 1 tabla nueva, 6 rutas RPC nuevas en el agente
(4 de gestión + 2 de consumo MCP), 2 métodos manuales nuevos en `mcp-gateway` (sin tools nuevas),
1 página nueva de frontend en Configuración, 2 prompts de fábrica sembrados.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Feature en `agent/` (Rust), `mcp-gateway/` (Rust) y `frontend/` (React) — arquitectura de destino
ya vigente desde specs/017-042 (constitución, "Transición arquitectónica en curso"); Principios
I/IV (4 capas .NET, TDD xUnit/NSubstitute) no aplican aquí por diseño explícito de esa sección.

- **Principio II (persistencia explícita, migraciones aditivas)**: ✅ 1 migración nueva,
  `CREATE TABLE IF NOT EXISTS mcp_prompts` — puramente aditiva, sin tocar ninguna tabla existente.
  Tabla nueva justificada (research.md Decisión 3): a diferencia de specs/038-042, no hay ningún
  dato de negocio existente que reutilizar para esto.
- **Principio VII (cambio mínimo, extender no romper)**: ✅ `mcp-gateway`'s `impl ServerHandler
  for GastosTools` se extiende con 2 métodos nuevos (`list_prompts`/`get_prompt`) sin tocar
  `call_tool`/`list_tools` ya generados por `#[tool_handler]` (coexisten, research.md Decisión 2).
  Ninguna tool ni ruta existente cambia de forma.
- **Compatibilidad**: ✅ todo lo nuevo es aditivo — rutas nuevas bajo `/api/mcp-prompts*`, sin
  tools MCP nuevas (research.md Decisión 6, el catálogo de 105 tools no cambia).
- **`feedback_new_features_need_mcp_exposure` (memoria del usuario)**: ✅ esta spec es en sí misma
  la exposición MCP de una nueva capacidad — el primitivo `prompts` completo, no una tool más
  (research.md Decisión 6 documenta explícitamente por qué no hace falta ninguna tool de gestión).
- **Calidad y tests**: ✅ mismo patrón que specs/038-042 — tests unitarios por función +
  `dispatch()`/tool-catalog de extremo a extremo por historia; `cargo test`/`fmt`/`clippy` y
  `npm run build`/`lint` limpios antes de cerrar cada fase.

Sin violaciones — no hace falta rellenar Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/043-mcp-standard-prompts/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── rpc-operations.md
└── tasks.md              # Phase 2 output (/speckit-tasks, not this command)
```

### Source Code (repository root)

```text
agent/
├── src/
│   ├── domain/
│   │   ├── mcp_prompts.rs      # NUEVO — CRUD, resolución de argumentos, seed
│   │   └── mod.rs              # + `pub mod mcp_prompts;`
│   ├── storage/
│   │   └── seed_data.rs        # + seed de los 2 prompts de fábrica (research.md Decisión 7)
│   └── rpc/
│       └── dispatch.rs         # + parse_mcp_prompts_route/handle_mcp_prompts_route, 6 rutas
agent/migrations/
└── VNN__mcp_prompts.sql        # NUEVO — CREATE TABLE mcp_prompts (aditiva)

mcp-gateway/
└── bin/mcp-server/src/
    └── tools.rs                 # + list_prompts/get_prompt manuales + get_info() con prompts

frontend/
└── src/
    ├── api/
    │   ├── client.ts            # + mcpPrompts.list/create/update/setVisibility/restore
    │   └── types.ts             # + tipos de data-model.md
    └── pages/
        └── McpPromptsPage.tsx   # NUEVO — sección de Configuración
```

**Structure Decision**: extiende `agent/`, `mcp-gateway/`, `frontend/` ya existentes — mismo
layout que specs/026-042. Único elemento realmente nuevo (no una extensión de algo existente): la
tabla `mcp_prompts` y su migración, justificada en research.md Decisión 3.

## Complexity Tracking

*Sin violaciones del Constitution Check — sección no aplicable.*
