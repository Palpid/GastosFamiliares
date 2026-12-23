---

description: "Task list template for feature implementation"
---

# Tasks: Publicación y distribución de versiones del agente

**Input**: Design documents from `/specs/033-agent-release-distribution/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md (todos presentes)

**Tests**: no solicitados explícitamente en la spec (ver Technical Context de plan.md — un
workflow de CI no es razonablemente unit-testeable sin un runner real). La validación es manual,
vía los 6 escenarios de `quickstart.md`, referenciados como tareas de checkpoint en cada historia.

**Organization**: tareas agrupadas por historia de usuario (spec.md), en orden de prioridad
(US1 P1 → US2 P1 → US3 P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: puede ejecutarse en paralelo (fichero distinto, sin dependencia de una tarea sin
  terminar)
- **[Story]**: historia de usuario a la que pertenece (US1/US2/US3)

## Path Conventions

Repositorio existente, sin proyecto nuevo — rutas relativas a la raíz del repo, según
`plan.md` § Project Structure.

---

## Phase 1: Setup

**Purpose**: prerrequisito manual, no automatizable desde este entorno, que bloquea la validación
real de US1 (el `wrangler deploy` del job `release` fallará sin esto).

- [X] T001 Crear `CLOUDFLARE_API_TOKEN` y `CLOUDFLARE_ACCOUNT_ID` como secrets del repositorio en
  GitHub (`Settings → Secrets and variables → Actions`), siguiendo los pasos de
  `specs/033-agent-release-distribution/quickstart.md` § Prerrequisitos. Hecho guiando al usuario
  por Chrome: token Cloudflare "Edit Cloudflare Workers" creado (cuenta única, todas las zonas) +
  Account ID tomado de la URL del dashboard; ambos secrets confirmados en
  `github.com/example-org/GastosFamiliares/settings/secrets/actions`.

---

## Phase 2: Foundational

*Ninguna* — a diferencia del caso general, aquí no hay infraestructura compartida que bloquee a
**todas** las historias simultáneamente: US1 (CI/CD) es independiente del frontend, y la
infraestructura de build de Vite que comparten US2/US3 se crea dentro de la fase de US2 (la
primera historia P1 que la necesita) y se reutiliza en US3. Ver `research.md` §2.

---

## Phase 3: User Story 1 - Publicar una versión con una sola acción (Priority: P1) 🎯 MVP

**Goal**: empujar un tag `vX.Y.Z` compila el agente en las 4 plataformas y, solo si las 4
terminan con éxito, publica los binarios y el manifiesto de versión como activos estáticos del
Worker y despliega el Worker actualizado — sin ningún paso manual adicional.

**Independent Test**: empujar un tag de prueba (Validación 1 de `quickstart.md`) y comprobar que
`GET /version.json` y las 4 rutas de `downloads` responden correctamente en el Worker desplegado,
sin tocar nada del frontend (la landing/login de US2/US3 aún no existen en este punto y la
historia sigue siendo completa y verificable por sí sola vía esas URLs directas).

### Implementation for User Story 1

- [X] T002 [US1] En `.github/workflows/agent-build.yml`, añadir al trigger `on.push` la clave
  `tags: ['v[0-9]+.[0-9]+.[0-9]+']` (además de los `paths` ya existentes) para que un tag de
  versión dispare el workflow (FR-001, FR-013 — contrato `contracts/release-workflow.md`).
- [X] T003 [US1] En `.github/workflows/agent-build.yml`, añadir el job `release` con
  `needs: build` y `if: startsWith(github.ref, 'refs/tags/v')` — sin más contenido todavía, para
  fijar primero la condición de atomicidad (FR-005, SC-004).
- [X] T004 [US1] En el job `release`, añadir los pasos `actions/checkout@v4` y 4×
  `actions/download-artifact@v4` (uno por `gastos-agent-${target}` de la matriz de `build`),
  seguidos de un paso que copia/renombra cada binario a
  `worker/public/downloads/<nombre-estable>` según la tabla de `data-model.md` § Binario del
  agente (`gastos-agent-windows-x86_64.exe`, `gastos-agent-linux-x86_64`,
  `gastos-agent-macos-x86_64`, `gastos-agent-macos-aarch64`) (FR-004).
- [X] T005 [US1] En el job `release`, añadir un paso que genera
  `worker/public/version.json` con la forma exacta de `contracts/version-manifest.md`
  (`version` = tag sin la `v` inicial vía `${GITHUB_REF_NAME#v}`, `publishedAt` = timestamp UTC
  actual, `downloads` = las 4 rutas relativas de T004) (FR-010).
