# Implementation Plan: Análisis real de tickets vía proveedores CLI (visión)

**Branch**: `036-agent-cli-analysis-providers` | **Date**: 2026-08-27 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/036-agent-cli-analysis-providers/spec.md`

## Summary

Sustituir el simple `test_cli_connection` (`{command} --version`) de `specs/030` por el uso real
de un proveedor CLI de visión (Claude Code CLI, y un Codex CLI nuevo por analogía) para leer un
ticket — puerto de `ClaudeCodeCliVisionAdapter.cs`/`CliProcessRunner.cs` de la versión .NET. Se
añade un segundo "adaptador" junto al HTTP ya existente (`analyze_image` en
`agent/src/domain/vision_processing.rs`), seleccionado por `config.kind` (ya presente en el
catálogo, `"Http"`/`"Cli"`), con el mismo contrato de salida (`FiscalExtractionResult`) para que
`process_ticket` no cambie su lógica posterior en absoluto. El texto (interpretación de extractos)
queda fuera — sin consumidor real en el agente (ver "Nota de alcance real" en spec.md).

## Technical Context

**Language/Version**: Rust (edition ya fijada en `agent/Cargo.toml`) — mismo crate que el resto
del agente, sin lenguaje nuevo.

**Primary Dependencies**: `tokio::process::Command` (ya usado en `test_cli_connection`,
`agent/src/domain/ai_providers.rs`) para invocar el subproceso CLI de forma asíncrona con timeout;
`serde_json` (ya presente) para parsear el envoltorio JSON de `claude -p ... --output-format
json`. Ninguna dependencia nueva de `Cargo.toml`.

**Storage**: N/A — no se persiste nada nuevo; reutiliza `tickets` (`image_path` ya guardado en
disco antes de esta llamada).

**Testing**: `cargo test` (mismo patrón que el resto del agente — módulo `#[cfg(test)]` al final
de `vision_processing.rs`, mocks de proceso vía un `command` que apunte a un script de prueba en
lugar de spawnear la CLI real, igual que ya no hace falta mockear HTTP en `analyze_image` porque
sus tests existentes no llaman a la red real).

**Target Platform**: El mismo binario del agente (Windows/Linux/macOS) — el subproceso CLI
(`claude`/`codex`) debe estar en el `PATH` de la máquina donde corre el agente, igual que ya asume
`test_cli_connection`.

**Project Type**: Extensión de `agent/` (biblioteca+binario Rust ya existente) — sin frontend
nuevo (Ajustes ya lista cualquier entrada del catálogo con `kind: "Cli"` sin cambios, `specs/030`).

**Performance Goals**: N/A explícito — una invocación CLI real tarda segundos, no milisegundos
(análogo al HTTP); no hay objetivo de throughput distinto al ya existente.

**Constraints**: Timeout de la invocación real MUST ser mayor que los 10s de `test_cli_connection`
(spec FR-004) — se fija en 3 minutos, mismo valor que `ClaudeCodeCliVisionAdapter.DefaultTimeout`
en .NET (`TimeSpan.FromMinutes(3)`), decisión ya validada en producción por ese baseline.

**Scale/Scope**: Un ticket a la vez por invocación — sin cambios de escala respecto al adaptador
HTTP ya existente (un proceso por ticket, no hay pool ni cola nueva).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **Principio V (excepción ya documentada para specs/017)**: esta feature vive enteramente dentro
  del agente Rust ya excepcionado — no añade ninguna dependencia de infraestructura externa nueva
  (el subproceso CLI corre localmente en la máquina del agente, igual que `test_cli_connection` ya
  hace hoy). **PASS**.
- **Principio VII (cambio mínimo, extender contratos)**: se extiende `vision_processing.rs` con un
  segundo camino de análisis (CLI) que produce el mismo `FiscalExtractionResult` ya existente — no
  se toca el contrato RPC (`process-image`), ni el esquema de `tickets`, ni el catálogo salvo
  añadir una entrada (Codex). El branch por `kind` reutiliza un campo (`CatalogEntry.kind`) que ya
  existe desde `specs/030` con este propósito exacto. **PASS**.
- **Principios I–IV, VI** (arquitectura hexagonal .NET, Dapper, TDD xUnit, config en BD): no
  aplican — esta feature no toca `src/`/`tests/` .NET, solo `agent/`.
- Sin violaciones que requieran entrada en Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/036-agent-cli-analysis-providers/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── cli-vision-contract.md   # Contrato de resultado CLI == HTTP, sin cambios de RPC
└── tasks.md             # Phase 2 output (/speckit-tasks — no creado por este comando)
```

### Source Code (repository root)

```text
agent/
└── src/
    └── domain/
        ├── ai_providers.rs        # EXISTENTE — se extiende VISION_PROVIDERS con la entrada
        │                           # "codex-cli"; test_cli_connection sin cambios (ya genérico
        │                           # por `command`, sirve igual para "codex" que para "claude").
        └── vision_processing.rs   # EXISTENTE — se añade `analyze_image_cli` (nuevo, junto al ya
                                    # existente `analyze_image` HTTP) y el branch por
                                    # `config.kind` dentro de `process_ticket` (extendido: el
                                    # VisionConfig ya resuelto por `resolve_config` necesita
                                    # exponer `kind` y `command`, hoy no expuestos — extensión
                                    # menor de ese struct).
```

**Structure Decision**: todo dentro de `agent/src/domain/`, ningún directorio nuevo — coherente
con el Principio VII: dos ficheros ya existentes se extienden, ninguno se reestructura.

## Complexity Tracking

*Sin violaciones — tabla no aplica.*
