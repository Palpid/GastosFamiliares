# Implementation Plan: Portal remoto con agente local

**Branch**: `017-remote-local-agent` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/017-remote-local-agent/spec.md`

## Summary

Sustituir el despliegue self-hosted actual (.NET, `specs/001-016`) por un agente local en Rust
(binario único, sin runtimes externos) que expone las 16 capacidades de negocio ya especificadas,
accesible desde cualquier navegador a través de un frontend estático servido en Cloudflare y un
relay (Worker + Durable Object) que enruta peticiones por `InstanceId` sin nunca ver contenido en
claro (cifrado de extremo a extremo, clave efímera por conexión vía ECDH) ni almacenar datos de
negocio. El enfoque técnico: el Worker traduce cada petición HTTP `/<InstanceId>/api/...` del
frontend en un mensaje RPC correlacionado que reenvía por el WebSocket saliente ya establecido por
el agente, y traduce la respuesta de vuelta a HTTP — preservando casi sin cambios el contrato REST
ya documentado en `specs/006-rest-api-and-auth` (incorporado por FR-023).

## Technical Context

**Language/Version**: Rust (agente, edición 2021, toolchain estable — FR-014) + TypeScript (Worker/Durable Object en Cloudflare — ver Decisión R2 en research.md, no mandatado por la spec pero necesario para el control plane) + el stack frontend ya existente (React 19/TS/Vite, sin cambios de lenguaje)

**Primary Dependencies**: tokio + tokio-tungstenite + rustls (agente); rusqlite bundled (persistencia); ed25519-dalek + x25519-dalek + ChaCha20-Poly1305 (criptografía); Cloudflare Workers + Durable Object con WebSocket Hibernation API (control plane) — ver research.md Decisiones R1, R2, R3, R5

**Storage**: SQLite local embebida en el binario del agente (sin base de datos central en Cloudflare — FR-007); continuidad con el motor ya usado por el sistema .NET actual (Principio II de la constitución) — ver research.md Decisión R3 para el binding Rust concreto

**Testing**: cargo test + tokio::test (agente); vitest + @cloudflare/vitest-pool-workers (Worker/Durable Object) — ver research.md Decisión R6

**Target Platform**: Agente — Windows x86_64, Linux x86_64, macOS x86_64, macOS ARM64 (FR-016); Worker/Durable Object — red edge de Cloudflare; Frontend — activos estáticos servidos desde Cloudflare (FR-005)

**Project Type**: Sistema distribuido de tres componentes (agente nativo + control plane serverless + frontend estático) — no encaja en las opciones de plantilla "single project" ni "web application" clásicas; ver Project Structure más abajo para la estructura real adoptada

**Performance Goals**: Reconexión del agente en ≤30s tras una interrupción (SC-008); sin objetivo de latencia end-to-end explícito en la spec — NEEDS CLARIFICATION solo si `/speckit-tasks` necesita un SLA de latencia por operación RPC; no bloqueante para este plan (ver research.md nota en R5)

**Constraints**: Cloudflare MUST NOT ver contenido en claro en ningún momento (FR-021); el agente MUST ser un único ejecutable sin runtimes externos (FR-015); sin base de datos central en Cloudflare (FR-007); el registro MUST soportar cientos de agentes concurrentes sin degradación (FR-009, SC-011)

**Scale/Scope**: Cientos (100–999) de agentes conectados simultáneamente en esta Fase 1 (aclarado en sesión de clarificación); 16 capacidades de negocio incorporadas por referencia (FR-023) más el contrato de conectividad propio de esta spec (FR-001–FR-024)

**Notas de investigación adicionales**: migraciones de esquema del agente vía ficheros SQL versionados embebidos (research.md R4, mismo espíritu que Evolve en el sistema .NET); mecanismo de sesión de aplicación post-login resuelto como JWT firmado y validado únicamente por el agente (research.md R7, resuelve la Assumption abierta de `spec.md`).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Constitución vigente: `.specify/memory/constitution.md` v2.0.0 (enmendada 2026-08-25 específicamente para esta feature).

| Principio | Resultado | Nota |
|---|---|---|
| I. Arquitectura hexagonal en 4 proyectos .NET | **N/A a este plan** | La propia constitución (subsección "Transición arquitectónica en curso") declara que este principio solo rige el código .NET vigente y que deliberadamente no se reescribe para Rust hasta que exista una enmienda futura con código real que auditar. Este plan no puede violarlo porque no aplica a la superficie que planifica. |
| II. Dapper + SQLite, sin ORM, migraciones aditivas | **Alineado por elección propia (no exigido literalmente, pero se mantiene su espíritu)** | El agente Rust usa SQLite (continuidad con el motor actual) con SQL explícito (sin ORM tipo Diesel/SeaORM) y migraciones aditivas versionadas — ver research.md Decisión R3 y data-model.md. |
| III. Proveedores de IA data-driven | **Aplica a la capacidad incorporada de `specs/015-ai-vision-and-text-services`** | No es objeto directo de este plan de conectividad, pero cualquier implementación futura de esa capacidad dentro del agente deberá mantener el catálogo data-driven — anotado como restricción heredada, no una tarea de este plan. |
| IV. TDD con xUnit/NSubstitute | **N/A a este plan** | Mismo razonamiento que el Principio I — la constitución difiere las convenciones de testing Rust a una enmienda futura. Este plan fija su propia convención de testing en research.md Decisión R6, coherente con el ecosistema Rust/TypeScript, no con xUnit. |
| V. Un solo proceso, sin dependencias externas obligatorias | **Excepción documentada aplicable (PASS)** | La constitución v2.0.0 registra explícitamente la excepción para `specs/017-remote-local-agent`: Cloudflare es una dependencia externa obligatoria aprobada para esta arquitectura de destino, siempre que el agente en la máquina del cliente siga siendo un único binario sin runtimes que instalar (FR-015) y los datos de negocio no residan en Cloudflare (FR-003). Este plan cumple ambas condiciones. |
| VI. Configuración operativa en BD con hot-reload, secretos fuera de config en claro | **Alineado por elección propia** | No existe el mecanismo `AppSettings`/`ISettingsProvider` .NET, pero el espíritu (secretos nunca en texto plano versionado) se traslada: la identidad criptográfica del agente (FR-002) y el secreto administrativo del portal (FR-019) MUST persistir fuera del repositorio, en ficheros locales generados en tiempo de ejecución — ver data-model.md. |
| VII. Cambio mínimo necesario; extender contratos, no romperlos | **PASS, con ruptura explícita y documentada** | FR-024 rompe conscientemente el comportamiento heredado de `specs/006-rest-api-and-auth` (corrige el hueco de autorización) — la propia spec lo declara como decisión explícita de la sesión de clarificación, satisfaciendo la exigencia del Principio VII de que una ruptura de contrato debe ser explícita, no incidental. |

**Resultado global: PASS.** No hay violaciones sin justificar; la única excepción real (Principio V) está pre-aprobada en la constitución antes de este plan, no inventada aquí.

## Project Structure

### Documentation (this feature)

```text
specs/017-remote-local-agent/
├── plan.md              # This file ($speckit-plan command output)
├── research.md          # Phase 0 output ($speckit-plan command)
├── data-model.md        # Phase 1 output ($speckit-plan command)
├── quickstart.md        # Phase 1 output ($speckit-plan command)
├── contracts/           # Phase 1 output ($speckit-plan command)
│   ├── agent-worker-protocol.md
│   ├── http-api-gateway.md
│   └── admin-portal.md
├── checklists/
│   └── requirements.md
└── tasks.md              # Phase 2 output ($speckit-tasks command - NOT created by $speckit-plan)
```

### Source Code (repository root)

Ningún proyecto canónico de la plantilla (single-project / web-application / mobile+API) encaja
tal cual: esta feature son **tres componentes desplegables por separado** (agente nativo, control
plane serverless, frontend estático) que se comunican por un protocolo propio, no por una API REST
convencional cliente-servidor de dos capas. Estructura adoptada:

```text
agent/                        # NUEVO — agente Rust (FR-014, FR-015)
├── Cargo.toml
├── src/
│   ├── main.rs                # arranque, carga de identidad, bucle de conexión
│   ├── identity/               # generación/persistencia de la identidad criptográfica (FR-002)
│   ├── transport/               # cliente WebSocket saliente, reconexión con backoff (FR-010, FR-018)
│   ├── crypto/                    # ECDH efímero (FR-021a), AEAD de payload (FR-021), firma reto-respuesta (FR-002a)
│   ├── rpc/                        # correlación request_id, timeouts (FR-011, FR-012)
│   ├── auth/                        # validación de credenciales locales, emisión/validación de sesión (FR-004, FR-024)
│   ├── domain/                       # puertos hacia las 16 capacidades incorporadas (FR-023) — cada una se
│   │                                 # implementa como su propia sub-feature futura, reutilizando specs/001-016
│   └── storage/                       # SQLite local (rusqlite), migraciones versionadas aditivas
└── tests/
    ├── unit/
    └── integration/

