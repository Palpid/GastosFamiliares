# Tasks: Prompts MCP estándar

**Input**: Design documents from `/specs/043-mcp-standard-prompts/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/rpc-operations.md,
quickstart.md

**Tests**: se incluyen — mismo patrón ya usado por specs 037-042 (tests unitarios por función +
un test `dispatch()`/catálogo de extremo a extremo por historia de usuario).

**Nota**: esta spec no tiene una fase de "Exposición MCP" separada como specs/040-042 — la propia
capacidad *es* su exposición MCP (el primitivo `prompts`, research.md Decisión 6); no se añade
ninguna tool `gastos_*` nueva.

## Phase 1: Setup

- [X] T001 Crear `agent/src/domain/mcp_prompts.rs` (módulo vacío, doc comment inicial citando
  `specs/043-mcp-standard-prompts` y research.md) y registrar `pub mod mcp_prompts;` en
  `agent/src/domain/mod.rs`; crear la migración aditiva nueva
  `agent/migrations/VNN__mcp_prompts.sql` (`CREATE TABLE IF NOT EXISTS mcp_prompts`,
  data-model.md) y registrarla en `agent/src/storage/migrations.rs`.

---

## Phase 2: Foundational (bloqueante para todas las historias)

**Purpose**: modelo de datos y sustitución de argumentos — los usan las 3 historias.

**⚠️ CRITICAL**: ninguna historia puede implementarse sin esta fase.

- [X] T002 [P] `agent/src/domain/mcp_prompts.rs`: structs `McpPrompt`/`PromptArgumentDef`/
  `PromptInput` (data-model.md) + `pub fn list_all(conn) -> Result<Vec<McpPrompt>, DomainError>` +
  `pub fn get_by_id(conn, id) -> Result<Option<McpPrompt>, DomainError>` — `has_factory_original`
  calculado como `is_factory && factory_content.is_some() && factory_content != Some(content)`.
  Tests (catálogo vacío, con prompts de ambos tipos).
- [X] T003 `agent/src/domain/mcp_prompts.rs`: `pub fn resolve_content(content: &str, args:
  &HashMap<String, String>) -> String` (research.md Decisión 4) — sustituye cada `{{nombre}}`
  presente en `args` por su valor; un `{{nombre}}` sin valor en `args` se deja tal cual (nunca se
  inventa ni se vacía). Tests (varios argumentos, argumento no proporcionado, contenido sin
  ningún placeholder).

**Checkpoint**: modelo y sustitución de argumentos listos — las historias pueden implementarse en
cualquier orden.

---

## Phase 3: User Story 1 - Usar un prompt estándar desde el cliente de IA (Priority: P1) 🎯 MVP

**Goal**: cualquier cliente MCP conectado ve los prompts públicos en `prompts/list` y puede
invocarlos con `prompts/get`, recibiendo el contenido configurado (con argumentos ya resueltos).

**Independent Test**: sembrar un prompt público directamente en la BD (sin pasar por la UI de
gestión de US2), conectar un cliente MCP compatible, y verificar que aparece en su lista y se
puede invocar.

- [X] T004 [US1] `agent/src/domain/mcp_prompts.rs`: `pub fn get_public_by_name(conn, name: &str)
  -> Result<Option<McpPrompt>, DomainError>` — `None` tanto si no existe como si existe pero no es
  público (FR-002, Edge Cases: nunca distinguible desde fuera). Tests.
- [X] T005 [P] [US1] `agent/src/domain/mcp_prompts.rs`: `pub fn list_public(conn) ->
  Result<Vec<McpPrompt>, DomainError>`. Tests (con y sin prompts públicos, ninguno de los privados
  aparece).
- [X] T006 [US1] `agent/src/rpc/dispatch.rs`: `parse_mcp_prompts_route`/
  `handle_mcp_prompts_route` nuevos (mismo patrón `parse_*_route` del resto de capacidades) —
  `GET /api/mcp-prompts/public` (T005) y `GET /api/mcp-prompts/public/{name}?<args>` (T004 +
  `resolve_content` de T003 sobre `content` antes de devolverlo); registrar en el `match`
  principal de `dispatch()`. Tests `dispatch()` de extremo a extremo (público visible, privado
  ausente, argumento sustituido en el contenido devuelto).
- [X] T007 [US1] `mcp-gateway/bin/mcp-server/src/tools.rs`: añadir `list_prompts`/`get_prompt`
  manuales dentro de `impl ServerHandler for GastosTools` (research.md Decisión 2 — coexisten con
  lo que ya inyecta `#[tool_handler]`, sin tocar `call_tool`/`list_tools`) — reenvían a las 2
  rutas de T006 con el mismo `self.call(...)` que usa cada tool; añadir `get_info()` manual con
  `ServerCapabilities::builder().enable_tools().enable_prompts().build()` (sin esto ningún cliente
  MCP real pediría `prompts/list`). Test (`list_prompts`/`get_prompt` contra un agente de prueba
  devuelven lo esperado; el catálogo de tools sigue igual, 105).