- [X] T006 [US1] En el job `release`, añadir `actions/setup-node@v4` + `npm ci` (directorio
  `worker/`) + `npm run deploy` (`wrangler deploy`), con `CLOUDFLARE_API_TOKEN` y
  `CLOUDFLARE_ACCOUNT_ID` (de T001) inyectados como variables de entorno del paso (FR-003).
- [X] T007 [US1] Checkpoint — Validación 1 ejecutada de verdad, en producción. Costó 3 tags de
  prueba (`v0.1.0`, `v0.1.1`, `v0.1.2`) hasta llegar a `v0.1.3` en verde — cada uno destapó un bug
  real distinto (ver memoria de sesión / `research.md` §6 y `contracts/release-workflow.md`):
  runner `macos-13` bloqueando el release (resuelto sacándolo de `needs: build`), `success()`
  transitivo saltándose `release` pese a `build` en verde, y Durable Objects clásicos
  incompatibles con el plan gratuito de Cloudflare. `v0.1.3` desplegó de verdad:
  `https://gastosfamiliares.example.com/version.json` (200, versión real), landing (200),
  descarga real de Windows (200, `application/octet-stream`) — confirmado visualmente en Chrome.
  Validación 5 (release atómico ante fallo) queda validada por construcción/lógica
  (`needs.build.result == 'success'` explícito) más que por un fallo forzado real en esta sesión.

**Checkpoint**: en este punto, publicar un tag despliega binarios y `version.json` reales y
descargables — la historia 1 es funcional y verificable de forma independiente, aunque el
frontend aún muestre el login antiguo en la raíz.

---

## Phase 4: User Story 2 - Landing pública para quien no tiene una instancia (Priority: P1)

**Goal**: visitar la raíz del Worker sin `InstanceId` muestra una landing pública con explicación,
descargas por plataforma, versión publicada e instrucciones de configuración — sin afectar al
login existente cuando sí hay `InstanceId`, ni al build self-hosted .NET.

**Independent Test**: build en modo `worker` (Validación 2/4/6 de `quickstart.md`) — visitar `/`
muestra la landing (con o sin versión publicada, según el estado de US1 en ese momento); visitar
`/<InstanceId>/login` sigue mostrando el login sin cambios; `.\build.ps1` (self-hosted) sigue
generando el login en la raíz sin cambios.

### Implementation for User Story 2

- [X] T008 [P] [US2] Crear `frontend/.env.worker` con `VITE_DEPLOY_TARGET=worker`
  (`research.md` §2).
- [X] T009 [US2] En `frontend/package.json`, añadir el script `"build:worker": "tsc -b && vite
  build --outDir ../worker/public --mode worker"` (mismo `tsc -b` que `build`, para que el build
  del Worker también falle ante errores de tipos).
- [X] T010 [US2] Añadir `getVersionInfo()` en `frontend/src/api/client.ts`: `fetch('/version.json')`,
  tipado (`{ version, publishedAt, downloads: {...} }` de `contracts/version-manifest.md`),
  devuelve `null` en `404` (nunca lanza para ese caso — FR-011). Reutilizado por T011 y por US3
  (T015).
- [X] T011 [US2] Crear `frontend/src/pages/LandingPage.tsx`: usa `getVersionInfo()` (T010);
  muestra explicación de qué es el agente y para qué sirve, 4 enlaces de descarga (Windows, Linux,
  macOS Intel, macOS Apple Silicon) con la versión al lado, e instrucciones de primer arranque
  (URL del control plane a indicar, contraseña inicial por defecto — reutilizando el contenido de
  `agent/install/README.md` adaptado a lenguaje no técnico, per Assumptions de `spec.md`); si
  `getVersionInfo()` devuelve `null`, muestra el mensaje de "aún no hay versión publicada" en vez
  de enlaces rotos (FR-006, FR-007, FR-011).
- [X] T012 [US2] En `frontend/src/App.tsx`, antes de montar `BrowserRouter`: si
  `import.meta.env.VITE_DEPLOY_TARGET === 'worker'` y `getInstanceId()` es `null`, renderizar
  `LandingPage` directamente (sin router) en vez del árbol de rutas actual; en cualquier otro caso
  (hay `InstanceId`, o el build no es `worker`), comportamiento idéntico al actual — el login
  self-hosted no cambia (FR-006, FR-008).
- [X] T013 [US2] Checkpoint — ejecutar Validaciones 2, 4 y 6 de `quickstart.md`. Verificado en
  vivo con `wrangler dev` + un `version.json` de prueba manual (no un release real de CI, que
  depende de T001): landing con versión (Validación 2), landing sin versión publicada — mensaje
  "Todavía no se ha publicado ninguna versión del agente" (Validación 4), y build self-hosted sin
  la variable `VITE_DEPLOY_TARGET` en el bundle (Validación 6).

