# Research: Prompts MCP estándar

## Decisión 1 — El SDK ya soporta el primitivo, sin dependencia nueva

**Hallazgo real**: `mcp-gateway/bin/mcp-server` ya usa `rmcp = "1"` (resuelve a 1.8.0), que
implementa el primitivo `prompts` del protocolo MCP de forma completa —
`ServerHandler::list_prompts`/`get_prompt`, tipos `Prompt`/`PromptArgument`/`GetPromptResult`/
`PromptMessage` — separado de `list_tools`/`call_tool` que ya usan los 105 `gastos_*` existentes.

**Decisión**: no hace falta ninguna dependencia nueva ni cambio de versión de `rmcp`.

## Decisión 2 — Implementación manual de `list_prompts`/`get_prompt`, no macros estáticas

**Hallazgo real**: `rmcp-macros` ofrece `#[prompt_handler]`/`#[prompt_router]`/`#[prompt]`,
equivalentes a `#[tool_handler]`/`#[tool_router]`/`#[tool]` ya usados para las tools — pero están
pensados para prompts fijos registrados en tiempo de compilación (funciones Rust anotadas), igual
que `#[tool]` lo está para tools fijas. Los prompts de esta spec son dinámicos por instancia
(creados/editados en el backoffice, con público/privado cambiante) — forzar el router estático de
`#[prompt_handler]` exigiría un adaptador más enrevesado que implementar los dos métodos a mano.

**Decisión**: añadir `list_prompts`/`get_prompt` como métodos manuales dentro del mismo bloque
`impl ServerHandler for GastosTools` que ya rellena `#[tool_handler]` (el macro solo inyecta un
método si no existe ya — `has_method` — así que coexisten sin conflicto). Cada uno reenvía a una
ruta nueva del agente (mismo patrón `self.call(...)` que ya usa cada tool `gastos_*`).

**`get_info()` manual**: como no se usa `#[prompt_handler]`, hay que declarar explícitamente la
capability `prompts` (y mantener `tools`) — `get_info()` propio con
`ServerCapabilities::builder().enable_tools().enable_prompts().build()`, ya que sin esto ningún
cliente MCP real llamaría a `prompts/list`.

## Decisión 3 — Almacenamiento: tabla nueva en el agente, catálogo por instancia

**Decisión**: tabla nueva `mcp_prompts` en el agente (migración aditiva, Principio II) — a
diferencia de specs/038-042, esta spec sí necesita una tabla propia porque no hay ningún dato de
negocio existente que reutilizar (no es una vista calculada, es contenido editable por el
usuario). Columnas: `id`, `name` (único), `description`, `content`, `arguments` (JSON,
`Vec<{name, description, required}>`), `is_public`, `is_factory`, `factory_content` (solo si
`is_factory`, el original de fábrica para restaurar — FR-010a), `created_at`/`updated_at`.

**Rationale**: mismo criterio de aislamiento por instancia que el resto del sistema (FR-008) — la
tabla vive en la BD SQLite propia de cada agente, ya aislada por diseño desde specs/017.

## Decisión 4 — Sustitución de argumentos: buscar-y-reemplazar simple, sin motor de plantillas

**Decisión**: un prompt puede declarar 0 o más argumentos (`name`/`description`/`required`); el
contenido puede referenciarlos como `{{nombreArgumento}}`. Al invocar `get_prompt` con valores de
argumento, el agente hace un reemplazo literal de cada `{{nombre}}` por su valor antes de devolver
el texto — sin lógica condicional, bucles, ni ningún motor de plantillas.

**Rationale**: Clarifications ya descartó que el sistema calcule/inyecte datos de negocio — los
argumentos son solo lo que el propio cliente MCP (o el LLM) decide pasar (p. ej. qué mes), nunca
cifras que el sistema calcule por su cuenta. Un buscar-y-reemplazar cubre eso sin construir un
motor de plantillas nuevo (Principio VII, cambio mínimo).

## Decisión 5 — `mcp-gateway` sigue siendo un traductor delgado

**Decisión**: la sustitución de argumentos (Decisión 4) ocurre en el **agente**, no en
`mcp-gateway` — la ruta `GET /api/mcp-prompts/public/{name}` recibe los valores de argumento como
query params y devuelve el texto ya resuelto. `mcp-gateway::get_prompt` solo envuelve ese texto en
un `GetPromptResult` con un único `PromptMessage` de rol `user`.

**Rationale**: mismo principio arquitectónico que specs/037 estableció para `mcp-gateway` ("Worker
como traductor transparente HTTP↔RPC") — la lógica de negocio (aquí, resolver la plantilla) vive
en el agente, `mcp-gateway` no acumula lógica de dominio propia.

## Decisión 6 — Gestión (CRUD) solo desde el backoffice, no expuesta como tool MCP

**Hallazgo real**: el propio pedido del usuario encuadra la gestión como una tarea humana ("los
prompts los defino en el portal") — la exposición MCP de esta spec es el propio primitivo
`prompts/list`/`prompts/get`, no una tool más.

**Decisión**: crear/editar/activar/restaurar un prompt son rutas HTTP normales del agente,
consumidas por el frontend (React) del backoffice — **no** se añade ninguna tool
`gastos_*_mcp_prompt` para gestión. Esto no contradice
`feedback_new_features_need_mcp_exposure` (memoria del usuario): la propia capacidad **es** su
reflejo en MCP (el primitivo `prompts` en sí), simplemente no es un `tool` más.

**Alternativa considerada**: exponer también tools de gestión (para que un LLM pueda crear sus
propios prompts) — descartada por ir más allá de lo pedido y porque mezclaría "prompts que un
humano cura y publica" con "prompts que un LLM se autogestiona", dos modelos de confianza
distintos que esta spec no pide unificar.

## Decisión 7 — Seed de fábrica

**Decisión**: `storage::seed_data` (specs/027) gana 2 filas nuevas en `mcp_prompts`, insertadas
solo si la tabla está vacía (mismo criterio idempotente que el resto del seed): "Cierre de mes"
(argumento opcional `mes`, contenido que guía al LLM a: revisar tickets pendientes de validar,
consultar `gastos_get_report` con `IngresosGastosAhorro` del mes, y presentar un resumen) y
"Evaluación de gastos del periodo" (argumento opcional `periodo`, contenido que guía a comparar
gasto por categoría y detectar variaciones vía `gastos_get_spend_decomposition`/
`gastos_get_price_evolution`, specs/042). Ambos `is_public = true`, `is_factory = true`,
`factory_content` = mismo contenido inicial.
