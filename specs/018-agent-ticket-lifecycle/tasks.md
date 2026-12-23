# Tasks: Ciclo de vida completo de tickets a través del agente remoto

**Input**: Documentos de diseño de `specs/018-agent-ticket-lifecycle/` (`plan.md`, `spec.md`,
`research.md`, `data-model.md`, `contracts/`, `quickstart.md`)

**Tests**: no solicitados explícitamente — se omiten bloques de test formales; cada fase de
historia cierra con una tarea de validación manual contra `quickstart.md`. Los tests unitarios de
`cargo test` que ya existen como convención en `agent/src/domain/tickets.rs` (patrón de T040 de
`specs/017-remote-local-agent`) se añaden inline en cada tarea de dominio, no como tareas aparte.

**Organización**: tareas agrupadas por historia de usuario de `spec.md` (US1–US5, P1/P2/P3).

## Path Conventions

Extensión pura de `agent/` (Rust) ya existente — sin tocar `worker/` ni `frontend/` (plan.md,
Structure Decision).

---

## Phase 1: Setup

- [x] T001 Crear `agent/migrations/V3__tickets_full.sql` con las tablas/columnas de
  `data-model.md` (extensión de `tickets`, nuevas `ticket_lines`, `expense_splits`,
  `contribution_splits`, `generic_articles`, `article_equivalences`, `members`) — puramente
  aditiva, `CREATE TABLE IF NOT EXISTS`/`ALTER TABLE ... ADD COLUMN`, recogida automáticamente por
  `agent/src/storage/migrations.rs` (sin tocar ese fichero)

**Checkpoint**: `cargo test` sigue en verde con el esquema ampliado (aún sin usarlo).

---

## Phase 2: Foundational (Blocking Prerequisites)

**⚠️ CRITICAL**: ninguna historia de usuario puede empezar hasta que esta fase esté completa.

- [x] T002 Extender el despacho de `agent/src/rpc/dispatch.rs` para reconocer operaciones con id
  variable en la ruta (`split('/')` + `match`, research.md R1) sin romper `"POST /api/auth/login"`
  ni `"GET /api/tickets"` ya existentes — introduce el helper de parseo que las 8 tareas de
  despacho de las fases siguientes reutilizarán
- [x] T003 [P] Definir en `agent/src/domain/tickets.rs` los structs Rust con
  (de)serialización `serde` para `TicketLine`, `ExpenseSplit`, `ContributionSplit`,
  `GenericArticle`, `ArticleEquivalence` y la versión extendida de `Ticket` (todos los campos de
  `data-model.md`), sustituyendo el `struct Ticket` mínimo de la Fase 6 de `specs/017` sin romper
  su función `list()` ya existente (sigue devolviendo el mismo subconjunto de campos que consumía)

**Checkpoint**: fundación lista — las 5 historias pueden implementarse en orden de prioridad.

---

## Phase 3: User Story 1 - Guardar una revisión completa de ticket de forma remota (Priority: P1) 🎯 MVP

**Goal**: un miembro adulto revisa cabecera, líneas y repartos de un ticket desde el portal remoto
y el guardado sustituye por completo lo existente.

**Independent Test**: `quickstart.md` pasos 1–3.

- [x] T004 [US1] Implementar `domain::tickets::get_detail(conn, ticket_id) -> Result<TicketDetail, DomainError>`
  (ticket + líneas + ambos tipos de reparto, `404` si no existe) en `agent/src/domain/tickets.rs`,
  con tests unitarios (ticket con líneas/repartos, ticket inexistente)
- [x] T005 [US1] Implementar `domain::tickets::save_review(conn, ticket_id, request) -> Result<TicketDetail, DomainError>`
  en `agent/src/domain/tickets.rs`: actualiza cabecera, borra e inserta líneas y ambos repartos
  dentro de una transacción SQLite, valida sumas de porcentaje/importe (data-model.md, tolerancia
  0.01), `404` si el ticket no existe, `400` si los repartos no cuadran — con tests unitarios
  (sustitución completa exacta = SC-002, repartos que no cuadran, ticket inexistente)
