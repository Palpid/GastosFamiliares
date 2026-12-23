# Research: Ciclo de vida completo de tickets a través del agente remoto

No quedan `NEEDS CLARIFICATION` en `spec.md` ni en `plan.md`. Este documento resuelve las
decisiones técnicas concretas necesarias para el diseño (Phase 1), todas ellas derivadas de código
ya existente (backend .NET, agente Rust de `specs/017-remote-local-agent`) — no hay tecnología
nueva que evaluar.

## R1 — Despacho de operaciones con parámetro variable en la ruta

**Decisión**: extender `rpc::dispatch::dispatch` para reconocer, además del *match* exacto ya
existente (`"GET /api/tickets"`, `"POST /api/auth/login"`), un segundo nivel de *match* por
prefijo + sufijo cuando la operación contiene un id de ticket: `operation.strip_prefix("GET /api/tickets/")`
seguido de parsear el resto como `{id}`, `{id}/review`, `{id}/status`, `{id}/image`, o el propio
sufijo `ids` / `normalize` (sin id). Se resuelve con un `match` sobre `(método, segmentos_de_ruta)`
ya separados, no con expresiones regulares — coherente con la simplicidad ya usada en
`worker/src/index.ts` (`REGEXP` solo a nivel de Worker, no dentro del agente).

**Rationale**: el contrato ya fijado (`contracts/http-api-gateway.md` §1) exige que `operation` sea
literalmente `"<MÉTODO> <ruta-REST-con-id-real>"` — el Worker es agnóstico a esto y no puede
resolverlo por el agente. Cambiarlo exigiría tocar `worker/registry.ts` (fuera de alcance,
funciona ya para T040) o el contrato ya validado en producción (Fase 3). Parsear en el agente es la
opción de menor superficie de cambio.

**Alternatives considered**:
- Regex en Rust (`regex` crate): añade una dependencia nueva solo para un *matching* que un
  `split('/')` + `match` resuelve sin ambigüedad — rechazado por la convención de dependencias
  mínimas del proyecto (`Dependencias` de la constitución).
- Cambiar el contrato para que el Worker envíe el id por separado del `operation` (p. ej. un campo
  `path_params` en la envolvente RPC): reabriría `contracts/agent-worker-protocol.md`, ya usado en
  producción desde la Fase 3 — descartado por el Principio VII (extender, no romper).

## R2 — Esquema de almacenamiento de líneas, repartos y catálogo

**Decisión**: replicar en SQLite el mismo modelo relacional que ya usa el backend .NET (`Ticket` 1—N
`TicketLine`, `Ticket` 1—N `ExpenseSplit`, `Ticket` 1—N `ContributionSplit`, `GenericArticle` 1—N
`ArticleEquivalence`), con los mismos nombres de campo en `snake_case` (convención SQL ya usada en
`V1`/`V2` del agente) mapeando 1:1 los `camelCase` de los DTOs .NET. `ExpenseSplit`/
`ContributionSplit` referencian un `member_id` — **corrección descubierta al implementar**: no
hace falta crear una tabla `members` nueva, `agent/migrations/V1__initial_schema.sql` ya la creó
(T008 de `specs/017-remote-local-agent`, subconjunto mínimo para el login local:
`id`/`username`/`password_hash`/`role`/`is_active`); esta feature solo la referencia por `id`, sin
duplicarla ni añadirle columnas que no tenía en su diseño original.

**Rationale**: mantiene la promesa de "misma capacidad de negocio, canal nuevo" (spec Assumptions) —
ningún cambio de modelo de datos respecto al ya validado en producción por el sistema .NET.

**Alternatives considered**:
- Desnormalizar repartos como JSON embebido en la fila de `tickets` (evitar tablas nuevas): roto
  frente a FR-001 (sustitución completa por reparto) y a la necesidad de filtrar por `member_id` en
  features futuras (informes, dashboard) — rechazado.

## R3 — Serialización de la imagen del ticket sobre el canal cifrado

**Decisión**: cuando `GET /api/tickets/{id}/image` se invoca contra un ticket con `image_path` no
nulo, el agente lee el fichero y devuelve sus bytes codificados en Base64 dentro de un JSON
`{ "content_type": "...", "data_base64": "..." }`, cifrado igual que cualquier otra respuesta RPC
(el transporte del agente es JSON de extremo a extremo, `contracts/agent-worker-protocol.md`, no
hay un canal binario aparte). El caso — más frecuente en esta ronda — de un ticket sin imagen
(todos los creados vía `POST /api/tickets` de esta feature, porque `specs/001-ticket-capture-vision`
aún no está portada) responde `404` explícito, igual que hoy en self-hosted (FR-008 de `specs/002`).

**Rationale**: no reabre el contrato de transporte (que ya es JSON+cifrado por diseño, no HTTP
binario) y resuelve el caso realista de esta ronda (tickets sin imagen) sin necesitar cambiarlo.

**Alternatives considered**:
- Servir la imagen sin cifrar por una ruta HTTP aparte en el Worker: violaría FR-021 (cifrado de
  extremo a extremo) de `specs/017-remote-local-agent` — descartado sin más análisis.
- Diferir esta operación entera a cuando se porte `specs/001-ticket-capture-vision` (que sí crea
  tickets con imagen): rechazado — FR-008 de `specs/002` exige que la ruta exista y responda
  correctamente incluso sin imagen; dejarla sin implementar sería un hueco de contrato con el
  frontend, que sí la invoca (`frontend/src/api/client.ts`, `tickets.getImage`).

## R4 — Autorización de las operaciones de escritura

**Decisión**: todas las operaciones de esta capacidad pasan por `require_session` exactamente igual
que `GET /api/tickets` en T041/T042 — sin distinción de rol por ahora. El hueco conocido y
documentado (Member.Permissions/Type sin aplicación efectiva, `specs/006-rest-api-and-auth`
auditoría) no se agrava ni se corrige aquí, tal como fija la sección "Assumptions" de `spec.md` —
mismo comportamiento (o ausencia de granularidad) que el canal self-hosted hoy.

**Rationale**: FR-024 de `specs/017-remote-local-agent` ya fijó "sesión válida obligatoria, sin
excepciones por endpoint" como el techo de autorización de esta fase de la migración; ampliar ese
alcance es una decisión de negocio explícita fuera del scope de un simple port de capacidad.
