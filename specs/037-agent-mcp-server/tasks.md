---

description: "Task list template for feature implementation"
---

# Tasks: Servidor MCP integrado en la plataforma

**Input**: Design documents from `/specs/037-agent-mcp-server/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md (todos
presentes)

**Tests**: no solicitados explícitamente en la spec; `cargo test` cubre la lógica pura de
`mcp-gateway` (parseo/mapeo/traducción de errores) y la regresión de `agent/` tras el cambio de
esquema. La validación real (Keycloak real, cliente MCP real) es manual, vía `quickstart.md` —
mismo criterio ya aplicado a specs/030/031/036, que también dependen de servicios externos reales.

**Organization**: tareas agrupadas por historia de usuario (spec.md) — las 3 son Priority P1, así
que el orden de fases sigue la dependencia real (activar → vincular → usar), no una prioridad
distinta entre ellas.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: puede ejecutarse en paralelo (fichero distinto, sin dependencia de una tarea sin
  terminar)
- **[Story]**: historia de usuario a la que pertenece (US1/US2/US3)

## Path Conventions

Directorio nuevo `mcp-gateway/` (workspace Rust independiente) + extensiones de `agent/`,
`worker/` y `frontend/` ya existentes — ver `plan.md` § Project Structure.

---

## Phase 1: Setup

- [X] T001 Crear el workspace `mcp-gateway/` (`Cargo.toml` con miembros `crates/mcp-auth`,
  `crates/agent-channel`, `crates/keycloak-admin`, `bin/mcp-server`), portando
  `crates/mcp-auth` de `D:\Desarrollo\GastosFamiliaresMcp` casi verbatim (research.md, Decisión 1)
  — scope por defecto de `McpAuthOptions` pasa a `mcp:gastos_familiares`. Workspace completo
  compila (`cargo check --workspace`), `cargo test`/`clippy -D warnings`/`fmt --check` en verde;
  `bin/mcp-server` es aún un `main.rs` mínimo (arranca, sirve las rutas de T007) — el catálogo de
  herramientas real es T021.
- [X] T002 [P] Añadir el servicio `mcp-gateway` a `worker/docker-compose.yml` (mismo patrón que el
  servicio `control-plane` ya existente — `restart: unless-stopped`, logging limitado). Añadido
  `mcp-gateway/Dockerfile` (multi-stage, no existía ninguno) — sin puerto publicado al host, solo
  alcanzable por `control-plane` vía la red interna de docker compose (nombre de servicio,
  `CONTROL_PLANE_BASE_URL=http://control-plane:8787` / mcp-gateway escucha en `:8090`); comparte
  `INTERNAL_GATEWAY_SECRET` con `control-plane` (T007a) y recibe las 4 variables `KEYCLOAK_*` de
  T007.
- [X] T003 [P] Añadir en el control plane Node (`worker/src/server/index.ts`) la regla de proxy
  inverso `/<InstanceId>/mcp*` → `mcp-gateway` (research.md, Decisión 1) — sin tocar el
  enrutamiento ya existente hacia el agente. Proxy inverso "tonto" con `http.request` + `.pipe()`
  en ambas direcciones (streaming real, necesario para SSE del transporte `rmcp`), cabeceras
  (incluida `Authorization`) intactas. Verificado en vivo: build real +
  servidor de control plane real + servidor HTTP falso en el puerto de `mcp-gateway`, `curl` POST
  con cuerpo/cabeceras y GET a una subruta — ambos reenviados correctamente
  (`npm run typecheck`/`eslint`/`prettier --check` en verde).

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: el esquema, el canal cifrado hacia el agente y el puente de administración de
Keycloak — sin esto, ninguna historia de usuario es alcanzable.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T004 Migración aditiva `agent/migrations/V11__mcp_keycloak_link.sql` (data-model.md):
  `members.email`, `members.mcp_enabled`, tabla `member_keycloak_links`. Registrada en
  `agent/src/storage/migrations.rs` (`MIGRATIONS`, mismo patrón que V1-V10). Nota de ruta: el
  fichero vive en `agent/migrations/` (no `agent/src/storage/migrations/`, que no existe) — mismo
  sitio que V1-V10, `include_str!` en `migrations.rs` usa esa ruta relativa.