- [x] T006 [US1] Despachar `GET /api/tickets/{id}` y `PUT /api/tickets/{id}/review` en
  `agent/src/rpc/dispatch.rs` (usa el parseo de T002, `require_session` de T042 de `specs/017`
  reutilizado sin cambios, mapea `DomainError::NotFound`→404 y `DomainError::Validation`→400)
- [x] T007 [US1] Validar manualmente con `quickstart.md` pasos 1–3 (arrancar `wrangler dev` +
  agente, login, crear un ticket vía SQL directo o vía US2 si ya está lista, guardar revisión,
  confirmar coincidencia exacta y rechazo de repartos que no cuadran)

**Checkpoint**: revisión completa funcional de extremo a extremo — demo mínima defendible.

---

## Phase 4: User Story 2 - Crear un gasto manual sin foto de forma remota (Priority: P1)

**Goal**: un miembro adulto da de alta un gasto sin ticket físico desde el portal remoto.

**Independent Test**: `quickstart.md` paso 2.

- [x] T008 [US2] Implementar `domain::tickets::create_manual_expense(conn, request) -> Result<TicketDetail, DomainError>`
  en `agent/src/domain/tickets.rs`: inserta cabecera con `processing_status=Completed`,
  `validation_status=Pending`, `entry_method=Manual`, sin imagen; inserta líneas con sus ids reales
  (`last_insert_rowid()`, ver `contracts/rpc-operations.md` Nota); `404` si `registered_by_member_id`
  no existe en `members` — con tests unitarios (gasto manual básico, miembro inexistente)
- [x] T009 [US2] Despachar `POST /api/tickets` en `agent/src/rpc/dispatch.rs`
- [x] T010 [US2] Validar manualmente con `quickstart.md` paso 2

**Checkpoint**: alta de gasto manual funcional — junto con US1, cubre el 80% del uso diario.

---

## Phase 5: User Story 3 - Cambiar el estado de validación de un ticket de forma remota (Priority: P2)

**Goal**: un miembro autorizado marca un ticket como válido/inválido/necesita-revisión desde el
portal remoto, con la transición a "pendiente" explícitamente bloqueada.

**Independent Test**: `quickstart.md` paso 4.

- [x] T011 [US3] Implementar `domain::tickets::update_validation_status(conn, ticket_id, status) -> Result<TicketStatusResult, DomainError>`
  en `agent/src/domain/tickets.rs`: acepta `Valid`/`Invalid`/`NeedsReview`, `400` explícito para
  `Pending` o un valor desconocido (FR-002), `404` si el ticket no existe — con tests unitarios
  (las 3 transiciones válidas, rechazo de `Pending`, valor desconocido, ticket inexistente)
- [x] T012 [US3] Despachar `PATCH /api/tickets/{id}/status` en `agent/src/rpc/dispatch.rs`
- [x] T013 [US3] Validar manualmente con `quickstart.md` paso 4

**Checkpoint**: ciclo de estados operable de extremo a extremo.

---

## Phase 6: User Story 4 - Borrar un ticket y sus datos asociados de forma remota (Priority: P2)

**Goal**: un miembro adulto borra un ticket completo (cabecera, líneas, ambos repartos) sin dejar
huérfanos.

**Independent Test**: `quickstart.md` paso 5.

- [x] T014 [US4] Implementar `domain::tickets::delete(conn, ticket_id) -> Result<(), DomainError>`
  en `agent/src/domain/tickets.rs`: borra líneas, repartos de gasto, repartos de aportación y
  cabecera en ese orden dentro de una única transacción (data-model.md, Nota de borrado en
  cascada), `404` si no existe — con tests unitarios (borrado deja cero filas huérfanas en las 3
  tablas hijas, ticket inexistente)
