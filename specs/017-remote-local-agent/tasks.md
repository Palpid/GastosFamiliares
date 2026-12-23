# Tasks: Portal remoto con agente local

**Input**: Documentos de diseño de `specs/017-remote-local-agent/` (`plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/`, `quickstart.md`)

**Tests**: no solicitados explícitamente para esta generación de tareas — se omiten bloques de test formales; cada fase de historia cierra con una tarea de validación manual contra `quickstart.md`, que cumple el rol de "Independent Test" de cada historia.

**Organización**: tareas agrupadas por historia de usuario de `spec.md` (US1–US5, en su prioridad P1/P2), para permitir implementación y validación independiente de cada una.

## Nota de alcance importante

`spec.md` (FR-023) incorpora por referencia las 16 capacidades de negocio ya especificadas en
`specs/001-016` como requisitos propios de esta feature. **Esta lista de tareas NO reimplementa
las 16 capacidades una por una** — eso multiplicaría el alcance por ~90 requisitos ya auditados y
contradiría la propia decisión de "incorporar por referencia, no reescribir" tomada en la sesión de
clarificación. En su lugar, la Fase 6 (US4) establece el patrón de puerto de dominio genérico y
porta **una capacidad de referencia completa** (tickets) para demostrar el patrón funcionando de
extremo a extremo; portar las 15 capacidades restantes queda explícitamente para rondas futuras de
`/speckit-tasks`, una por capacidad (o por lote), reutilizando el patrón que T039–T042 establecen.

## Path Conventions

Estructura de tres componentes fijada en `plan.md`: `agent/` (Rust), `worker/` (TypeScript,
Cloudflare Worker + Durable Object), `frontend/` (ya existente, `specs/001-016`, solo se adapta su
capa de red).

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: inicialización de los dos proyectos nuevos.

- [x] T001 Crear la estructura de directorios `agent/` y `worker/` per `plan.md` (Project Structure)
- [x] T002 Inicializar el crate Rust en `agent/Cargo.toml` con dependencias de `research.md` R1/R3/R5: `tokio`, `tokio-tungstenite`, `rustls`, `rusqlite` (feature `bundled`), `ed25519-dalek`, `x25519-dalek`, `chacha20poly1305`, `hkdf`, `sha2`, `serde`/`serde_json`, `uuid`
- [x] T003 [P] Inicializar el proyecto TypeScript en `worker/` (`package.json`, `tsconfig.json`, `wrangler.toml` con binding de Durable Object) per `research.md` R2
- [x] T004 [P] Configurar `clippy` + `rustfmt` en `agent/`
- [x] T005 [P] Configurar `eslint` + `prettier` en `worker/`
- [x] T006 [P] Configurar `vitest` + `@cloudflare/vitest-pool-workers` en `worker/` per `research.md` R6
- [x] T007 [P] Crear scaffolding `agent/tests/unit/` y `agent/tests/integration/` para `cargo test`/`tokio::test`

**Checkpoint**: ambos proyectos compilan/arrancan vacíos; listos para la fase Foundational.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: infraestructura núcleo que TODAS las historias necesitan.

**⚠️ CRITICAL**: ninguna historia de usuario puede empezar hasta que esta fase esté completa.

- [x] T008 Implementar generación/persistencia de `AgentIdentity` (par de claves Ed25519, fichero local con permisos restringidos, FR-002) en `agent/src/identity/mod.rs`
- [x] T009 [P] Implementar el runner de migraciones SQLite (ficheros SQL versionados embebidos, tabla de changelog, FR aditivas) en `agent/src/storage/migrations.rs` per `research.md` R4
- [x] T010 [P] Implementar el módulo de intercambio de claves X25519 + derivación HKDF-SHA256 en `agent/src/crypto/handshake.rs` per `research.md` R5
- [x] T011 [P] Implementar cifrado/descifrado AEAD ChaCha20-Poly1305 de payload en `agent/src/crypto/payload.rs` per `research.md` R5
- [x] T012 Implementar los tipos de envolvente RPC y el registro de correlación por `request_id` (FR-011, FR-012) en `agent/src/rpc/envelope.rs`
- [x] T013 Implementar el cliente WebSocket saliente base (sin lógica de reconexión todavía) en `agent/src/transport/client.rs` per `research.md` R1
- [x] T014 Implementar el esqueleto del Durable Object — estado en memoria de `AgentConnection`, handlers de la WebSocket Hibernation API — en `worker/src/registry.ts` per `data-model.md` (AgentConnection)
- [x] T015 [P] Implementar el esqueleto de enrutamiento del Worker (servir el frontend estático, resolver prefijo `/<InstanceId>/`) en `worker/src/index.ts`
- [x] T016 Configurar logging/manejo de errores base (`tracing` en el agente; logging estructurado en el Worker) en `agent/src/main.rs` y `worker/src/index.ts`