- [X] T005 Extender `MemberResponse` en `agent/src/domain/members.rs` con `email`/`mcp_enabled`/
  `mcp_linked` (data-model.md) — `MEMBER_COLUMNS`/`map_member_row` actualizados, sin romper el
  contrato JSON ya consumido por el frontend (campos nuevos, ninguno eliminado). `mcp_linked` no
  vive en `members`: se calcula con una subconsulta `EXISTS` correlacionada contra
  `member_keycloak_links` en el propio `SELECT`, no con un `JOIN` (evitaría duplicar filas) ni en
  Rust (evitaría una segunda query por fila). 2 tests nuevos + los 231 tests ya existentes del
  agente en verde (`cargo test/clippy -D warnings/fmt --check`) — sin regresiones.
- [X] T006 [P] Implementar `mcp-gateway/crates/agent-channel` (research.md, Decisión 2): genera
  par de claves X25519 efímero, completa `POST /<InstanceId>/session-init` contra el control
  plane (mismo cuerpo que `secureChannel.ts`, `specs/017/contracts/agent-worker-protocol.md`, sin
  cambios), deriva la clave de sesión ChaCha20-Poly1305, expone `send(instance_id, method, path,
  body) -> Result<Vec<u8>, GatewayError>` cifrando/descifrando cada llamada — sesión cacheada en
  memoria mientras la sesión MCP siga viva (`contracts/mcp-gateway-session.md`). Implementado como
  `AgentChannel` (una sesión ya establecida) + `SessionManager` (la caché por sesión MCP, con
  invalidación automática en `InstanceUnavailable`/`Timeout`). 4 tests unitarios (derivación de
  clave idéntica a ambos lados, cifra/descifra, manipulación detectada, `discard`).
- [X] T007 [P] Implementar `mcp-gateway/crates/keycloak-admin` (research.md, Decisión 4,
  `contracts/keycloak-admin-bridge.md`): client-credentials grant contra Keycloak, operaciones
  `ensure_user`/`set_password`/`set_enabled` sobre la API de administración del realm, más los 3
  endpoints internos (`/internal/keycloak/{ensure-user,set-password,set-enabled}`) con
  verificación de firma Ed25519 del agente llamante (misma identidad ya usada en el handshake de
  conexión, `specs/017` FR-002a). Implementado y testeado (`KeycloakAdminClient` + rutas axum +
  `signing::verify_signed_request`, 8 tests unitarios). El hueco de resolución de clave pública
  descubierto durante la implementación quedó resuelto por T007a.
- [X] T007a Resuelto el hueco de T007: opción (a) — el control plane ahora persiste `publicKey`
  en `ConnectionAttachment` (`worker/src/server/state.ts`, ya verificada en `handleAuthResponse`,
  antes se descartaba) y expone `GET /internal/agents/:instanceId/public-key`
  (`worker/src/server/index.ts`, protegida por `INTERNAL_GATEWAY_SECRET`, mismo patrón que
  `ADMIN_SECRET`/`/admin/agents`) — solo devuelve la clave mientras ese agente sigue conectado
  (suficiente: solo un agente conectado puede estar firmando una petición en ese momento). Lado
  Rust: `keycloak_admin::ControlPlaneKeyResolver` la consulta y ya está cableada en
  `bin/mcp-server` (sustituye al `NoKnownAgentsResolver` provisional) — nuevas variables de
  entorno `CONTROL_PLANE_BASE_URL`/`INTERNAL_GATEWAY_SECRET` (mcp-gateway) e
  `INTERNAL_GATEWAY_SECRET` (control plane, mismo valor en ambos). 4 tests nuevos en `state.ts`
  (`test/registry.test.ts`) + 3 tests de integración con servidor HTTP real en
  `control_plane_resolver.rs`. `npm run typecheck/format:check/test` (worker) y
  `cargo check/test/clippy -D warnings/fmt --check` (mcp-gateway) en verde — `npm run lint` tiene
  5 errores preexistentes en `crypto.ts`/`crypto.test.ts` (`no-explicit-any`), no tocados por esta
  tarea, sin relación con los ficheros que sí modifiqué (`index.ts`/`registry.ts`/`state.ts`, que
  pasan lint limpio).