- [x] T015 [US4] Despachar `DELETE /api/tickets/{id}` en `agent/src/rpc/dispatch.rs`
- [x] T016 [US4] Validar manualmente con `quickstart.md` paso 5 (verificación directa por SQL de
  que no quedan filas huérfanas)

**Checkpoint**: mantenimiento seguro de tickets disponible de forma remota.

---

## Phase 7: User Story 5 - Navegar y normalizar líneas de ticket de forma remota (Priority: P3)

**Goal**: navegación anterior/siguiente entre tickets y normalización de línea a artículo genérico
(con creación automática de equivalencia), ambas desde el portal remoto; además, servir la imagen
de un ticket cuando exista (FR-008, heredado de `specs/002`).

**Independent Test**: `quickstart.md` paso 6.

- [x] T017 [P] [US5] Implementar `domain::tickets::list_ids(conn, filter) -> Result<Vec<i64>, DomainError>`
  en `agent/src/domain/tickets.rs` (mismo orden y misma prioridad de filtro fecha>miembro que
  `list`, FR-006) — con test unitario (orden consistente con `list`)
- [x] T018 [P] [US5] Implementar `domain::tickets::normalize_line(conn, specific_text, generic_article_name) -> Result<NormalizeResult, DomainError>`
  en `agent/src/domain/tickets.rs`: busca equivalencia existente; si no existe pero se aporta un
  nombre de artículo genérico válido, la crea (FR-005); nunca falla por "no encontrado" — con
  tests unitarios (equivalencia existente, creación automática, ni equivalencia ni nombre válido)
- [x] T019 [P] [US5] Implementar `domain::tickets::get_image(conn, ticket_id, content_root) -> Result<TicketImage, DomainError>`
  en `agent/src/domain/tickets.rs`: `404` si el ticket no existe o `image_path` es nulo; si existe,
  lee el fichero y lo codifica en Base64 (research.md R3) — con tests unitarios (ticket sin
  imagen → 404, ticket inexistente → 404)
- [x] T020 [US5] Despachar `GET /api/tickets/ids`, `POST /api/tickets/normalize` y
  `GET /api/tickets/{id}/image` en `agent/src/rpc/dispatch.rs` (depende de T017–T019)
- [x] T021 [US5] Validar manualmente con `quickstart.md` paso 6

**Checkpoint**: las 5 historias de usuario cubren el ciclo de vida completo de `specs/002` sobre el
canal remoto.

---

## Phase 8: Polish & Cross-Cutting Concerns

- [x] T022 [P] Ejecutar `cargo clippy`/`cargo fmt --check` en `agent/` sin errores (todo el código
  nuevo de T001–T021)
- [x] T023 Ejecutar `dotnet test` completo y confirmar que sigue en verde sin modificación — no
  regresión del canal self-hosted (FR-010, SC-004, `quickstart.md` paso 7). **Resultado
  (2026-08-25)**: 638 tests pasan (`Domain` 82, `Application` 106, `Infrastructure` 427); 2 fallan
  en `WebApi.Tests` (`TicketsControllerTests.GetImage_NoImage_Returns404`,
  `.SaveReview_Returns200WithUpdatedDetail`) — confirmado **pre-existente y sin relación** con esta
  spec: `git diff` de esta sesión no toca ningún fichero bajo `src/`/`tests/` (solo `agent/`,
  `worker/`, `frontend/`, `specs/`), así que ninguna de las dos causas (deserialización de
  `TicketType` en el test, 500 en `SaveReview`) puede originarse en cambios de esta ronda. Se
  reporta como hallazgo, no se corrige aquí (fuera de alcance de un port de capacidad al agente).