**Checkpoint**: US1 funcional de forma independiente — MVP de esta spec.

---

## Phase 4: User Story 2 - Elegir qué prompts son públicos, crear y restaurar (Priority: P1)

**Goal**: gestionar el catálogo completo de prompts desde Configuración — crear, editar,
activar/desactivar visibilidad, y restaurar un prompt de fábrica a su original.

**Independent Test**: desde Configuración, crear un prompt, cambiarlo a público, y verificar que
un cliente MCP lo ve en su siguiente consulta; editar un prompt de fábrica y restaurarlo.

- [X] T008 [P] [US2] `agent/src/domain/mcp_prompts.rs`: `pub fn create(conn, input: PromptInput)
  -> Result<McpPrompt, DomainError>` — `is_factory = false`, `is_public = false` por defecto;
  error de validación explícito si `name` ya existe (FR-007). Tests (creación válida, nombre
  duplicado falla).
- [X] T009 [US2] `agent/src/domain/mcp_prompts.rs`: `pub fn update(conn, id, input: PromptInput)
  -> Result<McpPrompt, DomainError>` — válido para prompts de fábrica y no fábrica (FR-010),
  mismo error de nombre único que T008 pero excluyéndose a sí mismo. Tests.
- [X] T010 [US2] `agent/src/domain/mcp_prompts.rs`: `pub fn set_visibility(conn, id, is_public:
  bool) -> Result<McpPrompt, DomainError>`. Tests.
- [X] T011 [US2] `agent/src/domain/mcp_prompts.rs`: `pub fn restore_factory(conn, id) ->
  Result<McpPrompt, DomainError>` (FR-010a) — copia `factory_content` a `content`; error de
  validación explícito si `is_factory = false` (Edge Cases: un prompt del usuario no tiene
  original al que volver). Tests (restaura correctamente, falla sobre un prompt no de fábrica).
- [X] T012 [US2] `agent/src/rpc/dispatch.rs`: rutas `GET /api/mcp-prompts` (T002, catálogo
  completo), `POST /api/mcp-prompts` (T008), `PUT /api/mcp-prompts/{id}` (T009),
  `PUT /api/mcp-prompts/{id}/visibility` (T010), `POST /api/mcp-prompts/{id}/restore` (T011).
  Tests `dispatch()` de extremo a extremo (crear → aparece en el catálogo completo; cambiar
  visibilidad se refleja en `GET /api/mcp-prompts/public` de T006 sin nada intermedio, FR-005;
  restaurar sobre un prompt no de fábrica devuelve error).
- [X] T013 [P] [US2] Frontend `frontend/src/api/client.ts`/`types.ts`: tipos `McpPrompt`/
  `PromptArgumentDef`/`PromptInput` (data-model.md) y
  `mcpPrompts.list/create/update/setVisibility/restore(...)`.
- [X] T014 [US2] Frontend: implementado como pestaña `McpPromptsTab` dentro de
  `frontend/src/pages/SettingsPage.tsx` (no una página/ruta nueva — `SettingsPage.tsx` ya usa ese
  patrón de pestañas para toda sección de Configuración: Miembros, Gastos periódicos, Telegram,
  Ajustes, Backups; una página separada habría roto esa consistencia) — listado del catálogo
  completo con indicador público/privado, formulario de creación, edición de
  nombre/descripción/contenido/argumentos, toggle de visibilidad, botón "Restaurar" visible solo
  cuando `hasFactoryOriginal` es `true`.

**Checkpoint**: US1 y US2 funcionan juntas — el catálogo gestionado desde Configuración ya se
refleja en lo que ve cualquier cliente MCP.

---

## Phase 5: User Story 3 - Empezar a usar prompts sin configurar nada (Priority: P2)

**Goal**: el producto siembra 2 prompts de fábrica ya públicos en cualquier instalación nueva.

**Independent Test**: en una instalación nueva, sin ninguna acción manual, verificar que "Cierre
de mes" y "Evaluación de gastos del periodo" ya existen, son públicos, y aparecen en
`prompts/list`.

