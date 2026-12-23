# Implementation Plan: Control plane autoalojado en VPS propio

**Branch**: `034-agent-self-hosted-control-plane` | **Date**: 2026-08-27 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/034-agent-self-hosted-control-plane/spec.md`

## Summary

Sustituir el control plane de Cloudflare (Worker + Durable Object, specs/017) por un proceso
Node.js/TypeScript autoalojado, empaquetado en Docker, corriendo en el VPS OVH del usuario junto a
un contenedor `cloudflared` que lo expone en el dominio ya existente sin abrir puertos. Se
reutiliza casi literalmente el código ya existente en `worker/src/` (protocolo, crypto, gateway) —
el único cambio real es sustituir las primitivas específicas de Cloudflare (Durable Object,
Hibernation API, `env.ASSETS`) por sus equivalentes en un proceso Node persistente normal. El
pipeline de publicación (`git tag` → build → deploy) se mantiene igual en espíritu que
specs/033, corriendo en un runner self-hosted de GitHub Actions instalado en el propio VPS.

## Technical Context

**Language/Version**: TypeScript/Node.js 22 (nuevo control plane — mismo lenguaje que
`worker/src/` ya usa, reutilizado casi literalmente; ver `research.md` §1). Sin cambios en el
agente Rust ni en el frontend React.

**Primary Dependencies**: `ws` (servidor WebSocket, nuevo), `node:http`/`node:crypto` (nativos,
sin dependencias nuevas para el gateway HTTP ni la verificación criptográfica — `research.md`
§1-2). Docker + Docker Compose (infraestructura, no dependencia de código). `cloudflare/cloudflared`
(imagen oficial, ya usada por el usuario para este dominio).

**Storage**: ninguna — el estado de conexión vive en memoria del proceso (`Map`), igual de efímero
que hoy (ver `data-model.md`). Sin base de datos ni fichero persistido nuevo.

**Testing**: `vitest` ya presente en `worker/` (tests existentes de `registry.ts`/`crypto.ts`
deben seguir pasando tras el port, ajustados a las nuevas primitivas de `ws` en vez de las de
Durable Object). Validación end-to-end manual vía `quickstart.md` (igual que specs/033 — un
despliegue Docker real no es razonablemente unit-testeable sin infraestructura real).

**Target Platform**: VPS Linux del usuario (OVH), Docker + Docker Compose. Runner self-hosted de
GitHub Actions instalado en esa misma máquina para el pipeline de publicación.

**Project Type**: Web application existente — esta feature sustituye la pieza de infraestructura
de hosting del control plane (dentro de `worker/`), sin tocar `agent/` ni `frontend/` salvo el
paso de build ya existente (`npm run build:worker`, specs/033), reutilizado tal cual.

**Performance Goals**: sin cambios respecto a hoy — mismo volumen de uso real (una familia, pocos
agentes conectados); el objetivo explícito de esta spec es *dejar de depender* de una cuota de
terceros, no escalar más.

**Constraints**: sin datos que migrar (confirmado, `research.md`). El acceso real al VPS
(instalación del runner, credenciales del túnel) requiere al usuario — no automatizable desde
este entorno (mismo tipo de límite que los secrets de Cloudflare en specs/033).

**Scale/Scope**: un único VPS, dos contenedores (`control-plane`, `cloudflared`), sin necesidad de
orquestación multi-nodo.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **Principio V (un solo proceso, sin dependencias externas de runtime)**: esta spec **reduce**
  la dependencia de infraestructura externa respecto a la excepción ya documentada para
  specs/017 (Cloudflare Worker + Durable Object) — el control plane pasa a correr en
  infraestructura propia del usuario. No se considera una excepción nueva; ver nota de
  gobernanza en `research.md` §8 (se sugiere una enmienda futura no bloqueante para reflejar
  esto en el Sync Impact Report). **PASS**.
- **Principio VII (cambio mínimo, extender contratos)**: se reutiliza el código de protocolo ya
  existente (`worker/src/types.ts`, `crypto.ts`, lógica de `registry.ts`) en vez de reescribir
  desde cero; el contrato de red no cambia en absoluto (`contracts/protocol-unchanged.md`); el
  pipeline de publicación sigue el mismo patrón de "una sola acción" ya validado en specs/033.
  **PASS**.
- **Dependencias** (sección "Dependencias" de la constitución): `ws` es la única dependencia de
  código nueva, justificada por no existir ya en el stack un servidor WebSocket para Node
  (`research.md` §2); se descarta explícitamente añadir un framework HTTP completo. **PASS**.
- **Principios I–IV, VI** (arquitectura hexagonal .NET, Dapper, TDD xUnit, config en BD): no
  aplican — esta feature no toca `src/`/`tests/` .NET. **N/A**.
- Sin violaciones que requieran entrada en Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/034-agent-self-hosted-control-plane/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── protocol-unchanged.md    # confirma que agent-worker-protocol.md/http-api-gateway.md
│   │                             # de specs/017 siguen vigentes sin cambios
│   └── deployment.md            # disparador, atomicidad, reinicio, logs
└── tasks.md             # Phase 2 output (/speckit-tasks — no creado por este comando)
```

### Source Code (repository root)

```text
worker/                          # se reestructura: pasa de "solo Cloudflare Worker" a también
│                                 # contener el control plane autoalojado
├── src/                         # EXISTENTE, reutilizado: types.ts, crypto.ts — sin cambios;
│   │                             # registry.ts/index.ts se leen como referencia para portar su
│   │                             # lógica (no se eliminan — el modo Cloudflare puede coexistir
│   │                             # como alternativa de despliegue, decisión de tasks.md)
│   └── server/                  # NUEVO — control plane Node/ws (Fase de tasks.md concreta la
│                                 # estructura exacta de ficheros)
├── public/                      # EXISTENTE (specs/033) — build del frontend, se copia dentro
│                                 # de la imagen Docker igual que hoy se sube a Cloudflare
├── Dockerfile                    # NUEVO — build multi-stage (research.md §4)
├── docker-compose.yml            # NUEVO — servicios control-plane + cloudflared
└── package.json                  # EXTENDIDO — nueva dependencia `ws`, nuevos scripts de build

.github/workflows/
└── control-plane-deploy.yml      # NUEVO (o extensión del patrón de agent-build.yml) — job en
                                    # runner self-hosted, disparado por el mismo tipo de tag
```

**Structure Decision**: se mantiene todo dentro de `worker/` (ya es el directorio del control
plane) en vez de crear un directorio nuevo de primer nivel — coherente con el Principio VII
(extender la estructura existente). El modo de despliegue a Cloudflare (specs/033) no se borra en
esta fase de planificación — su retirada explícita, si procede, es una decisión de `tasks.md`, no
algo que este plan de por sí.

## Complexity Tracking

*Sin violaciones — tabla no aplica.*