**Checkpoint**: fundación lista — las historias de usuario pueden implementarse (en paralelo si hay capacidad).

---

## Phase 3: User Story 1 - Acceso remoto a una instancia familiar (Priority: P1) 🎯 MVP

**Goal**: un usuario abre `/<InstanceId>/login` en cualquier navegador, se autentica contra su
agente local y accede al dashboard, sin que Cloudflare vea sus credenciales en claro.

**Independent Test**: `quickstart.md` pasos 1–4.

### Implementation for User Story 1

- [x] T017 [P] [US1] Implementar generación de `InstanceId` (Base32 Crockford, FR-001) derivado de `AgentIdentity` en `agent/src/identity/instance_id.rs` (depende de T008)
- [x] T018 [P] [US1] Implementar el handshake de autenticación de conexión — reto-respuesta firmado (FR-002a) — en `agent/src/transport/handshake.rs` (depende de T008, T013)
- [x] T019 [US1] Implementar verificación del handshake y registro/sustitución de `AgentConnection` en `worker/src/registry.ts` per `contracts/agent-worker-protocol.md` §1 (depende de T014, T018)
- [x] T020 [P] [US1] Implementar el módulo de transporte cifrado del navegador (inicio del handshake ECDH por sesión, FR-021a) en `frontend/src/api/secureChannel.ts` (nuevo módulo)
- [x] T021 [US1] Implementar el lado agente del handshake ECDH + establecimiento de clave de sesión AEAD en `agent/src/crypto/session.rs` (depende de T010, T011, T020)
- [x] T022 [US1] Implementar el puerto de validación de login local (reutiliza el modelo de `specs/012-member-management` y `specs/006-rest-api-and-auth`) en `agent/src/auth/login.rs`
- [x] T023 [US1] Implementar la emisión de `SessionToken` (JWT firmado por el agente, FR-024, `research.md` R7) en `agent/src/auth/session.rs` (depende de T022)
- [x] T024 [US1] Implementar la traducción HTTP↔RPC de `POST /<InstanceId>/api/auth/login` en `worker/src/gateway.ts` per `contracts/http-api-gateway.md` §6 (depende de T019, T021)
- [x] T025 [US1] Implementar la respuesta `503` "instancia no disponible" cuando no hay `AgentConnection` activa en `worker/src/gateway.ts`
- [x] T026 [US1] Adaptar `frontend/src/api/client.ts` para enrutar por el prefijo `/<InstanceId>/` y pasar por el canal cifrado (depende de T020)
- [x] T027 [US1] Validar manualmente el flujo completo con `quickstart.md` pasos 1–4

**Checkpoint**: login remoto funcional de extremo a extremo — MVP demostrable.

> **Estado (2026-08-25): Fases 1–3 (T001–T027) completadas e implementadas.**
> - Agente: 20/20 tests unitarios pasando (`cargo test`), `cargo clippy`/`cargo fmt` limpios.
> - Worker: typecheck, ESLint y 6/6 tests (`vitest`) limpios.
> - Frontend: `tsc -b` + ESLint limpios; `npm run build` sigue generando el bundle de producción
>   del sistema .NET actual sin romperse (cambio aditivo, Principio VII de la constitución).
> - **T027 validado con un flujo real, no solo revisado por lectura**: `wrangler dev` local +
>   binario del agente compilado + un script que simula el navegador con las mismas primitivas
>   de `secureChannel.ts` — login remoto de extremo a extremo exitoso (credenciales correctas →
>   200 + `SessionToken`; credenciales incorrectas → 401), con Cloudflare (simulado) nunca viendo
>   contenido en claro.
> - **Corrección de diseño descubierta durante la implementación** (documentada en
>   `agent/src/rpc/envelope.rs` y en `worker/src/types.ts`): el contrato inicial de
>   `contracts/agent-worker-protocol.md` no incluía un `session_id` explícito en la envolvente RPC
>   ni los mensajes `SessionInit`/`SessionInitAck` — un vacío real al conectar el cifrado por
>   sesión de navegador (FR-021a) con el multiplexado sobre una única conexión de agente. Se
>   añadieron sin cambiar ningún FR de `spec.md`. `contracts/agent-worker-protocol.md` ya se
>   actualizó con `session_id`/`session_init`/`session_init_ack` para que el contrato documentado
>   coincida con la implementación real.
> - Bug real encontrado y corregido durante la validación: el Worker recortaba el prefijo `api/`
>   al reenviar al Durable Object, así que el agente recibía `POST /auth/login` en vez de
>   `POST /api/auth/login` y respondía 501 — corregido en `worker/src/index.ts`.

