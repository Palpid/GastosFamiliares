# Implementation Plan: Subida automática de la copia de seguridad diaria a Telegram

**Branch**: `035-agent-telegram-backup-upload` | **Date**: 2026-08-27 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/035-agent-telegram-backup-upload/spec.md`

## Summary

Puerto de `BackupService.TryUploadToTelegramAsync` (.NET): tras crear con éxito cualquier copia de
seguridad (automática diaria o manual, `domain::backups::create_backup`), si
`Backup:TelegramChannelId` y `Telegram:BotToken` están configurados, subir el fichero recién
creado al canal como documento, reutilizando el cliente HTTP crudo de Telegram ya existente
(`crate::telegram::api::TelegramApi`, `specs/032`) — solo hace falta añadirle el método
`send_document` (Bot API `sendDocument`, multipart), que hoy no existe (esa spec solo cubrió
`getUpdates`/`getFile`/descarga/`sendMessage`/`answerCallbackQuery`). Best-effort: cualquier fallo
se registra en el log, nunca hace fallar la copia ya creada (FR-004).

## Technical Context

**Language/Version**: Rust — mismo crate `agent/`, sin lenguaje nuevo.

**Primary Dependencies**: `reqwest` (ya presente) — se activa su feature `multipart` (nueva línea
en `Cargo.toml`, sin crate nueva) para `sendDocument`, que exige `multipart/form-data` a diferencia
del resto de la API de Telegram (JSON). Sin ninguna otra dependencia nueva.

**Storage**: N/A — no se persiste nada nuevo; lee `Backup:TelegramChannelId` (ya existente,
`specs/028`) y `Telegram:BotToken` (ya existente, `specs/032`) de `domain::settings`.

**Testing**: `cargo test` — el nuevo `try_upload_to_telegram` es testeable sin red real
comprobando que se omite silenciosamente sin canal/token configurado (FR-002); el camino con red
real (subida de verdad) se valida a mano vía `quickstart.md`, igual que ya es manual el resto de
`specs/032`/`specs/030` que dependen de servicios externos reales.

**Target Platform**: El mismo binario del agente — sin cambios de plataforma.

**Project Type**: Extensión de `agent/` — sin frontend nuevo (nada de esto es visible ni
configurable desde una pantalla nueva; `Backup:TelegramChannelId` ya se edita desde Ajustes,
`specs/028`).

**Performance Goals**: N/A explícito — una subida ocurre como mucho una vez al día (automática) o
bajo demanda manual; sin objetivo de throughput.

**Constraints**: La subida MUST ser best-effort y no bloquear la respuesta de "copia creada" más
de lo estrictamente necesario — se ejecuta tras confirmar el fichero en disco, nunca antes.

**Scale/Scope**: Un fichero por copia de seguridad — sin cambios de escala.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **Principio V**: sin dependencias de infraestructura externa nuevas — Telegram ya es una
  dependencia aceptada desde `specs/032`; esta spec no añade un servicio nuevo, solo una llamada
  más a uno ya integrado. **PASS**.
- **Principio VII (cambio mínimo)**: extiende `TelegramApi` (ya existente) con un método más y
  `backups.rs` con dos funciones nuevas — `create_backup` mantiene su firma exacta (ver
  research.md, Decisión 2: pasar a `async fn` rompía `Send` en `tokio::spawn`, hallazgo real
  durante la implementación) — no se reestructura ningún módulo existente. `handle_backup_route`
  sí pasa a `async fn`, con precedente ya establecido en `rpc::dispatch`
  (`handle_ticket_route`/`handle_provider_route`). **PASS**.
- **Principios I–IV, VI**: no aplican — sin cambios en `src/`/`tests/` .NET.
- Sin violaciones que requieran entrada en Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/035-agent-telegram-backup-upload/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── send-document-contract.md
└── tasks.md             # Phase 2 output (/speckit-tasks)
```

### Source Code (repository root)

```text
agent/
├── Cargo.toml                     # EXISTENTE — feature `multipart` añadida a la dependencia
│                                    # `reqwest` ya presente.
└── src/
    ├── telegram/
    │   └── api.rs                 # EXISTENTE — nuevo método `TelegramApi::send_document`
    │                                # (multipart/form-data, `sendDocument`).
    ├── domain/
    │   └── backups.rs             # EXISTENTE — `create_backup` SIN cambio de firma (research.md,
    │                                # Decisión 2); dos funciones nuevas
    │                                # (`resolve_telegram_upload_target` síncrona,
    │                                # `upload_backup_to_telegram` async sin `&Connection`);
    │                                # `run_daily_loop` encadena ambas tras `create_backup`.
    └── rpc/
        └── dispatch.rs             # EXISTENTE — `handle_backup_route` pasa a `async fn` (mismo
                                     # patrón ya usado por `handle_ticket_route`/
                                     # `handle_provider_route`); su `.await` añadido en `dispatch`.
```

**Structure Decision**: todo dentro de `agent/src/`, ningún directorio nuevo — tres ficheros ya
existentes se extienden (Principio VII).

## Complexity Tracking

*Sin violaciones — tabla no aplica.*
