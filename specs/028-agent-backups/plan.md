# Implementation Plan: Copias de seguridad en el agente remoto

**Branch**: `028-agent-backups` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Snapshot vía `VACUUM INTO` + listado/disparo/restauración/ajustes/estado por RPC + retención +
tarea en segundo plano diaria (mismo patrón que `specs/023`).

## Technical Context

**Storage**: sin tabla nueva — ajustes en `settings` (ya existente, `specs/022`); estado del
último backup también como claves de `settings` (`Backup:LastDate`/`Backup:LastSuccess`/
`Backup:LastError`), para sobrevivir a un reinicio del agente sin tabla dedicada.

**Ficheros**: directorio de backups configurable (`Backup:Directory`, por defecto `./backups/`
relativo al directorio de datos del agente), ficheros `.sqlite` (research.md R1).

**Testing**: `cargo test` (con `tempfile`, ya en `dev-dependencies`) + test `dispatch()`.

## Constitution Check

Sin violaciones — Principio II (migraciones aditivas) no aplica, sin migración nueva.

## Project Structure

```text
agent/src/domain/
└── backups.rs   # nuevo: create_backup (VACUUM INTO), list_backups, restore_backup, retención,
                 # ajustes (reutiliza domain::settings), estado, + run_daily_loop en segundo plano
```

`main.rs` lanza `tokio::spawn(domain::backups::run_daily_loop(db_path))` — mismo patrón que
`specs/023` (conexión SQLite propia, independiente de la tarea de red).