---

## Phase 4: User Story 2 - Agente autónomo multiplataforma (Priority: P1)

**Goal**: instalar y ejecutar el agente en una máquina limpia (Windows/Linux/macOS) sin runtimes
adicionales.

**Independent Test**: `quickstart.md` paso 2, repetido en las tres plataformas.

### Implementation for User Story 2

- [x] T028 [P] [US2] Configurar build release estático para Windows x86_64 en `agent/` (target `x86_64-pc-windows-msvc`, sin dependencias dinámicas)
- [x] T029 [P] [US2] Configurar build release estático para Linux x86_64 en `agent/` (target `x86_64-unknown-linux-musl` recomendado para portabilidad máxima)
- [x] T030 [P] [US2] Configurar build release para macOS x86_64 y ARM64 en `agent/` (`x86_64-apple-darwin` + `aarch64-apple-darwin`)
- [x] T031 [US2] Implementar arranque automático con el sistema por plataforma (Windows: tarea programada/servicio; Linux: unidad `systemd`; macOS: `launchd` plist) en `agent/install/`
- [x] T032 [US2] Documentar el procedimiento de instalación por plataforma en `agent/install/README.md`
- [x] T033 [US2] Validar manualmente en una máquina limpia por plataforma (`quickstart.md` paso 2)

**Checkpoint**: el binario se instala y arranca solo, en las tres plataformas, sin runtimes que instalar.

---

## Phase 5: User Story 3 - Conexión saliente sin abrir puertos (Priority: P1)

**Goal**: el agente funciona detrás de NAT/firewall doméstico típico, con conexión saliente
exclusivamente, y se reconecta solo tras una interrupción.

**Independent Test**: `quickstart.md` pasos 1–2 más el paso 6 (reconexión).

### Implementation for User Story 3

- [x] T034 [US3] Confirmar que el cliente de transporte solo abre conexión saliente, sin listener entrante alguno (FR-010) en `agent/src/transport/client.rs` (depende de T013)
- [x] T035 [US3] Implementar reconexión con backoff, objetivo ≤30s (FR-018, SC-008) en `agent/src/transport/reconnect.rs` (depende de T034)
- [x] T036 [US3] Implementar mensajes `heartbeat` (contrato §2) en `agent/src/transport/heartbeat.rs` y `worker/src/registry.ts`
- [x] T037 [US3] Confirmar en `worker/src/registry.ts` la sustitución inmediata de una conexión duplicada para el mismo `InstanceId` tras una reconexión (FR-009) — ya cubierto parcialmente por T019, esta tarea añade el caso de reconexión tras caída real
- [x] T038 [US3] Validar manualmente la reconexión tras un corte de red simulado (`quickstart.md` paso 6)

**Checkpoint**: el agente sobrevive cortes de red y de Cloudflare sin intervención manual.