worker/                        # NUEVO — Cloudflare Worker + Durable Object (control plane, FR-005–FR-009, FR-019–FR-020)
├── wrangler.toml
├── src/
│   ├── index.ts                 # entrypoint HTTP, sirve el frontend estático (FR-005)
│   ├── registry.ts               # Durable Object: registro de conexiones de agentes (FR-008, FR-009)
│   ├── gateway.ts                 # traducción HTTP ↔ RPC por InstanceId (FR-006, FR-011, FR-012, FR-013)
│   └── admin.ts                    # endpoints del portal administrativo (FR-019, FR-020)
└── test/

frontend/                      # YA EXISTENTE (specs/001-016) — reutilizado sin cambio de stack
└── src/api/                    # cliente HTTP existente; solo cambia la base URL/prefijo (/<InstanceId>/api/...),
                                  # no el contrato de cada endpoint (preservado vía FR-023)
```

**Structure Decision**: monorepo de tres componentes desplegables por separado (`agent/`, `worker/`,
`frontend/` ya existente), sin capa compartida de build entre Rust y TypeScript. `frontend/` no se
reestructura — solo se adapta su capa de acceso a red para pasar por el prefijo `/<InstanceId>/`
del Worker en vez de servirse desde el mismo proceso que la API (que es como funciona hoy en el
sistema .NET, ver Principio V de la constitución, sección "Arquitectura").

## Constitution Check (post-diseño)

Tras completar `research.md`, `data-model.md`, `contracts/` y `quickstart.md`, se repite la
verificación: ninguna decisión de diseño introduce una dependencia externa obligatoria adicional
más allá de Cloudflare (ya excepcionada), ni reintroduce el hueco de autorización que FR-024
corrige (`SessionToken` en `data-model.md` se valida exclusivamente en el agente, en todos los
endpoints, sin excepción), ni almacena datos de negocio fuera del cliente (`AgentConnection` y
`RemoteRequest` son efímeras por diseño, ver `data-model.md`). **Resultado: PASS, sin cambios
respecto a la evaluación previa al diseño.**

## Complexity Tracking

*No hay violaciones de la Constitution Check que requieran justificación en esta tabla — la única
excepción (Principio V) ya está pre-aprobada como enmienda constitucional antes de este plan, no
como una desviación ad-hoc de este plan.*
