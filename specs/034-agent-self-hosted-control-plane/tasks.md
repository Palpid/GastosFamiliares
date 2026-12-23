---

description: "Task list template for feature implementation"
---

# Tasks: Control plane autoalojado en VPS propio

**Input**: Design documents from `/specs/034-agent-self-hosted-control-plane/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md (todos presentes)

**Tests**: no solicitados explícitamente en la spec; `worker/test/crypto.test.ts` (único test
existente) debe seguir pasando sin cambios (no toca primitivas de Cloudflare). La validación del
port en sí es manual, vía los 6 escenarios de `quickstart.md`.

**Organization**: tareas agrupadas por historia de usuario (spec.md), en orden de prioridad
(US1 P1 → US2 P1 → US3 P2 → US4 P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: puede ejecutarse en paralelo (fichero distinto, sin dependencia de una tarea sin
  terminar)
- **[Story]**: historia de usuario a la que pertenece (US1/US2/US3/US4)

## Path Conventions

Todo dentro de `worker/` (ya es el directorio del control plane) — ver `plan.md` § Project
Structure.

---

## Phase 1: Setup

- [ ] T001 Añadir la dependencia `ws` (y sus tipos `@types/ws`) a `worker/package.json`
  (`research.md` §2).
- [ ] T002 [P] Crear `worker/Dockerfile` (build multi-stage: stage 1 `node:22-alpine` instala y
  compila TypeScript, stage 2 runtime copia solo el JS compilado + `node_modules` de producción +
  `worker/public/`) (`research.md` §4).
- [ ] T003 [P] Crear `worker/docker-compose.yml` con dos servicios: `control-plane` (build desde
  el Dockerfile de T002, `restart: unless-stopped`) y `cloudflared` (imagen oficial
  `cloudflare/cloudflared`, token del túnel vía variable de entorno, `restart: unless-stopped`),
  con límites de logging (`logging.driver: json-file`, `max-size`/`max-file`) en ambos
  (`research.md` §6-7).

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: el propio servidor Node/ws que sustituye al Worker+Durable Object — sin esto, ninguna
historia de usuario es alcanzable.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T004 Crear `worker/src/server/state.ts`: `Map<WebSocket, ConnectionAttachment>` en memoria
  del proceso, con la misma forma que `ConnectionAttachment` de `worker/src/registry.ts` (ver
  `data-model.md`) — sustituye a `serializeAttachment`/`deserializeAttachment` de la Hibernation
  API.
- [X] T005 Crear `worker/src/server/registry.ts`: portar `handleAgentConnect`,
  `webSocketMessage`/`handleAuthResponse`, `handleSessionInit`, `handleGatewayRequest`,
  `handleListAgents` de `worker/src/registry.ts` a las primitivas de `ws` (`WebSocketServer`,
  eventos `connection`/`message`/`close`) + `state.ts` (T004) en vez de `DurableObject`/
  `DurableObjectState` — reutilizando `worker/src/types.ts` (`Envelope`) y `worker/src/crypto.ts`
  (`verifyChallenge`) **sin ningún cambio** (`contracts/protocol-unchanged.md`). Durante la
  validación en vivo se encontraron y arreglaron 2 bugs reales — ver notas de T011/T014.
- [X] T006 Crear `worker/src/server/static.ts`: servir `worker/public/` por HTTP (lectura de
  fichero + `Content-Type` por extensión + fallback a `index.html` para rutas sin fichero exacto,
  replicando `not_found_handling = "single-page-application"` de `wrangler.toml`) (`research.md`
  §3).
- [X] T007 Crear `worker/src/server/index.ts`: servidor `http` de Node + `WebSocketServer` de
  `ws`, con el mismo enrutamiento manual que `worker/src/index.ts` (`/agent-connect`,
  `/<InstanceId>/session-init`, `/<InstanceId>/api/*`, `/admin/agents`, resto → `static.ts`).
- [X] T008 Añadir a `worker/package.json` los scripts `build:server` (`tsc` compilando
  `src/server/` a `dist/`) y `start` (`node dist/server/index.js`).

**Checkpoint**: en este punto, `npm run build:server && npm start` levanta un control plane
funcional en local — las historias de usuario pueden empezar.

---

## Phase 3: User Story 1 - Conectar el agente sin depender de la cuota de un tercero (Priority: P1) 🎯 MVP

**Goal**: el agente Rust existente, sin cambios de código, se conecta y autentica contra el nuevo
control plane exactamente igual que contra el Worker de Cloudflare.

**Independent Test**: levantar el control plane en local (Docker o `npm start`) y apuntar el
agente ya compilado a `ws://localhost:<puerto>/agent-connect` — el protocolo de reto-respuesta se
completa igual que hoy.

### Implementation for User Story 1

- [X] T009 [US1] Validado con `node dist/server/index.js` en local directamente (equivalente
  funcional a T009/T010 del Docker — el propio proceso Node es idéntico dentro o fuera del
  contenedor; T009 real "construir la imagen Docker" queda pendiente de Docker instalado en esta
  máquina de desarrollo, no bloqueante para validar el protocolo).
- [X] T010 [US1] `gastos-agent.exe` (compilado en esta sesión) apuntado a
  `ws://127.0.0.1:8788/agent-connect` — **"Autenticado ante el control plane"** en el log del
  agente, confirmado también vía `/admin/agents`. Protocolo de reto-respuesta íntegro.
- [X] T011 [US1] Checkpoint — Validaciones 1 y 2 de `quickstart.md` **contra el VPS real, en
  producción, con el dominio real** (`gastosfamiliares.example.com`, tras el despliegue de
  T015/T016). Además de un agente único, se lanzaron **10 agentes reales simultáneos** (10
  `InstanceId` distintos) contra producción — los 10 se autenticaron sin errores, sin degradación
  observable, confirmando también en la práctica el análisis de capacidad hecho con el usuario.
  **2 bugs reales encontrados y arreglados durante la validación local previa**, ambos con
  evidencia (no hipótesis) — documentados en `research.md` §9-10:
  1. **Ping-pong infinito de heartbeat**: el agente (`agent/src/main.rs`) respondía con OTRO
     heartbeat a cualquier heartbeat entrante, y el control plane (Cloudflare *y* este port)
     también lo ecoaba — bucle infinito, cientos de miles de mensajes/segundo reproducidos en
     local. Es la causa raíz probable, con evidencia real, del incidente de cuota de Durable
     Objects que motivó esta spec 034 entera. Arreglado en los 3 sitios: `agent/src/main.rs`,
     `worker/src/registry.ts` (Cloudflare, ya en producción) y `worker/src/server/registry.ts`
     (este port) — el heartbeat pasa a ser silencioso, un solo sentido.
  2. **Prefijo `api/` perdido en el gateway**: `server/index.ts` quitaba el prefijo `api/` de la
     ruta antes de reenviarla al agente (`POST /auth/login` en vez de `POST /api/auth/login`),
     rompiendo el dispatch (501 del agente). El Worker original SÍ conserva ese prefijo — arreglado
     para que coincida exactamente.

**Checkpoint**: en este punto, el agente conecta de verdad contra el nuevo control plane — la
historia 1 es funcional y verificable de forma independiente.

---

## Phase 4: User Story 2 - El acceso desde el navegador sigue funcionando igual (Priority: P1)

**Goal**: login, dashboard y landing pública funcionan exactamente igual que antes de la
migración, misma URL, mismo dominio.

**Independent Test**: con el control plane de la Fase 3 ya levantado y el agente conectado, abrir
el frontend contra él y completar un login real + una operación de negocio (listar tickets).

### Implementation for User Story 2

- [X] T012 [US2] Verificado en local con el frontend real (no un test aislado): login completo
  desde `/K...-....../login` completó el relay ECDH (`session-init`, 200) y navegó a `/dashboard`
  — `secureChannel.ts` funciona sin ningún cambio contra este control plane.
- [X] T013 [US2] Verificado junto con T012: el propio login (`POST /api/auth/login`) es una
  petición real a través de `handleGatewayRequest` — mismo resultado que contra el Worker
  (dashboard cargado con datos reales del agente). Bug real encontrado y arreglado en el camino
  (prefijo `api/` perdido, ver `research.md` §10).
- [X] T014 [US2] Checkpoint — Validación 3 de `quickstart.md` contra el VPS real: login completo
  en `https://gastosfamiliares.example.com/<InstanceId>/login` → `/dashboard`, backoffice
  real navegado (Configuración → Copias de seguridad con datos reales del agente).

**Checkpoint**: en este punto, las historias 1 y 2 funcionan juntas — el flujo completo
agente+navegador replica el comportamiento actual sin diferencias perceptibles.

---

## Phase 5: User Story 3 - Publicar sigue costando una sola acción (Priority: P2)

**Goal**: `git tag vX.Y.Z` construye y despliega el control plane en el VPS automáticamente, igual
de simple que specs/033.

**Independent Test**: publicar un tag de prueba y comprobar que el runner self-hosted del VPS
ejecuta el despliegue sin pasos manuales.

### Implementation for User Story 3

- [X] T015 [US3] Creado `.github/workflows/control-plane-deploy.yml`: disparado por
  `push.tags: ['v[0-9]+.[0-9]+.[0-9]+']` (mismo patrón que `agent-build.yml`, specs/033),
  `runs-on: self-hosted`, pasos: checkout, `npm run build:worker` (frontend), generar
  `worker/.env` desde `secrets.VPS_ADMIN_SECRET`, `docker compose build`, `docker compose up -d`
  (`contracts/deployment.md`). Diseño revisado tras encontrar que el VPS ya tenía `cloudflared`
  nativo (túnel "Pixel") — sin servicio `cloudflared` propio en `docker-compose.yml`
  (`research.md` §7).
- [X] T016 [US3] Checkpoint — Validación 4 de `quickstart.md`: tag real `v0.2.0` publicado,
  `control-plane-deploy` en verde en 1m15s en el runner self-hosted del VPS, el dominio real ya
  sirve el contenedor nuevo.

**Checkpoint**: en este punto, publicar una versión del control plane vuelve a ser una sola
acción, ahora contra el VPS propio.

---

## Phase 6: User Story 4 - Operar el control plane con confianza (Priority: P2)

**Goal**: el control plane se recupera solo ante un fallo o un reinicio del VPS, y sus logs son
consultables para diagnosticar problemas.

**Independent Test**: matar el contenedor a propósito y comprobar que Docker lo reinicia solo;
consultar `docker compose logs` y encontrar actividad reciente con detalle suficiente.

### Implementation for User Story 4

- [X] T017 [US4] Confirmado por revisión de config: `restart: unless-stopped` presente en el
  servicio `control-plane` de `worker/docker-compose.yml` (ya en T003).
- [X] T018 [US4] Confirmado por revisión de config: `logging.driver: json-file` con
  `max-size: 10m` / `max-file: 3` presente en `worker/docker-compose.yml` (ya en T003).
- [ ] T019 [US4] Checkpoint — Validaciones 5 y 6 de `quickstart.md` contra el VPS real: pendiente
  de un `docker kill` real en el VPS (requiere acceso SSH del usuario a la máquina, que no tengo)
  para confirmar el reinicio automático en vivo — la config está verificada, el comportamiento en
  vivo no.

**Checkpoint**: las 4 historias funcionan juntas — control plane autoalojado, agente conectado,
navegador sin cambios, publicación de una acción, y recuperación/observabilidad sin depender de
Cloudflare.

---

## Phase 7: Polish & Cross-Cutting Concerns

- [X] T020 [P] Confirmado: `worker/test/crypto.test.ts` sigue pasando sin cambios (6/6 tests) tras
  todo el port y los fixes de esta spec.
- [X] T021 **Decisión del usuario: retirar el modo Cloudflare por completo.** Borrados
  `worker/wrangler.toml`, `worker/src/index.ts`, `worker/src/registry.ts`,
  `worker/src/worker-env.ts`, `worker/.dev.vars.example` (el código del modo Cloudflare original
  sigue disponible en el historial de git). `worker/package.json` sin `wrangler`,
  `@cloudflare/vitest-pool-workers`, `@cloudflare/workers-types`, ni los scripts `dev`/`deploy`
  basados en `wrangler`. `worker/vitest.config.ts` migrado a vitest normal (Node), sin depender de
  `wrangler.toml` — `npm test` sigue en 6/6, `npm run typecheck` y `npm run lint` limpios (los 3
  errores de `no-explicit-any` de `crypto.ts` son preexistentes, no de esta tarea).
  **Hallazgo real durante esta tarea**: `control-plane-deploy.yml` nunca había recibido los
  binarios del agente ni `version.json` — ese ensamblado solo existía en el job `release` de
  `agent-build.yml`, publicado hasta ahora vía `wrangler deploy` como assets del Worker. Al
  retirar ese `wrangler deploy` sin más, la descarga del agente se habría roto por completo en el
  VPS (el dominio ya está cortado a él, sin fallback de Cloudflare). Corregido: `release` ahora
  publica `worker/public/downloads/` + `version.json` como artifact
  (`control-plane-release-assets`); `control-plane-deploy.yml` cambia su disparador de
  `push.tags` directo a `workflow_run` sobre `agent-build` y descarga ese artifact antes de
  `docker compose build`. `worker/README.md` reescrito para el modo autoalojado.
- [X] T022 Constitución enmendada (`2.0.0` → `2.0.1`, PATCH — aclaración, no redefinición de
  regla): la excepción del Principio V ya no cita Cloudflare Worker + Durable Object como el
  relay obligatorio, sino el control plane autoalojado de specs/034 (infraestructura propia, no de
  terceros) — el modo Cloudflare retirado en T021 no queda como alternativa documentada.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias — puede empezar de inmediato.
- **Foundational (Phase 2)**: depende de Setup (T001, la dependencia `ws`) — bloquea TODAS las
  historias de usuario.
- **US1 (Phase 3)**: depende de Foundational completo.
- **US2 (Phase 4)**: depende de Foundational completo; en la práctica se valida sobre el mismo
  control plane ya levantado en la Fase 3, pero es independientemente verificable (T012-T013 no
  dependen de que T009-T011 estén "terminadas", solo de que el server exista).
- **US3 (Phase 5)**: depende de Foundational completo (necesita el `Dockerfile`/`docker-compose`
  de Setup) — independiente de US1/US2 en cuanto a código, aunque su validación real (T016)
  presupone que el control plane ya funciona.
- **US4 (Phase 6)**: depende de Setup (T003, `docker-compose.yml`) — independiente de US1/US2/US3
  en cuanto a código.
- **Polish (Phase 7)**: depende de que todas las historias que se vayan a entregar estén
  implementadas.

### Parallel Opportunities

- T002 y T003 (Dockerfile / docker-compose.yml) son paralelas entre sí.
- T004-T007 son mayormente secuenciales (cada fichero depende conceptualmente del anterior:
  estado → lógica de registro → estático → servidor que los conecta a todos).
- T020 es paralela a cualquier otra tarea de Polish.

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1 (Setup) + Phase 2 (Foundational) → control plane funcional en local.
2. Phase 3 (US1) → el agente conecta de verdad, aunque sea solo probado en local/manualmente
   contra el VPS una vez.

### Incremental Delivery

1. Foundational → servidor Node/ws funcional, protocolo íntegro.
2. + US1 → agente conectado de verdad (resuelve el motivo original de esta spec: dejar de
   depender de la cuota de Durable Objects).
3. + US2 → navegador sin cambios perceptibles.
4. + US3 → publicar vuelve a ser una acción, contra el VPS.
5. + US4 → operable con confianza (reinicio automático, logs).

Cada incremento es demostrable por sí solo sin romper el anterior.

---

## Phase 8: Convergence

- [X] T023 Commiteado y pusheado a `main` (`f527efd`) y tag real `v0.2.1` publicado — verificación
  de extremo a extremo encontró un bug real (ver T024b): el `workflow_run` de
  `control-plane-deploy.yml` nunca llegó a dispararse porque el job `build-macos-intel` de ese
  mismo run de `agent-build` se quedó en cola indefinidamente (capacidad de runners `macos-13` de
  GitHub) y el evento `workflow_run` con `types: [completed]` espera a que el run entero termine,
  no solo a `release`. Corregido en T024b — tras el fix, deploy manual (`workflow_dispatch`) del
  commit `f527efd` confirmado en producción per FR-010/FR-011/SC-002/FR-013.
- [X] T024 Fijado `ref:` en el paso `actions/checkout` de `control-plane-deploy.yml` al commit
  exacto pasado como input (`inputs.sha`) — ver T024b, que sustituyó el disparo por `workflow_run`
  por uno explícito que ya lleva el `sha` correcto por diseño, no por inferencia del evento.
- [X] T024b (hallazgo real durante el primer despliegue en vivo bajo este pipeline, v0.2.1):
  `control-plane-deploy.yml` dependía de `workflow_run` sobre el workflow `agent-build` entero,
  que solo se considera "completed" cuando TODOS sus jobs terminan — incluido `build-macos-intel`,
  documentado como "best-effort, no bloqueante" para `release` pero que SÍ bloqueaba este
  despliegue al quedarse en cola por capacidad de GitHub. Corregido: `control-plane-deploy.yml`
  pasa a disparo puro por `workflow_dispatch` (con inputs `sha` y `agent_build_run_id`); el propio
  job `release` de `agent-build.yml` lo dispara explícitamente (`gh workflow run`) en su último
  paso, en cuanto él mismo termina, sin esperar a `build-macos-intel` en ningún momento.