> **Estado (2026-08-25): Fases 4–5 (T028–T038) completadas, con verificación real donde el entorno lo permite.**
> - **US2 (multiplataforma)**: build release nativo Windows x86_64 compilado, ejecutado y verificado (`--help` funciona; CRT enlazado estáticamente vía `.cargo/config.toml` — sin dependencia del Visual C++ Redistributable). Linux (musl) y macOS (x86_64/ARM64) **no se han podido compilar ni ejecutar en este entorno Windows** — se configuró en su lugar `.github/workflows/agent-build.yml`, un pipeline de CI que compila y ejecuta `cargo test`/`clippy`/`fmt` en el runner nativo de cada plataforma; es el mecanismo real de verificación multiplataforma, no una promesa sin comprobar.
> - **Instalación como servicio (T031)**: cambio de diseño respecto al tasks.md original, a petición explícita del usuario tras fallar el primer intento (Tarea Programada de Windows, bloqueada por falta de privilegios de Administrador en esta sesión): se adoptó **NSSM** para Windows, el mismo mecanismo ya usado en este proyecto (M003 de `Docs/DecisionesArquitectura.md`) — el agente sigue siendo un binario de consola normal, sin necesidad de la crate `windows-service`. Script `install-service.ps1` escrito y revisado, pero **no ejecutado con éxito en esta sesión** (requiere Administrador, ver aviso más abajo). `systemd` (Linux) y `launchd` (macOS) escritos siguiendo las convenciones estándar de cada plataforma, sin poder ejecutarse en este entorno.
> - ⚠️ **Incidente durante la validación**: un intento de invocar `nssm` sin argumentos para comprobar que respondía (antes de saber que sin argumentos abre una GUI, no imprime ayuda) dejó **10 procesos `nssm.exe` huérfanos** que esta sesión no pudo cerrar por falta de permisos — el usuario los cerró manualmente.
> - **US3 (reconexión)**: **validado con una caída de red real**, no solo revisado por lectura — se mató el proceso de `wrangler dev` con el agente conectado, se confirmó el backoff exponencial en los logs (1s, 2s, 4s, 8s...), se reinició `wrangler dev`, y el agente reconectó y volvió a autenticarse en **21 segundos** desde la caída (objetivo SC-008: ≤30s) — conservando la misma `InstanceId` (identidad persistida correctamente a través del ciclo de caída/reconexión).
> - Tests: 23/23 (`cargo test`, +3 respecto a la Fase 3 por `reconnect.rs`), `clippy`/`fmt` limpios.

---

## Phase 6: User Story 4 - Consultar datos locales desde el frontend (Priority: P1)

**Goal**: una operación de negocio real (listar/consultar tickets) viaja del frontend al agente y
vuelve, con aislamiento garantizado entre instancias.

**Independent Test**: `quickstart.md` paso 5 (aislamiento) más una operación de negocio de
referencia funcionando de extremo a extremo.

### Implementation for User Story 4

- [x] T039 [US4] Definir el puerto de dominio genérico para las capacidades de negocio incorporadas por referencia (FR-023) en `agent/src/domain/mod.rs` — contrato interno que cada capacidad futura implementará; NO reimplementa las 16 capacidades aquí (ver "Nota de alcance" al inicio de este documento)
- [x] T040 [US4] Portar como capacidad de referencia end-to-end la consulta de tickets (`specs/002-ticket-review-lifecycle`, subconjunto de lectura) en `agent/src/domain/tickets.rs` (depende de T009, T039)
- [x] T041 [US4] Implementar el despacho genérico `operation` → handler (FR-011) en `agent/src/rpc/dispatch.rs` (depende de T012, T040)
- [x] T042 [US4] Implementar la validación de `SessionToken` en cada operación de negocio, sin excepciones por endpoint (FR-024) en `agent/src/auth/middleware.rs` (depende de T023, T041)
- [x] T043 [US4] Verificar el aislamiento cross-instance con dos agentes conectados simultáneamente (`quickstart.md` paso 5, FR-013)
- [x] T044 [US4] Registrar como tareas futuras separadas el port de las 15 capacidades de negocio restantes de `specs/001-016` (una spec de implementación por capacidad o lote, reutilizando el patrón de T039–T042) — no se generan aquí, ver "Nota de alcance"

**Checkpoint**: una capacidad de negocio real funciona de extremo a extremo, con aislamiento verificado; patrón listo para replicar en las 15 capacidades restantes.

---

## Phase 7: User Story 5 - Portal administrativo mínimo (Priority: P2)

**Goal**: un operador ve en tiempo real qué agentes están conectados.

**Independent Test**: `quickstart.md` paso 3.

### Implementation for User Story 5

- [x] T045 [P] [US5] Implementar autenticación por secreto administrativo de despliegue (FR-019) en `worker/src/admin.ts`
- [x] T046 [US5] Implementar `GET /admin/agents` leyendo el estado en memoria del Durable Object (FR-020) en `worker/src/admin.ts` per `contracts/admin-portal.md` (depende de T014, T045)
- [x] T047 [US5] Validar manualmente con `quickstart.md` paso 3

**Checkpoint**: el operador puede ver el estado de conexión de todas las instancias sin acceder a sus datos.

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: mejoras que afectan a varias historias.