- [x] T024 Validar aislamiento cross-instance con dos agentes conectados simultáneamente sobre las
  8 operaciones nuevas (`quickstart.md` paso 8, SC-005) — repite el procedimiento ya usado en T043
  de `specs/017-remote-local-agent` pero contra escritura, no solo lectura. **Resultado
  (2026-08-25)**: validado con dos agentes reales (`wrangler dev` + 2 procesos `gastos-agent.exe`,
  credenciales distintas) — 6/6 comprobaciones en verde: login cruzado rechazado (401), ticket
  creado en la instancia A invisible en el listado de B, y un `SessionToken` de A rechazado (401)
  contra el canal cifrado de B.
- [x] T025 Actualizar `specs/017-remote-local-agent/tasks.md` (nota T044) y
  `agent/src/domain/mod.rs` (doc del módulo) para reflejar que `tickets` ya es una capacidad
  completa (no solo el subconjunto de lectura de la Fase 6) — deja constancia de qué capacidades de
  las 15 restantes de FR-023 siguen pendientes

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias.
- **Foundational (Phase 2)**: depende de Setup — BLOQUEA todas las historias.
- **US1 (Phase 3)**: depende de Foundational. Es la más central — recomendada como MVP de esta
  ronda.
- **US2 (Phase 4)**: depende de Foundational; no depende de US1 (rutas de dominio distintas), pero
  comparte `members` (T001) y es útil tenerla para poder probar US1 con un ticket real en vez de
  insertado a mano — se recomienda implementarla justo después de US1 aunque no sea un bloqueo
  estricto.
- **US3 (Phase 5)**: depende de Foundational; usa un ticket ya existente (de US1 o US2) para
  probarse, pero su código no depende del de ninguna otra historia.
- **US4 (Phase 6)**: igual que US3 — independiente en código, útil tener un ticket previo para
  probar.
- **US5 (Phase 7)**: depende de Foundational; T017/T018/T019 son independientes entre sí y
  paralelizables.
- **Polish (Phase 8)**: depende de las historias que se decida completar antes de pulir; T023/T024
  solo tienen sentido tras completar al menos US1.

### Parallel Opportunities

- T003 (Foundational) puede ir en paralelo con T002 (mismo checkpoint, ficheros distintos: structs
  vs. despacho).
- T017, T018, T019 (US5) son `[P]` entre sí — mismo fichero (`domain/tickets.rs`) pero funciones
  independientes sin dependencia de datos entre ellas; si se paraleliza con agentes/personas
  distintas, coordinar el mismo fichero al integrar.
- Tras Foundational, US3 y US4 pueden implementarse en paralelo con US2 (código independiente);
  US1 conviene dejarla primera por ser el MVP y porque US3/US4 son más fáciles de probar con un
  ticket que US1 ya deja creado.

---

## Implementation Strategy

### MVP First (User Story 1 solamente)

1. Completar Phase 1 (Setup) y Phase 2 (Foundational).
2. Completar Phase 3 (US1) — revisión completa funcionando de extremo a extremo (probada insertando
   un ticket base directamente por SQL, sin esperar a US2).
3. **Parar y validar**: `quickstart.md` paso 3.

### Incremental Delivery

1. Setup + Foundational → base lista.
2. US1 → validar → revisión completa remota (MVP de esta ronda).
3. US2 → validar → alta de gasto manual remota (junto con US1, cubre el uso diario principal).
4. US3 + US4 → validar → ciclo de estados y borrado seguro.
5. US5 → validar → navegación, normalización e imagen — cierra la paridad completa con
   `specs/002-ticket-review-lifecycle`.
6. Polish → no regresión .NET + aislamiento cross-instance + actualizar la trazabilidad en
   `specs/017-remote-local-agent/tasks.md`.

---

## Notes

- `[P]` = ficheros distintos o funciones independientes en el mismo fichero, sin dependencia entre
  sí.
