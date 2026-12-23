# Implementation Plan: Informes y exportación CSV a través del agente remoto

**Branch**: `026-agent-reports` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

5 consultas de solo lectura + su exportación CSV, reutilizando el mismo patrón de agregación de
`specs/025-agent-dashboard` sobre las mismas tablas. Sin migración nueva.

## Technical Context

**Storage**: sin cambios de esquema.

**Testing**: `cargo test` (5 tipos de informe + exportación CSV con escapado) + test `dispatch()`.

## Constitution Check

Sin violaciones.

## Project Structure

```text
agent/
├── src/domain/reports.rs   # nuevo: get_report(type, filter) + export_csv
└── src/rpc/dispatch.rs     # + rutas /api/reports/{type}, /api/reports/{type}/export
```