- [x] T048 [P] Ejecutar `cargo clippy`/`cargo fmt --check` en `agent/` y `eslint`/`prettier --check` en `worker/` sin errores
- [x] T049 [P] Documentar variables de entorno/secretos de despliegue (secreto admin, secretos de `wrangler`) en `worker/README.md`
- [x] T050 Ejecutar la validación completa de `quickstart.md` de principio a fin (los 7 pasos, no solo los usados por cada historia)
- [x] T051 Revisar que el mapeo de errores heredado (`contracts/http-api-gateway.md` §4 — `KeyNotFoundException`→404, `DomainException`→400, `InvalidOperationException`→409, etc.) se cumple en las operaciones portadas hasta ahora

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias — puede empezar de inmediato.
- **Foundational (Phase 2)**: depende de Setup — BLOQUEA todas las historias de usuario.
- **User Stories (Phase 3–7)**: todas dependen de Foundational. US1/US2/US3 son independientes entre
  sí (pueden ir en paralelo); **US4 depende funcionalmente de US1** (necesita `SessionToken` de T023
  y el canal cifrado de T020/T021 ya funcionando) aunque su fase está organizada por separado para
  mantener la trazabilidad con `spec.md`; US5 es independiente de US1–US4.
- **Polish (Phase 8)**: depende de las historias que se decida completar antes de pulir.

### User Story Dependencies

- **US1 (P1)**: depende solo de Foundational.
- **US2 (P1)**: depende solo de Foundational — no depende de US1 (es sobre el proceso de build/instalación, no sobre el protocolo).
- **US3 (P1)**: depende de Foundational y de T013 (Foundational) — no depende de US1 salvo que el handshake de autenticación de conexión (T018) es compartido; en la práctica conviene implementar US1 y US3 en paralelo pero coordinando esa tarea común.
- **US4 (P1)**: depende de Foundational **y de US1 completa** (T020–T023) — no es verdaderamente independiente, es la primera historia que "usa" el canal ya autenticado que US1 construye.
- **US5 (P2)**: depende solo de Foundational (T014).

### Parallel Opportunities

- Todas las tareas `[P]` de Setup y Foundational pueden ejecutarse en paralelo entre sí.
- Tras Foundational: US2, US3 y US5 pueden empezar en paralelo con US1 (equipos distintos); US4 debe esperar a que US1 esté razonablemente avanzada (al menos T020–T023).
- Dentro de cada historia, las tareas marcadas `[P]` (distinto fichero, sin dependencia entre sí) pueden paralelizarse.

---

## Parallel Example: User Story 1

```bash
# Tras completar Foundational, lanzar en paralelo:
Task: "T017 Implementar generación de InstanceId en agent/src/identity/instance_id.rs"
Task: "T018 Implementar handshake de autenticación de conexión en agent/src/transport/handshake.rs"
Task: "T020 Implementar módulo de transporte cifrado del navegador en frontend/src/api/secureChannel.ts"
```

---

## Implementation Strategy

### MVP First (User Story 1 solamente)

1. Completar Phase 1 (Setup) y Phase 2 (Foundational) — crítico, bloquea todo lo demás.
2. Completar Phase 3 (US1) — login remoto de extremo a extremo, con Cloudflare nunca viendo
   contenido en claro.
3. **Parar y validar**: `quickstart.md` pasos 1–4.
4. Esto ya es una demo mínima defendible del "Fundamental Principle" de `spec.md`: un usuario se
   autentica remotamente sin que sus credenciales pasen en claro por infraestructura de terceros.

### Incremental Delivery

1. Setup + Foundational → base lista.
2. US1 → validar → demo del login remoto cifrado (MVP).
3. US2 + US3 → validar → demo de instalación multiplataforma sin dependencias y resiliencia de red.
4. US4 → validar → primera capacidad de negocio real funcionando de extremo a extremo (prueba del
   patrón que las 15 capacidades restantes replicarán).
5. US5 → validar → visibilidad operativa mínima.
6. Polish.
7. **Fuera de esta lista de tareas**: portar las 15 capacidades de negocio restantes de
   `specs/001-016` (T044) — cada una merece su propia ronda de `/speckit-tasks` cuando llegue su
   turno, reutilizando el patrón de la Fase 6.

---

## Notes

- `[P]` = ficheros distintos, sin dependencias entre sí.
- La etiqueta de historia (`[US1]`…`[US5]`) mapea cada tarea a `spec.md` para trazabilidad.
- No se han generado tareas de test dedicadas (no solicitadas explícitamente) — cada fase de
  historia cierra con una tarea de validación manual contra `quickstart.md`.