- La etiqueta de historia (`[US1]`…`[US5]`) mapea cada tarea a `spec.md` para trazabilidad.
- Esta ronda deja `agent_worker-protocol.md` y `http-api-gateway.md` de `specs/017` sin cambios —
  toda la extensión vive en `contracts/rpc-operations.md` de esta spec, que los complementa sin
  reabrirlos (Principio VII).
- Tras esta ronda quedan 14 de las 16 capacidades de FR-023 sin portar (`tickets` completa aquí;
  quedaban `002` y su dependencia `003` cubiertas por esta spec) — cada una seguirá su propia ronda
  de `/speckit-tasks`, reutilizando el mismo patrón consolidado por T001–T025.

## Addendum: cableado real del frontend (decisión durante la implementación)

Al empezar la implementación se descubrió que `frontend/src/api/client.ts` (objeto `tickets`)
llamaba al backend .NET self-hosted de siempre — el `SecureChannel` de `specs/017` solo lo usaba
`remoteAuth.login`, y ninguna página real lo invocaba (T027/T043 de `specs/017` se habían validado
con un script simulando el navegador, no con la UI). FR-011 de `spec.md` ("el frontend ya puede
consumir esta capacidad por el canal remoto") no era cierto todavía. Se preguntó al usuario cómo
encajar esto; eligió **"Añadirlo ahora, solo para tickets"** — de ahí estas tareas, no previstas en
la generación original de T001–T025:

- [x] T026 Corregir un bug real en `frontend/src/api/secureChannel.ts::request()`: intentaba
  descifrar incondicionalmente el cuerpo de la respuesta antes de comprobar `response.ok` — los
  errores de negocio del agente viajan con cuerpo vacío sin cifrar (`dispatch.rs`), así que
  cualquier error (404/400/401/500) llegaba al frontend como un `SecureChannelError` genérico de
  "formato inválido" en vez de reflejar el código de estado real. Ahora comprueba el estado primero
  y expone `status` en `SecureChannelError`; también maneja una respuesta de éxito sin cuerpo
  (borrado) sin intentar `JSON.parse('')`.
- [x] T027 Añadir detección de modo remoto a `frontend/src/api/client.ts`: `getInstanceId()` (parsea
  `/<InstanceId>/` de la URL), almacenamiento de `SessionToken` remoto por instancia
  (`setRemoteToken`/`clearRemoteToken`, clave `gf_remote_token_<InstanceId>` en `localStorage`),
  `isAuthenticated()` ya remoto-consciente, un `SecureChannel` cacheado por instancia
  (`getRemoteChannel`) y un `remoteRequest()` genérico con el mismo manejo de 401 (limpiar token +
  redirigir a login) que ya tenía `request()` para self-hosted.
- [x] T028 Cablear las 9 funciones de `tickets.*` en `client.ts` para elegir `remoteRequest` o
  `request` según `getInstanceId()`; `getImage` decodifica el Base64 de `research.md` R3 a `Blob`
  en el cliente. El resto de dominios de `client.ts` (categorías, proveedores, miembros, ...) queda
  **sin tocar** — deliberado, ver Assumptions de `spec.md` y la decisión de alcance del usuario.
- [x] T029 Cablear `LoginPage.tsx` para detectar modo remoto y llamar a `remoteAuth.login` +
  `setRemoteToken` en vez de `auth.login` + `setToken`; `Layout.tsx` (logout) limpia el token
  correcto según el modo; `App.tsx` fija `basename={"/" + instanceId}` en `BrowserRouter` cuando hay
  `InstanceId` — con esto **todas** las rutas/`navigate()`/`<Link>` absolutos ya existentes siguen
  funcionando sin cambios adicionales (comportamiento nativo de React Router con `basename`).
- [x] T030 Verificar `tsc -b`, `npm run lint` (0 errores, warnings preexistentes sin relación) y
  `npm run build` (bundle regenerado, `secureChannel` queda en su propio chunk cargado solo bajo
  demanda) tras el cableado.

`FR-011` de `spec.md` queda así satisfecho para tickets specíficamente — el resto de dominios
sigue pendiente de una generalización futura de este mismo patrón.

---

## Estado final (2026-08-25): T001–T030 completadas

Las 5 historias de usuario + Polish están implementadas y **validadas con procesos reales**, no
solo revisadas por lectura: `wrangler dev` + 1 o 2 procesos `gastos-agent.exe` compilados +
scripts Node que replican exactamente las primitivas de `secureChannel.ts` (mismo patrón de
validación ya usado en `specs/017-remote-local-agent` T027/T043).

- **cargo test**: 52/52 (agent), `clippy`/`fmt` limpios.
- **Validación end-to-end de negocio** (22/22 comprobaciones): login, alta de gasto manual, guardado
  de revisión (con y sin repartos válidos), transición de estado (con rechazo de `Pending` y de
  valores desconocidos), listado + ids, normalización, imagen (404 sin imagen / ticket inexistente),
  borrado en cascada, y rechazo con token inválido.
- **Aislamiento cross-instance** (6/6 comprobaciones): dos agentes reales, credenciales cruzadas
  rechazadas, datos de una instancia invisibles en la otra, token de sesión de una instancia
  rechazado en el canal de la otra.
- **No regresión .NET**: `dotnet test` — 638/640 en verde; 2 fallos confirmados pre-existentes y
  sin relación con esta spec (ver T023).
- **Frontend**: `tsc -b`, `npm run lint` (0 errores) y `npm run build` limpios tras cablear
  `tickets.*` contra el canal remoto.

### 2 correcciones de diseño reales encontradas y corregidas durante la validación en vivo (no solo teóricas)

1. **`agent/src/rpc/dispatch.rs`**: el struct interno `NormalizeRequest` no tenía
   `#[serde(rename_all = "camelCase")]` — exigía `specific_text`/`generic_article_name` en vez de
   `specificText`/`genericArticleName` (el contrato real). Toda llamada a
   `POST /api/tickets/normalize` fallaba con `400`. Los 51 tests unitarios previos no lo detectaron
   porque llaman a `domain::tickets::normalize_line` directamente, sin pasar por la
   (de)serialización JSON de `dispatch.rs` — se añadió un test de `dispatch()` de extremo a extremo
   (`dispatch_normalize_acepta_el_json_camelcase_del_contrato`) para que no se repita sin un
   servidor real.
2. **`frontend/src/api/secureChannel.ts`**: `request()` intentaba descifrar incondicionalmente el
   cuerpo de la respuesta antes de comprobar `response.ok`. Los errores de negocio del agente
   viajan con cuerpo vacío sin cifrar (`dispatch.rs`) — cualquier error de negocio (404/400/401/500)
   llegaba al frontend como un `SecureChannelError` genérico de "formato inválido" en vez de
   reflejar el código de estado real. Corregido: comprueba el estado primero, expone `status` en
   `SecureChannelError`, y maneja una respuesta de éxito sin cuerpo (borrado) sin `JSON.parse('')`.
   Este bug llevaba latente desde `specs/017-remote-local-agent` (Fase 3) sin manifestarse porque
   ningún consumidor real había ejercitado un error de negocio a través del frontend hasta ahora.

### Pendiente explícitamente fuera de esta ronda

- Portar las 14 capacidades de negocio restantes de `specs/001-016` — cada una con su propia ronda
  de `/speckit-tasks`, reutilizando el patrón consolidado aquí.
- Generalizar el enrutado self-hosted↔remoto de `frontend/src/api/client.ts` a los demás dominios
  (categorías, proveedores, miembros, ...) — deliberadamente limitado a `tickets` en esta ronda.
- Los 2 fallos pre-existentes de `WebApi.Tests` (T023) — bug real del backend .NET, sin relación
  con esta spec, no diagnosticado a fondo ni corregido aquí.