**Checkpoint**: en este punto, el `mcp-gateway` puede hablar el protocolo cifrado con cualquier
agente y gestionar cuentas de Keycloak — las historias de usuario pueden empezar.

---

## Phase 3: User Story 1 - Activar MCP para mi instancia desde Ajustes (Priority: P1) 🎯 MVP

**Goal**: un Member puede activar/desactivar su propio acceso MCP desde Ajustes; activar dispara
el aprovisionamiento en Keycloak, desactivar bloquea la cuenta.

**Independent Test**: con una instancia recién creada, confirmar que `/<InstanceId>/mcp` no está
disponible hasta que un Member active su ajuste; al activarlo, aparece de alta en Keycloak
(quickstart.md, Validaciones 1 y 2).

### Implementation for User Story 1

- [X] T008 [US1] `domain::members::set_mcp_enabled(conn, member_id, enabled, email)` en
  `agent/src/domain/members.rs` (data-model.md) — actualiza `mcp_enabled`/`email`, devuelve el
  `MemberResponse` actualizado. `enabled=true` exige un email (el nuevo o el ya guardado);
  `enabled=false` no lo exige (FR-009 solo bloquea, nunca borra). 5 tests nuevos.
- [X] T009 [US1] Ruta RPC para activar/desactivar MCP de un Member (extiende
  `handle_member_route` en `agent/src/rpc/dispatch.rs`, mismo patrón que el resto de operaciones
  de Member — requiere sesión, valida `email` si se está activando). `PUT /api/members/{id}/mcp`,
  body `{enabled, email?}`, respuesta `{member, keycloakWarning}` — `keycloakWarning` no nulo si
  T010/T011 fallan (nunca deshace el cambio local). Test de extremo a extremo nuevo.
- [X] T010 [US1] Tras `set_mcp_enabled(enabled=true)` con éxito, el agente llama de forma async a
  `keycloak-admin::ensure_user` (FR-005a) — mismo cuidado de `Send`/`&Connection` ya documentado
  en specs/035 (research.md de esa spec): la llamada de red ocurre DESPUÉS de soltar la conexión
  SQLite, nunca cruzando el `.await` con `&Connection` viva. Descubierto e implementado en esta
  tarea (no estaba resuelto en ningún documento previo): el agente no tenía forma de alcanzar
  `/internal/keycloak/*` (vive en `mcp-gateway`, sin puerto publicado, solo alcanzable desde
  `control-plane`) — nuevo módulo `agent/src/domain/mcp_bridge.rs` firma la petición con la
  identidad Ed25519 duradera del agente (mismo formato de mensaje que
  `keycloak_admin::signing::signed_message`, deliberadamente duplicado — dos workspaces de Cargo
  independientes sin crate común) y la envía a `{control_plane_http_base}/internal/keycloak/*`
  (URL derivada de `--control-plane`, mismo host/puerto que la conexión WebSocket ya existente).
  También añadida (imprescindible para que esto funcione de verdad, no solo compile) la ruta
  correspondiente en `worker/src/server/index.ts`: `/internal/keycloak/*` → proxy inverso hacia
  `mcp-gateway`, deliberadamente PÚBLICA (a diferencia de `/internal/agents/:instanceId/public-key`
  de T007a) — el agente no tiene forma de estar en la red interna de Docker, así que aquí la
  autenticación es la firma Ed25519 que verifica `mcp-gateway`, no el aislamiento de red.
  Verificado en vivo (build real + servidor falso en el puerto de `mcp-gateway` + `curl`
  reproduciendo una llamada firmada) — cabeceras `X-Instance-Id`/`X-Timestamp`/`X-Signature`
  llegan intactas.