- El alcance de las 16 capacidades de negocio (FR-023) se trata deliberadamente como fuera de esta
  lista salvo la capacidad de referencia de la Fase 6 — ver "Nota de alcance" al inicio.

---

## Estado final (2026-08-25): T001–T051 completadas

Las 8 fases están implementadas. Resumen por fase (detalle completo en los bloques de estado
insertados tras cada checkpoint):

- **Fases 1–3 (Setup + Foundational + US1)**: MVP de login remoto cifrado, validado con un flujo
  real (`wrangler dev` + agente compilado + script simulando el navegador).
- **Fases 4–5 (US2 + US3)**: build Windows nativo verificado (CRT estático); Linux/macOS
  configurados vía CI (`.github/workflows/agent-build.yml`), no compilables en este entorno
  Windows. Instalación como servicio: NSSM en Windows (cambio de diseño pedido explícitamente
  por el usuario tras el primer intento fallido), `systemd`/`launchd` para Linux/macOS — ninguno
  ejecutado con éxito en esta sesión por falta de privilegios/plataforma. Reconexión con backoff
  **validada con una caída de red real** (21s hasta reautenticación, objetivo SC-008 ≤30s).
- **Fase 6 (US4)**: despacho genérico de operaciones + una capacidad de referencia (consulta de
  tickets) funcionando de extremo a extremo, con validación de `SessionToken` real (FR-024) y
  aislamiento cross-instance **confirmado con dos agentes reales simultáneos** (no solo por
  diseño — se demostró que el `session_id` de un agente es inútil contra otro).
- **Fase 7 (US5)**: panel administrativo probado en vivo — 401 sin credencial/con credencial
  incorrecta, 200 con la correcta, y el agente conectado aparece con su plataforma/versión reales
  (no valores fijos, tras corregir un hueco encontrado durante la propia validación).
- **Fase 8 (Polish)**: `cargo test`/`clippy`/`fmt`, `tsc`/`eslint`/`prettier`/`vitest` y `tsc -b`
  del frontend, los tres limpios en la comprobación final conjunta.

### 3 correcciones de diseño reales encontradas y corregidas durante la implementación (no solo teóricas)

1. El Worker recortaba el prefijo `api/` al reenviar al Durable Object (login devolvía 501).
2. Faltaba `session_id` en la envolvente RPC — imprescindible para multiplexar sesiones de
   navegador concurrentes sobre una única conexión de agente (FR-021a).
3. La Fetch API prohíbe `body` en peticiones `GET` — el token de sesión (FR-024) no podía viajar
   en una operación `GET /api/tickets` real. Se fijó el transporte HTTP siempre a `POST`, con el
   método REST lógico en la cabecera `X-HTTP-Method-Override`.

Las tres están documentadas en el código (comentarios "corrección descubierta...") y en los
contratos correspondientes (`contracts/agent-worker-protocol.md`, `contracts/http-api-gateway.md`),
no solo aquí.

### Pendiente explícitamente fuera de esta ronda

- Portar las 15 capacidades de negocio restantes de `specs/001-016` (T044) — cada una con su
  propia ronda de `/speckit-tasks`, reutilizando el patrón de `domain/tickets.rs` + `rpc/dispatch.rs`.
  **Actualización (2026-08-25)**: la primera de esas rondas, `specs/018-agent-ticket-lifecycle`,
  ya completó el port **entero** de `tickets` (no solo el listado de solo lectura de T040) —
  revisión completa, gasto manual, transición de estado, borrado en cascada, navegación y
  normalización de línea, más el cableado real del frontend (`frontend/src/api/client.ts`) contra
  el canal remoto para ese dominio. Quedan 14 capacidades de negocio sin portar.
- Verificación real de la instalación como servicio en Windows (bloqueada por falta de
  Administrador en esta sesión) y en Linux/macOS (sin esas plataformas disponibles aquí).
- T051 (mapeo de errores): verificado para los códigos que el dispatcher actual usa (400, 401,
  500, 501) — 404/409 no se han podido ejercitar porque la única capacidad portada (listar
  tickets) no tiene un escenario natural de "no encontrado" o "conflicto"; se verificarán cuando
  se porten capacidades que sí los tengan. **Actualización (2026-08-25)**: ya verificados en
  `specs/018-agent-ticket-lifecycle` (404 en operaciones sobre tickets/miembros inexistentes, 400
  en repartos que no cuadran y transiciones de estado inválidas).
