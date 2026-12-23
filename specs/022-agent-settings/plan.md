# Implementation Plan: Ajustes generales a través del agente remoto

**Branch**: `022-agent-settings` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Tabla `settings` (clave/valor genérico) + `GET`/`PUT /api/settings` por el despacho RPC.

## Technical Context

**Storage**: `V7__settings.sql` — tabla nueva `settings(key PRIMARY KEY, value, updated_at)`.

**Testing**: `cargo test` + test `dispatch()` de extremo a extremo.

## Constitution Check

Sin violaciones — mismo análisis que rondas anteriores. Nota: el Principio VI de la constitución
describe el mecanismo de ajustes en BD con recarga en caliente; esta ronda implementa el
almacenamiento, no la recarga en caliente de ningún servicio (no hay ninguno que la necesite
todavía en el agente — ver Assumptions de spec.md).

## Project Structure

```text
agent/
├── migrations/V7__settings.sql
├── src/domain/settings.rs   # nuevo: get_all/set_many
└── src/rpc/dispatch.rs      # + rutas /api/settings
```