- [X] T011 [US1] Tras `set_mcp_enabled(enabled=false)` con éxito, el agente llama a
  `keycloak-admin::set_enabled(false)` (FR-009) — mismo cuidado de `Send` que T010. Mismo puente
  `mcp_bridge` de T010. `cargo test/clippy -D warnings/fmt --check` en verde (243 tests, 6 nuevos:
  5 en `domain::members` + 1 de extremo a extremo en `rpc::dispatch`), sin regresiones.
- [X] T012 [P] [US1] Frontend: ajuste "MCP activado" + campo email en la pantalla de Miembros/
  Ajustes (`frontend/src/pages/...`), reutilizando el patrón de formulario ya existente.
  `SettingsPage.tsx` → `MiembrosTab`: nueva sección "Acceso MCP" en el drawer de edición (solo
  miembros ya existentes, solo en modo remoto — `getInstanceId()`), con su propio botón "Guardar"
  separado del formulario principal (activar/desactivar dispara una llamada async a Keycloak que
  puede fallar sin que deba fallar el resto de la edición); muestra `keycloakWarning` como toast de
  error si el aprovisionamiento falla, sin deshacer el cambio local. Nuevo
  `memberApi.setMcpEnabled` (`api/client.ts`, solo remoto — rechaza explícitamente en modo .NET
  clásico, que no tiene equivalente) + tipos `SetMcpEnabledRequest`/`SetMcpEnabledResponse`
  (`api/types.ts`) + `MemberResponse` extendido con `email`/`mcpEnabled`/`mcpLinked`. Verificado:
  `tsc -b` y `vite build` reales en verde, `eslint` sin problemas nuevos (los 7 warnings
  preexistentes de `SettingsPage.tsx` no tienen relación).
