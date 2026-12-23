# Implementation Plan: Publicación y distribución de versiones del agente

**Branch**: `033-agent-release-distribution` | **Date**: 2026-08-25 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/033-agent-release-distribution/spec.md`

## Summary

Extender el workflow de CI ya existente (`agent-build.yml`) con un job `release` que se dispara al
empujar un tag `vX.Y.Z`: espera a que las 4 combinaciones de plataforma compilen con éxito
(atomicidad), publica los 4 binarios y un `version.json` como activos estáticos del Worker
(`worker/public/downloads/`, `worker/public/version.json` — no GitHub Releases, porque el repo es
privado y eso rompería la descarga pública sin login), y despliega el Worker con `wrangler deploy`.
En el frontend, se añade un nuevo modo de build de Vite (`--mode worker`) que hace que la ruta raíz
sin `InstanceId` muestre una landing pública nueva (`LandingPage.tsx`) en vez del login existente,
sin afectar al build self-hosted .NET que sigue usando esa misma ruta raíz para el login real.

## Technical Context

**Language/Version**: TypeScript 5 (Worker + frontend, sin cambios), Rust (agente, sin cambios de
lenguaje — solo se reutiliza el build ya existente), YAML (GitHub Actions).

**Primary Dependencies**: `wrangler` (ya presente en `worker/`, deploy vía CLI), Vite (ya presente
en `frontend/`, nuevo `--mode worker`), `actions/download-artifact` (ya usado el patrón gemelo
`actions/upload-artifact` en `agent-build.yml`). No se introduce ninguna dependencia de runtime
nueva ni en el agente ni en el Worker.

**Storage**: activos estáticos del Worker (`worker/public/downloads/*`, `worker/public/version.json`)
servidos vía el binding `ASSETS` ya existente. Sin base de datos ni KV/R2 nuevos (ver
`research.md` §1 y §4 para por qué se descartan GitHub Releases y R2).

**Testing**: `cargo test`/`clippy`/`fmt` ya presentes en `agent-build.yml` (sin cambios en el job
`build`); el job `release` nuevo se valida manualmente vía `quickstart.md` (un workflow de CI no es
razonablemente unit-testeable sin un runner real). `npm run typecheck`/`lint` existentes en
`frontend/` cubren el nuevo `LandingPage.tsx`.

**Target Platform**: Cloudflare Workers (edge, ya desplegado en dev vía `wrangler dev` en esta
sesión) para el Worker; GitHub Actions (`windows-latest`, `ubuntu-latest`, `macos-13`,
`macos-latest`, ya en uso) para compilar el agente.

**Project Type**: Web application existente (Worker + frontend + agente) — esta feature es
infraestructura de release/distribución sobre esa base, no un componente nuevo independiente.

**Performance Goals**: N/A explícito más allá de SC-002 (landing usable en <1 min) — activos
estáticos servidos por el edge de Cloudflare, sin cómputo en el camino de la petición.

**Constraints**: el repo (`example-org/GastosFamiliares`) es **privado** — condiciona
directamente la decisión de alojamiento de binarios (research.md §1). El release MUST ser atómico
(FR-005). Requiere secrets de Cloudflare (`CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`) como
prerrequisito manual no automatizable desde este entorno (ver `quickstart.md`).

**Scale/Scope**: un único mantenedor, releases infrecuentes (manuales, por tag), 4 binarios de
~5 MB cada uno, sin histórico de versiones (solo la última).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **Principio V (un solo proceso, sin dependencias externas de runtime)**: esta feature no añade
  ningún proceso ni dependencia de runtime nueva al *agente* (sigue siendo un binario único, sin
  cambios de esa naturaleza) ni al backend .NET (no se toca en absoluto). La dependencia de
  Cloudflare Worker/Durable Object ya está cubierta por la excepción documentada del Principio V
  para `specs/017-remote-local-agent` — este feature es distribución/CI sobre esa misma
  arquitectura de destino ya aprobada, no una excepción nueva. **PASS**.
- **Principio VI (config operativa en BD, secretos fuera de appsettings.json)**: no aplica al
  agente/Worker (ese principio gobierna el backend .NET/`AppSettings`); los secretos de Cloudflare
  para el workflow siguen el patrón ya usado para otros secrets del repo (`ADMIN_SECRET`,
  documentado en Assumptions de `spec.md`) — coherente en espíritu aunque el mecanismo (GitHub
  Secrets vs `AppSettings`) sea distinto por tratarse de CI, no de la app en ejecución. **PASS**.
- **Principio VII (cambio mínimo, extender contratos)**: se extiende `agent-build.yml` (job nuevo,
  sin tocar el job `build` existente) en vez de crear un pipeline paralelo (FR-012, explícito en la
  propia spec); se añade un modo de build de Vite nuevo sin tocar el build self-hosted existente
  (`npm run build` sin flags sigue igual). **PASS**.
- **Principios I–IV (arquitectura hexagonal .NET, Dapper, TDD xUnit, warnings-as-errors)**: no
  aplican — esta feature no toca `src/`/`tests/` .NET en absoluto. **N/A**.
- Sin violaciones que requieran entrada en Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/033-agent-release-distribution/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md         # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── version-manifest.md      # GET /version.json
│   └── release-workflow.md      # disparador + estructura del job release
└── tasks.md             # Phase 2 output (/speckit-tasks — no creado por este comando)
```

### Source Code (repository root)

```text
.github/workflows/
└── agent-build.yml          # EXTENDIDO — nuevo job `release` (needs: build)

worker/
├── public/
│   ├── downloads/            # NUEVO (generado en CI, no commiteado) — 4 binarios del agente
│   ├── version.json          # NUEVO (generado en CI, no commiteado)
│   └── index.html            # existente, sin cambios de contenido (lo sirve tal cual `ASSETS`)
└── src/index.ts               # sin cambios — el fallback a `env.ASSETS.fetch` ya cubre
                                 # /version.json y /downloads/*

frontend/
├── .env.worker                # NUEVO — VITE_DEPLOY_TARGET=worker
├── package.json                # EXTENDIDO — script `build:worker`
│                                # (vite build --outDir ../worker/public --mode worker)
└── src/
    ├── App.tsx                 # EXTENDIDO — ruta raíz sin InstanceId: LandingPage si
    │                            # VITE_DEPLOY_TARGET=worker, si no el login actual (sin cambios)
    └── pages/
        ├── LandingPage.tsx      # NUEVO (US2) — explicación + descargas + versión + setup
        └── LoginPage.tsx        # EXTENDIDO (US3) — enlace de descarga secundario
```

**Structure Decision**: no se introduce ningún proyecto/directorio nuevo de primer nivel — la
feature vive enteramente dentro de la estructura ya existente (`worker/`, `frontend/`,
`.github/workflows/`), coherente con el Principio VII (extender, no reestructurar).

## Complexity Tracking

*Sin violaciones — tabla no aplica.*
