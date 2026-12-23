# Implementation Plan: Dashboard analítico a través del agente remoto

**Branch**: `025-agent-dashboard` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Una única operación RPC de solo lectura que agrega sobre las tablas ya existentes — sin migración
nueva, sin escritura.

## Technical Context

**Storage**: sin cambios de esquema.

**Testing**: `cargo test` (agregaciones con datos sembrados) + test `dispatch()` de extremo a
extremo.

## Constitution Check

Sin violaciones.

## Project Structure

```text
agent/
├── src/domain/dashboard.rs   # nuevo: get_summary(conn, from, to)
└── src/rpc/dispatch.rs       # + ruta /api/dashboard/summary
```