- [X] T013 [US1] `mcp-gateway`: `/<InstanceId>/mcp` responde "MCP no disponible" (no 404/500)
  cuando ningún Member de esa instancia tiene `mcp_enabled=true` (FR-002) — vía una consulta
  ligera al agente por el mismo canal de T006 (p. ej. `GET /api/mcp/status`). Lado agente: nueva
  ruta `GET /api/mcp/status` (sin sesión, igual que el login — quien pregunta es `mcp-gateway`, no
  un Member) → `domain::members::any_mcp_enabled`. Lado `mcp-gateway`: `bin/mcp-server/src/
  mcp_route.rs` — `/{instance_id}/mcp` y `/{instance_id}/mcp/{*rest}`, usa `agent_channel::
  SessionManager` con una sesión de un solo uso (se descarta tras la consulta); cualquier fallo
  (instancia desconectada, timeout) se trata igual que "no activado" — nunca puede distinguirse
  con seguridad de un simple "no disponible ahora mismo", y FR-002 exige claridad en ambos casos.
  Responde 503 (no 404/500) si no está activado; si SÍ está activado, 501 explícito ("catálogo de
  herramientas pendiente, T021") en vez de fingir servir el protocolo MCP real, que esta tarea no
  cubre. 3 tests de integración nuevos en `mcp-gateway` (con un "agente falso" en axum que replica
  el handshake X25519+HKDF real) + 2 en `agent` (`any_mcp_enabled`, `GET /api/mcp/status`).
- [X] T014 [US1] Checkpoint — Validaciones 1 y 2 de `quickstart.md`. Verificado en vivo en local
  (worker + mcp-gateway + agent recién compilados, instancia `6P8A-DGT0`, Keycloak real
  `control_gastos`): Validación 1 — `GET /6P8A-DGT0/mcp` con Member `mcp_enabled: false` devuelve
  HTTP 503 `{"error":"MCP no disponible"}` (no un 404/500 genérico). Validación 2 — activar "MCP
  activado" + email desde Ajustes/Miembros dispara `POST /api/members/1/mcp` (200) y aprovisiona de
  verdad un usuario nuevo en Keycloak (`user+test@example.com`, confirmado con
  `list-users` del realm).

**Checkpoint**: en este punto, activar/desactivar MCP por Member funciona de extremo a extremo
contra Keycloak real. MVP de esta spec.

---

## Phase 4: User Story 2 - Darme de alta y conectar mi cliente MCP por primera vez (Priority: P1)

**Goal**: un usuario nuevo completa el alta de Keycloak (nativa) y vincula su cuenta con su Member
local vía la página de vinculación; un cambio de contraseña local se propaga a Keycloak.

**Independent Test**: con un email nunca usado en el realm, completar alta + vinculación +
primera llamada de herramienta con éxito (quickstart.md, Validación 3; FR-005b probado aparte).

### Implementation for User Story 2

- [X] T015 [US2] `domain::members::link_keycloak_account(conn, username, password, keycloak_sub)`
  en `agent/src/domain/members.rs` (data-model.md) — mismo criterio de verificación que
  `auth::login`; persiste en `member_keycloak_links`; rechaza si el `sub` ya está vinculado a otro
  Member (`UNIQUE`, `contracts/account-linking-page.md`). Idempotente si ya estaba vinculado al
  mismo `sub` (FR-005). 4 tests nuevos.
- [X] T016 [US2] Ruta RPC nueva `POST /api/Members/link-keycloak` (`agent/src/rpc/dispatch.rs`) —
  sin exigir que el Member ya tenga sesión (usa sus credenciales locales como prueba de
  identidad, igual que el propio login). Nota: implementado como `/api/members/link-keycloak`
  (minúscula) por consistencia con el resto de rutas ya existentes de esta misma spec — el
  contrato/tasks.md escriben `Members` con mayúscula, único sitio de toda la spec que lo hace.
- [X] T017 [P] [US2] Frontend `McpLinkPage.tsx` (`/<InstanceId>/mcp/link`,
  `contracts/account-linking-page.md`): comprueba sesión de Keycloak (redirige si no hay),
  formulario de credenciales locales reutilizando el componente de login ya existente, envía por
  el canal cifrado ya existente (`secureChannel.ts`, sin protocolo nuevo). No existía ninguna
  integración de Keycloak en el frontend — nuevo `frontend/src/api/keycloakAuth.ts`
  (Authorization Code + PKCE, RFC 7636, sin client secret) + `VITE_KEYCLOAK_*` en `.env.worker`
  (a rellenar con un cliente público real registrado en Keycloak — validación real es T020).
  `remoteAuth.linkKeycloak` nuevo en `api/client.ts` (no usa `remoteRequest`: esa función exige
  sesión remota previa, y esta ruta explícitamente no la necesita — mismo patrón que
  `remoteAuth.login`). `tsc -b`/`vite build`/`eslint` en verde.
- [X] T018 [US2] `mcp-gateway`: tras validar el token de Keycloak (scope `mcp:gastos_familiares`),
  antes de permitir cualquier llamada de herramienta, resuelve si ese `sub` tiene vínculo para el
  `InstanceId` de la URL (consulta ligera al agente vía T006) — sin vínculo, error MCP explícito
  con el enlace a `/mcp/link` (FR-004/FR-005). Lado agente: `GET /api/mcp/link-status?sub=...`
  (sin sesión, igual que `/api/mcp/status`) → `domain::members::is_keycloak_sub_linked`. Lado
  `mcp-gateway`: `bin/mcp-server/src/mcp_route.rs` ahora valida el token con `mcp_auth::
  JwksValidator` DESPUÉS del gate de T013 (nunca como capa uniforme del router — si no, un
  `/mcp` sin token nunca llegaría a devolver "MCP no disponible" para una instancia sin activar,
  que debe funcionar sin token). Orden completo: ¿activado? (T013) → ¿token válido con el scope
  correcto? → ¿`sub` vinculado? → (T021, pendiente) servir herramientas. Arranque DCR+JWKS
  (`main.rs::bootstrap_oauth`, portado de `GastosFamiliaresMcp` pero deliberadamente NO fatal si
  Keycloak no está disponible al arrancar — T007/T007a no dependen de esto). Nuevas variables de
  entorno `MCP_SERVER_PUBLIC_URL`/`MCP_AUTH_AUDIENCE`/`MCP_DCR_DIR` + volumen Docker nuevo
  (`mcp-gateway-data`, persiste el registro DCR entre reinicios). 7 tests de integración nuevos
  con un par RSA de prueba real (JWT firmado y verificado de verdad, no un stub) cubriendo las 6
  ramas del flujo completo (503/503/401/403 scope/403 sin vínculo/501).
- [X] T019 [US2] Al cambiar la contraseña local de un Member ya vinculado
  (`domain::members::set_password` o equivalente ya existente), disparar de forma async
  `keycloak-admin::set_password` (FR-005b) — misma disciplina de `Send`/`&Connection` que T010.
  Implementado en `handle_member_route` (`MemberRoute::SetPassword`, `rpc/dispatch.rs`): solo si
  `member.mcp_linked`; fire-and-forget (esta ruta no devuelve cuerpo, a diferencia de
  `SetMcpEnabled` — un fallo de Keycloak aquí solo se registra con `tracing::warn!`, nunca
  deshace el cambio local). 1 test nuevo de extremo a extremo.
- [X] T020 [US2] Checkpoint — Validación 3 de `quickstart.md`, y repetir la Validación 6
  (desactivar/reactivar) ya con un vínculo real establecido. Verificado en vivo contra Keycloak
  real (`auth.example.com`/`control_gastos`): login OAuth (PKCE) → completar perfil → vincular
  con credenciales locales → "Cuenta vinculada"; `member_keycloak_links` confirmado por el chip
  "Vinculado a Keycloak" en el backoffice. Revocación: desactivar MCP bloquea el usuario Keycloak
  (`enabled:false`) en segundos; reactivar lo desbloquea (`enabled:true`) sin repetir alta ni
  vínculo. 3 bugs reales encontrados y arreglados en el camino: (1) política "Trusted Hosts" del
  realm bloqueaba el DCR de `mcp-gateway` — desactivada permanentemente a petición del usuario;
  (2) `MCP_PROXY_ROUTE` en `worker/src/server/index.ts` interceptaba también `/mcp/link` (la
  página SPA de vinculación), nunca dejaba que el navegador la viera — añadida
  `MCP_LINK_PAGE_ROUTE` como excepción; (3) reactivar MCP (`agent/src/rpc/dispatch.rs`) solo
  llamaba a `ensure_user` (no-op si el email ya existe en Keycloak), nunca a `set_enabled(true)` —
  una cuenta revocada quedaba bloqueada para siempre pese a reactivar el interruptor local.

**Checkpoint**: alta + vinculación + revocación funcionan de extremo a extremo con Keycloak real.

---

## Phase 5: User Story 3 - Usar las herramientas MCP de mi instancia (Priority: P1)

**Goal**: las ~77 herramientas MCP (catálogo de `GastosFamiliaresMcp` menos
`gastos_learn_bank_format`, FR-006) producen el mismo efecto que el backoffice web, con el mismo
aislamiento entre instancias que ya garantiza el navegador.

**Independent Test**: invocar una herramienta de lectura y una de escritura sobre una sesión MCP
autorizada, confirmar el mismo resultado que el backoffice web (quickstart.md, Validación 4).

### Implementation for User Story 3

- [X] T021 [US3] Portar `bin/mcp-server/src/tools.rs` de `GastosFamiliaresMcp` a
  `mcp-gateway/bin/mcp-server/src/tools.rs` (research.md, Decisión 5) — mismos nombres/
  descripciones/esquemas de entrada, EXCLUYENDO `gastos_learn_bank_format` (FR-006); cada cuerpo
  de herramienta pasa de `gastos_client::GastosApiClient` (HTTP plano al `.NET`) a
  `agent_channel::send` (T006). Hueco de diseño real resuelto (no estaba en research.md): cómo una
  única `StreamableHttpService`/factory de sesión de `rmcp` sirve múltiples instancias — el gate
  de T018 (`mcp_route.rs`) inserta `InstanceIdExt`/`AuthSubExt` como extensiones de la petición
  HTTP tras validar token+vínculo, y cada herramienta las lee vía `rmcp::handler::server::
  tool::Extension<http::request::Parts>` (mecanismo documentado por el propio `rmcp`, no
  inventado) — sin necesitar una sesión/servicio por instancia. Los cuerpos anidados complejos
  (líneas de ticket, repartos) se aceptan como `serde_json::Value` crudo en vez de portar ~15
  structs anidados más — el agente ya valida su forma. 77 herramientas (78 originales menos
  `gastos_learn_bank_format`, más `gastos_get_bank_account_balance` en su lugar — capacidad real
  del agente sin exponer en el catálogo original). Test nuevo que fuerza el registro real de las
  77 (nombres únicos, `JsonSchema` de cada Input generado sin panic).
- [X] T022 [US3] Verificar/ajustar, para cada una de las ~77 herramientas, que el `{logicalMethod}
  {apiPath}` que envía coincide exactamente con la ruta RPC real ya implementada en el agente
  (`specs/018-036`, no el contrato `.NET` original — puede haber diferencias menores de
  nombre/forma entre ambos que haya que reconciliar aquí, no asumir 1:1 ciego). Hecho a la vez que
  T021, leyendo cada `parse_*_route`/struct de dominio real en `agent/src/rpc/dispatch.rs` y
  `agent/src/domain/*.rs` en vez de portar ciegamente el contrato `.NET` — diferencias reales
  encontradas y documentadas en `tools.rs`: `ReportFilterInput` sin `memberId`/`categoryId`
  (el agente no los soporta), `gastos_auth_me` sin equivalente de login del backend .NET (devuelve
  la identidad de Keycloak de la propia sesión MCP en su lugar), `gastos_list_members` con
  `telegramId` aceptado pero ignorado (el agente no filtra por él).
- [X] T023 [US3] Traducir los errores de `agent-channel`/`keycloak-admin` (instancia no
  disponible, timeout, fallo de descifrado) a errores MCP explícitos y comprensibles (FR-010) —
  nunca un panic del `mcp-gateway` ni una respuesta vacía sin explicación. `gateway_error_to_mcp`
  en `tools.rs` — un mensaje distinto y accionable por cada variante de `GatewayError`.
- [X] T024 [US3] Checkpoint — Validaciones 4, 5 y 7 de `quickstart.md` (herramientas reales,
  aislamiento entre instancias, catálogo sin `gastos_learn_bank_format`). Verificado en vivo con
  un cliente MCP OAuth real (Authorization Code + PKCE contra Keycloak real, DCR real del propio
  cliente): Validación 7 — `tools/list` devuelve 77 herramientas, `gastos_learn_bank_format`
  confirmado ausente. Validación 4 — `gastos_list_tickets` (lectura) y `gastos_create_ticket`
  (escritura) funcionan de extremo a extremo, el ticket creado aparece igual en el backoffice web.
  Validación 5 — el mismo token, válido y con MCP activo en la instancia A, recibe 403 "no
  vinculado" contra una instancia B distinta (sin vínculo allí) — aislamiento confirmado. 3 bugs
  reales encontrados y arreglados: (1) `worker/src/server/index.ts` perdía la query string al
  construir `apiPath` desde `url.pathname` — `?sub=...` de `link-status` desaparecía, el agente
  devolvía 501 genérico; (2) el 401 de `/mcp` nunca mandaba `WWW-Authenticate` (RFC 9728) — ningún
  cliente MCP estándar podía descubrir el PRM y arrancar OAuth; el PRM en sí (`/.well-known/
  oauth-protected-resource`) tampoco se reenviaba desde el worker — ambos arreglados; (3) hueco
  arquitectónico real: `require_session` exige un token de sesión LOCAL en toda operación de
  negocio, pero el flujo MCP nunca hacía login local — construido un puente nuevo (`GET /api/mcp/
  mint-session?sub=` en el agente + `SessionTokenExt` en `mcp-gateway`) que mintea ese token a
  partir del vínculo Keycloak↔Member ya confirmado.

**Checkpoint**: las 3 historias funcionan juntas — activar, vincular y usar MCP de extremo a
extremo, con las mismas garantías de aislamiento y cifrado que ya tiene el navegador.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T025 [P] `cargo test`, `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check` en
  `mcp-gateway/` limpios. Verificado en verde de forma continua durante toda la implementación
  (no solo al final): 22 tests (4 `agent-channel` + 8 `keycloak-admin` + 10 `mcp-server`).
- [X] T026 [P] `cargo test`, `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check` en
  `agent/` limpios tras el cambio de esquema (T004/T005) y las llamadas salientes nuevas
  (T010/T011/T019) — sin regresión en los tests ya existentes de `domain::members`. 253 tests,
  también verificado en verde de forma continua.
- [X] T027 [P] Pasada completa de `quickstart.md` (las 7 validaciones, de principio a fin, con un
  realm de Keycloak y un agente reales) — no solo por historia suelta. Verificada en vivo en una
  única sesión continua sobre una instancia recién creada (sin reutilizar estado de T014/T020/
  T024): V1 (503 sin activar) → V2 (activar dispara alta en Keycloak) → V3 (login OAuth +
  vinculación con credenciales locales) → V4 (lectura y escritura reales con un cliente MCP OAuth,
  mismo resultado que el backoffice) → V5 (mismo token, MCP activo, 403 "no vinculado" contra una
  tercera instancia limpia — aislamiento confirmado en la capa correcta, no solo por el 503 previo
  de MCP desactivado) → V6 (desactivar bloquea la cuenta Keycloak en segundos, reactivar la
  desbloquea sin rehacer el alta ni el vínculo, confirmado con `member_keycloak_links` intacto) →
  V7 (77 herramientas, catálogo sin `gastos_learn_bank_format`). Con esto, las 7 validaciones de
  `quickstart.md` y los 4 checkpoints manuales de esta spec (T014/T020/T024/T027) quedan cerrados.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias — puede empezar de inmediato.
- **Foundational (Phase 2)**: depende de Setup (T001, el workspace) — bloquea TODAS las historias.
- **US1 (Phase 3)**: depende de Foundational completo.
- **US2 (Phase 4)**: depende de Foundational completo Y de US1 (T008, `set_mcp_enabled`/el campo
  `email`) — no tiene sentido vincular una cuenta antes de poder activarla.
- **US3 (Phase 5)**: depende de Foundational Y de US2 (sin vínculo, ninguna herramienta puede
  autorizarse) — es la última en poder validarse de extremo a extremo, aunque el propio código
  (T021/T022) se pueda escribir en paralelo con US1/US2.
- **Polish (Phase 6)**: depende de que las 3 historias estén implementadas.

### Parallel Opportunities

- T002 y T003 (Setup) son paralelas entre sí.
- T006 y T007 (Foundational) son paralelas entre sí — crates independientes.
- T012 (frontend del ajuste) es paralela al resto de US1.
- T017 (frontend de vinculación) es paralela al resto de US2.
- T021 (portar el catálogo de herramientas) puede escribirse en paralelo con US1/US2, aunque su
  validación real (T024) dependa de que ambas estén ya funcionando.
- T025/T026/T027 (Polish) son paralelas entre sí.

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1 (Setup) + Phase 2 (Foundational) → `mcp-gateway` funcional, capaz de hablar con
   agentes y con Keycloak.
2. Phase 3 (US1) → activar/desactivar MCP por Member ya aprovisiona/bloquea en Keycloak de
   verdad. Resuelve el primer tramo de la petición original del usuario.

### Incremental Delivery

1. Foundational → canal cifrado + puente de Keycloak.
2. + US1 → activación por Member, aprovisionamiento/bloqueo reales.
3. + US2 → alta nativa de Keycloak + vinculación con credenciales locales + propagación de
   contraseña.
4. + US3 → las ~77 herramientas MCP funcionan de verdad, con el mismo efecto que el backoffice.

Cada incremento es demostrable por sí solo sin romper el anterior.