- [X] T015 [US3] `agent/src/storage/seed_data.rs`: `seed_mcp_prompts_if_empty(conn)` (research.md
  Decisión 7) — inserta "Cierre de mes" (argumento opcional `mes`, contenido que guía al LLM a
  revisar tickets pendientes y consultar `gastos_get_report` con `IngresosGastosAhorro`) y
  "Evaluación de gastos del periodo" (argumento opcional `periodo`, contenido que guía a
  `gastos_get_spend_decomposition`/`gastos_get_price_evolution`, specs/042) — ambos
  `is_public = true`, `is_factory = true`, `factory_content` igual al `content` inicial; llamar
  desde `seed_data_if_empty` solo si `mcp_prompts` está vacía. Tests (mismo patrón que el resto de
  `seed_data.rs`: primer arranque siembra los 2, reinicio no duplica nada).

**Checkpoint**: las 3 historias funcionan juntas.

---

## Phase 6: Polish

- [X] T016 Navegación: ya cubierta por T014 — la pestaña "Prompts MCP" aparece en la barra de
  pestañas de `SettingsPage.tsx` junto al resto de secciones de Configuración, sin ruta nueva en
  `App.tsx` (mismo motivo de consistencia documentado en T014).
- [X] T017 `cargo test`/`clippy`/`fmt` limpios en `agent/` y `mcp-gateway/` — 384 tests en `agent/`
  (20 nuevos de esta spec) y 11/12 en `mcp-gateway/` (2 nuevos de esta spec) en verde; el único
  test que no pasa (`flujo_completo_token_valido_y_vinculado_llega_al_servicio_mcp_real`) falla
  igual en `main` sin ningún cambio de esta spec (confirmado con `git stash`) — fallo preexistente,
  no introducido aquí.
- [X] T018 `npm run build`/`lint` limpios en `frontend/` — build sin errores; lint con 0 errores y
  los mismos warnings preexistentes (`react-hooks/set-state-in-effect`, mismo patrón ya presente en
  cada pestaña de `SettingsPage.tsx`).
- [X] T019 Ejecutar los 4 escenarios de `quickstart.md` de extremo a extremo con un agente real y
  un cliente MCP real conectado — hecho 2026-09-25 contra stack local completo (worker+agente+
  mcp-gateway, agente real arrancado, cliente MCP real autenticado vía Keycloak OAuth). Los 4
  escenarios pasan. Nota: el frontend estático servido por `worker/public/` estaba desactualizado
  (de antes de esta spec, `npm run build:worker` no se había ejecutado en esta máquina) —
  reconstruido para poder validar los escenarios 2/3 desde el backoffice; el pipeline de CI ya
  ejecuta `build:worker` en cada despliegue real (`control-plane-deploy.yml`), así que no era un
  problema de producción, solo de este entorno local.

---

## Dependencies & Execution Order

- **Setup (T001)** → Foundational (T002-T003) → todas las historias.
- **US1 (T004-T007)** y **US2 (T008-T014)**: independientes entre sí una vez completada la fase
  Foundational — T012 (US2) escribe en la misma tabla que lee T006 (US1), pero son rutas
  distintas sin dependencia de código entre ellas.
- **US3 (T015)**: independiente de US1/US2 — solo depende de Foundational (usa `create` de forma
  interna en el seed, sin pasar por la ruta HTTP de T012).
- **Polish (T016-T019)**: depende de que las historias que se quieran entregar ya estén completas.

## Parallel Opportunities

- T002 y T003 son independientes entre sí dentro de Foundational.
- Una vez completada la fase Foundational, US1 y US2 son paralelizables entre sí (ficheros y
  lógica sin solape); US3 también, en paralelo con ambas.
- Dentro de cada historia, T005 (US1) y T008/T013 (US2) son paralelizables con el resto de tareas
  de su propia historia hasta que una tarea posterior las necesite.

## Implementation Strategy

### MVP (User Story 1 sola)

Con Setup + Foundational + Fase 3 (US1) ya se cumple el problema central: un prompt sembrado
directamente en la BD ya es visible e invocable desde cualquier cliente MCP real.

### Entrega incremental

1. Setup (T001) + Foundational (T002-T003) → modelo y sustitución de argumentos listos.
2. + US1 (T004-T007) → MVP: prompts públicos visibles/invocables vía MCP.
3. + US2 (T008-T014) → gestión completa desde Configuración (crear, editar, visibilidad,
   restaurar).
4. + US3 (T015) → seed de fábrica, utilidad inmediata sin configuración manual.
5. Polish (T016-T019).
