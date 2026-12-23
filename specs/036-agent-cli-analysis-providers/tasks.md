---

description: "Task list template for feature implementation"
---

# Tasks: Análisis real de tickets vía proveedores CLI (visión)

**Input**: Design documents from `/specs/036-agent-cli-analysis-providers/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md (todos
presentes)

**Tests**: no solicitados explícitamente en la spec; `cargo test` ya existente en
`agent/src/domain/vision_processing.rs` debe seguir pasando sin cambios de comportamiento HTTP. La
validación real (invocación real de una CLI de terceros) es manual, vía `quickstart.md` — igual
que ya es manual el test-connection de `specs/030`.

**Organization**: tareas agrupadas por historia de usuario (spec.md), en orden de prioridad
(US1 P1 → US2 P2).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: puede ejecutarse en paralelo (fichero distinto, sin dependencia de una tarea sin
  terminar)
- **[Story]**: historia de usuario a la que pertenece (US1/US2)

## Path Conventions

Todo dentro de `agent/src/domain/` — ver `plan.md` § Project Structure.

---

## Phase 1: Setup

Sin tareas — sin dependencias nuevas de `Cargo.toml` (research.md, Decisión 1).

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: la infraestructura compartida (helper de subproceso genérico, extensión de
`VisionConfig`, punto de branch en `process_ticket`) sin la cual ninguna historia de usuario es
alcanzable.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T001 Generalizado el spawn de subproceso de `test_cli_connection`
  (`agent/src/domain/ai_providers.rs`) en `run_cli`/`run_cli_once` (research.md, Decisión 1) —
  extendido más allá del diseño original para aceptar `stdin_data: Option<&str>` (necesario para
  T009/T010, Decisión 7) y para reintentar automáticamente vía `cmd /C` en Windows cuando el spawn
  directo falla por "no encontrado" (bug real de T011, Decisión 7 — un CLI instalado por npm en
  Windows se resuelve como `.cmd`, no ejecutable directamente por `CreateProcess`).
- [X] T002 `VisionConfig` extendido con `kind`/`command`; `resolve_config` los puebla desde
  `CatalogEntry`. Bug real encontrado y arreglado en la propia implementación: `resolve_config`
  exigía `Vision:ApiKey` incondicionalmente, lo que habría impedido activar cualquier proveedor
  `"Cli"` desde Ajustes (no necesitan API key) — corregido para eximir la exigencia cuando
  `catalog_entry.kind == "Cli"`, mismo criterio que ya aplica `test_connection` (specs/030).
- [X] T003 Añadidas la firma `analyze_image_cli` y el branch en `process_ticket` por
  `config.kind`, usando `header.image_path` en el camino CLI — implementado junto con T004/T005
  por ser el mismo cambio cohesivo.

**Checkpoint**: en este punto, el catálogo y el branch por tipo de proveedor existen — las
historias de usuario pueden empezar a implementar cada una su invocación real.

---

## Phase 3: User Story 1 - Leer un ticket con Claude Code CLI en vez de una API de pago (Priority: P1) 🎯 MVP

**Goal**: elegir "Claude Code CLI" como proveedor de visión realmente lee y clasifica un ticket
real, con el mismo contrato de resultado que un proveedor HTTP.

**Independent Test**: con "Claude Code CLI" activo y `claude` autenticado, procesar la foto de un
ticket real y comprobar que el resultado llega con la misma forma y calidad que hoy con Groq
(quickstart.md, Validación 1).

### Implementation for User Story 1

- [X] T004 [US1] Implementados `analyze_image_cli_claude` + construcción de argumentos/prompt
  (`["-p", prompt, "--allowedTools", "Read", "--add-dir", <carpeta-de-la-imagen>,
  "--output-format", "json"]`, timeout 180s). El flag `--add-dir` no estaba en el plan original —
  añadido tras un fallo real en T006 (Decisión 6 de research.md): sin él, el `Read` de Claude Code
  CLI rechaza leer cualquier imagen fuera de su directorio de confianza por defecto, con éxito de
  proceso (`is_error: false`) pero sin datos — un fallo silencioso que ningún test sin CLI real
  detecta.
- [X] T005 [US1] Portado `parse_claude_code_envelope`/`extract_json_block`/
  `extract_fenced_json_block` — puerto verbatim de
  `ParseClaudeCodeEnvelope`/`ExtractJsonBlock` de .NET. 6 tests unitarios nuevos cubren camino
  feliz, `result` con fence markdown, `is_error`, y entrada no-JSON (sin depender de la CLI real).
- [X] T006 [US1] Checkpoint — validación en vivo real, con `claude` real autenticado y un ticket
  sintético generado con PIL (comercio, líneas, importes): camino feliz confirmado con datos
  extraídos correctamente (ver Decisión 6 de research.md para el fallo real encontrado y arreglado
  en el camino) y camino de fallo confirmado con un comando inexistente (`Err`, nunca panic —
  cubierto también por test unitario permanente). El fichero de imagen sintético y el test
  temporal de validación en vivo se retiraron tras confirmar el resultado — no forman parte del
  repositorio (quickstart.md sigue siendo la guía para repetir esta validación).

**Checkpoint**: en este punto, Claude Code CLI procesa tickets reales — la historia 1 es funcional
y verificable de forma independiente. Esto es el MVP de esta spec.

---

## Phase 4: User Story 2 - Elegir Codex CLI como alternativa (Priority: P2)

**Goal**: Codex CLI aparece en el catálogo de visión y, activo, procesa tickets reales con el
mismo contrato que Claude Code CLI.

**Independent Test**: con "Codex CLI" añadido al catálogo y activo, procesar un ticket real y
comprobar el mismo resultado y comportamiento ante fallo que la Historia 1 (quickstart.md,
Validación 3).

### Implementation for User Story 2

- [X] T007 [US2] Verificado contra el ejecutable real (`codex exec --help`, v0.146.0): el
  contrato real es MÁS simple que la asunción inicial — `-i <imagen>` adjunta la imagen
  directamente (sin necesitar mencionarla en el prompt), `-o <fichero>` escribe el mensaje final
  YA LIMPIO (sin el envoltorio `is_error`/`result` de Claude), `-s read-only` limita el sandbox.
  Confirmado con una invocación real (`codex exec -s read-only --skip-git-repo-check -o <file>
  '...JSON...'`) antes de implementar T009/T010 — ver research.md Decisión 3 (actualizada con el
  hallazgo real).
- [X] T008 [P] [US2] Añadida la entrada `"codex-cli"` a `VISION_PROVIDERS`
  (`agent/src/domain/ai_providers.rs`), con test unitario del catálogo actualizado a 4 entradas.
- [X] T009 [US2] Implementado `analyze_image_cli_codex`: `["exec", "-i", image_path, "-s",
  "read-only", "--skip-git-repo-check", "-o", output_path]`, timeout 180s. El prompt se pasa por
  **stdin**, no por `argv` — decisión tomada durante T011 (Decisión 7 de research.md) para evitar
  el parseo frágil de `cmd.exe` en el reintento de Windows (ver T011).
- [X] T010 [US2] Parseo de la salida de Codex: lee el fichero de `-o` (nunca `stdout`, que lleva
  ruido de diagnóstico — verificado en T007) y reutiliza `extract_json_block` de T005 como red de
  seguridad — sin envoltorio que desenvolver, más simple que Claude (research.md, Decisión 3).
- [X] T011 [US2] Checkpoint — validación en vivo real con `codex` real autenticado. Encontrado y
  arreglado un bug real distinto al de Claude (research.md, Decisión 7): en Windows, `codex` se
  instala vía npm como `codex.cmd` (shim, no `.exe` nativo) — `Command::new("codex")` de Rust no
  puede ejecutarlo directamente (`CreateProcess` no interpreta `.cmd`), fallaba con "not found"
  pese a estar instalado y en el `PATH`. Corregido con un reintento automático vía `cmd /C` en
  `run_cli` (T001) cuando el spawn directo falla por "no encontrado", solo en Windows — y con el
  prompt movido a stdin (T009) para no depender del parseo de argumentos de `cmd.exe` con texto
  largo/multilínea. Confirmado tras el fix: extracción correcta y de hecho más completa que Claude
  en la misma prueba (detectó también CIF, número de ticket y fecha).

**Checkpoint**: ambas historias funcionan de forma independiente — Claude Code CLI y Codex CLI
procesan tickets reales con el mismo contrato de resultado.

---

## Phase 5: Polish & Cross-Cutting Concerns

- [X] T012 [P] Validación 4 de `quickstart.md`: confirmado por revisión de código — el catálogo de
  Texto (`TEXT_PROVIDERS`) no se tocó en esta spec, sigue con Groq + Claude Code CLI solo para
  `test_connection`, sin ningún consumidor de análisis real (coherente con la "Nota de alcance
  real" de `spec.md`).
- [X] T013 [P] `cargo test` (226/226), `cargo clippy --all-targets -- -D warnings` (limpio) y
  `cargo fmt --check` (limpio) en `agent/` — verificados tras toda la implementación, incluidos
  los fixes de T006/T011.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: vacía, sin dependencias.
- **Foundational (Phase 2)**: sin dependencias — bloquea TODAS las historias de usuario.
- **US1 (Phase 3)**: depende de Foundational completo.
- **US2 (Phase 4)**: depende de Foundational completo; independiente de US1 en cuanto a código
  (T008 en paralelo posible), aunque T009/T010 se benefician de reutilizar el parser de T005 si
  Codex resulta compatible.
- **Polish (Phase 5)**: depende de que ambas historias que se vayan a entregar estén
  implementadas.

### Parallel Opportunities

- T008 (catálogo de Codex) es paralela a cualquier tarea de US1 — no depende de T004/T005.
- T012 y T013 son paralelas entre sí.

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1 (vacía) + Phase 2 (Foundational) → infraestructura compartida lista.
2. Phase 3 (US1) → Claude Code CLI procesa tickets reales — resuelve el motivo original de esta
   spec (la promesa ya publicada en la landing).

### Incremental Delivery

1. Foundational → helper de subproceso + branch por tipo de proveedor.
2. + US1 → Claude Code CLI real (MVP).
3. + US2 → Codex CLI real, tras verificar su contrato real (T007) — nunca adivinado en silencio.

Cada incremento es demostrable por sí solo sin romper el anterior.