**Checkpoint**: en este punto, las historias 1 y 2 funcionan juntas — la landing pública real usa
los datos publicados por el release de US1, y el login/self-hosted no se ha visto afectado.

---

## Phase 5: User Story 3 - Descarga también accesible desde el login (Priority: P2)

**Goal**: un usuario en la pantalla de login de una instancia encuentra también un enlace de
descarga con la versión actual, sin salir a la landing pública.

**Independent Test**: Validación 3 de `quickstart.md` — visitar `/<InstanceId>/login` y comprobar
el enlace de descarga secundario, con la misma versión que muestra la landing de US2.

### Implementation for User Story 3

- [X] T014 [US3] En `frontend/src/pages/LoginPage.tsx`, añadir un enlace de descarga secundario
  (visible solo cuando `import.meta.env.VITE_DEPLOY_TARGET === 'worker'`, usando `getVersionInfo()`
  de T010 — no se duplica lógica de fetch) debajo del formulario de login, sin interferir con él
  (FR-009).
- [X] T015 [US3] Checkpoint — ejecutar Validación 3 de `quickstart.md`. Verificado en vivo
  (`/HDNR-J6EF/login` con el mismo `version.json` de prueba de T013): enlace "Descargar v0.1.0"
  visible, login sin cambios.

**Checkpoint**: las 3 historias funcionan juntas — publicar, aterrizar en la landing pública, y
encontrar la descarga también desde el login de una instancia real.

---

## Phase 6: Polish & Cross-Cutting Concerns

- [X] T016 [P] `npm run typecheck` y `npm run lint` en `frontend/` pasan con los cambios de
  T008-T014 (Principio IV del stack frontend, plan.md § Testing).
- [X] T017 `cargo fmt --check` / `cargo clippy` — N/A, sin cambios de código Rust en esta feature.
  Validado en su lugar: sintaxis YAML del workflow completo (`python -c "import yaml; ..."`, sin
  errores) y la lógica de `needs`/`if`/`always()` entre `detect-changes`→`build`→`release`
  revisada a mano (2 bugs reales de esa lógica encontrados y corregidos durante la propia
  implementación, ver memoria de sesión). Una ejecución real en verde del job `build` en GitHub
  Actions sigue pendiente de que exista push a GitHub con este workflow (no se ha empujado nada de
  esta feature todavía).
- [X] T018 Revisar que `worker/public/downloads/` y `worker/public/version.json` generados en CI
  **no** se comitean accidentalmente al repo (son artefactos de deploy, no fuente — confirmar que
  no aparecen en `git status` tras una ejecución local de prueba del job `release`, o añadir
  `worker/public/downloads/` y `worker/public/version.json` a `.gitignore` si el flujo local los
  llega a escribir).

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias — bloquea la *validación* de US1 (T007), no su
  *implementación* (T002-T006 se pueden escribir sin el secret todavía creado).
- **Foundational (Phase 2)**: no existe en esta feature (ver nota de la fase).
- **US1 (Phase 3)**: sin dependencia de otras historias — puede implementarse y validarse
  (excepto T007, que necesita T001) de forma completamente aislada.
- **US2 (Phase 4)**: independiente de US1 en cuanto a *código* (T008-T012 no requieren que US1
  esté implementada para compilar/revisar), pero su *validación end-to-end* con una versión real
  publicada (parte de T013) requiere que US1 ya esté desplegada al menos una vez.
- **US3 (Phase 5)**: depende de T010 (creada en la fase de US2) — no se duplica, se reutiliza.
- **Polish (Phase 6)**: depende de que todas las historias que se vayan a entregar estén
  implementadas.

### Parallel Opportunities

- T008 es la única tarea marcada `[P]` dentro de una fase con más de una tarea (ficheros
  distintos, sin dependencia entre sí) — T002-T006 son ediciones secuenciales del mismo fichero
  (`agent-build.yml`) y T009-T012 tienen dependencias reales entre sí (script → util → página →
  integración en `App.tsx`).
- US1 (Phase 3) y el arranque de US2 (T008-T011, hasta antes de T013) pueden trabajarse en
  paralelo por personas distintas — solo convergen en la validación final de T013.

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. T001 (secret de Cloudflare).
2. Phase 3 completa (T002-T007) → publicar un tag ya despliega binarios descargables y
   `version.json` real, aunque el frontend siga mostrando el login antiguo en la raíz.

### Incremental Delivery

1. US1 → binarios y versión publicados y descargables por URL directa (MVP técnico).
2. + US2 → landing pública real con esos datos.
3. + US3 → enlace de descarga también en el login existente.

Cada incremento es un despliegue válido y demostrable por sí solo, sin romper el anterior.
