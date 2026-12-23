# Implementation Plan: Proveedores y ubicaciones a través del agente remoto

**Branch**: `020-agent-providers-locations` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Añadir `provider_types`, `providers`, `locations` a la SQLite del agente y su CRUD por el
despacho RPC genérico, mismo patrón que `specs/018`/`specs/019`.

## Technical Context

**Storage**: `V5__providers_locations.sql` (aditiva) — 3 tablas nuevas.

**Testing**: `cargo test` + un test `dispatch()` de extremo a extremo por operación de escritura
(camelCase, lección fija desde `specs/018`).

## Constitution Check

Mismo análisis que `specs/018`/`specs/019` — sin violaciones.

## Project Structure

```text
agent/
├── migrations/V5__providers_locations.sql
├── src/domain/providers.rs   # nuevo: provider_types (resolve-or-create) + providers + locations
└── src/rpc/dispatch.rs       # + rutas /api/providers*, /api/locations*
```
