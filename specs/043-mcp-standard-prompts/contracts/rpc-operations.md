# Contrato: Prompts MCP estándar

Todas las rutas de gestión exigen sesión válida (mismo criterio que el resto del agente). Las
rutas `.../public...` las consume `mcp-gateway`, no el backoffice.

## Gestión (backoffice, `frontend/src/pages/SettingsPage.tsx` o sección nueva)

### `GET /api/mcp-prompts`

**Response**: `McpPrompt[]` (data-model.md) — catálogo completo, públicos y privados.

### `POST /api/mcp-prompts`

**Body**: `PromptInput`. Crea un prompt nuevo (`is_factory = false`). Error de validación si
`name` ya existe (FR-007).

### `PUT /api/mcp-prompts/{id}`

**Body**: `PromptInput`. Edita nombre/descripción/contenido/argumentos de cualquier prompt
(de fábrica o no). Mismo error de validación de nombre único.

### `PUT /api/mcp-prompts/{id}/visibility`

**Body**: `{ isPublic: bool }`. Cambia el estado público/privado (FR-005: efecto inmediato en la
siguiente consulta de `mcp-gateway`, sin caché intermedia).

### `POST /api/mcp-prompts/{id}/restore`

Sin body. Restaura `content` al valor de `factory_content` (FR-010a). Error de validación si el
prompt no es de fábrica (`is_factory = false`) — Edge Cases.

## Consumo MCP (`mcp-gateway`, no el backoffice)

### `GET /api/mcp-prompts/public`

**Response**: `Prompt[]` con la forma que espera `rmcp::model::Prompt` (`name`, `description`,
`arguments`) — solo los `is_public = true`. Usado por `list_prompts`.

### `GET /api/mcp-prompts/public/{name}?<argumento>=<valor>&...`

**Response**: `ResolvedPrompt` (data-model.md) con el contenido ya resuelto (research.md
Decisión 4). 404/error si el prompt no existe o no es público (mismo tratamiento, Edge Cases).
Usado por `get_prompt`.

## `mcp-gateway` (`bin/mcp-server/src/tools.rs` o módulo nuevo `prompts.rs`)

- `impl ServerHandler for GastosTools`: añade `list_prompts`/`get_prompt` manuales (research.md
  Decisión 2) — reenvían a las 2 rutas `.../public...` de arriba con el mismo `self.call(...)` ya
  usado por cada tool.
- `get_info()` manual: `ServerCapabilities::builder().enable_tools().enable_prompts().build()` —
  sin esto ningún cliente MCP real pediría `prompts/list` (research.md Decisión 2).
- Sin tools nuevas para gestión (research.md Decisión 6) — el conteo de 105 herramientas del
  catálogo no cambia con esta spec.
