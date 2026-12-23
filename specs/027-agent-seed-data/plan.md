# Implementation Plan: Arranque y datos semilla del agente remoto

**Branch**: `027-agent-seed-data` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Sin migración ni ruta RPC nueva — esta capacidad corre una sola vez al arrancar (`main.rs`), no se
invoca desde el portal remoto. Extiende `storage::seed_admin_if_empty` y añade
`storage::seed_data_if_empty` (miembros/categorías/proveedores/locales/artículos/equivalencias).

## Technical Context

**Storage**: sin cambios de esquema — usa `members`, `categories`, `providers`, `locations`,
`generic_articles`, `article_equivalences`, todas ya existentes.

**Testing**: `cargo test` (cada tabla, idempotencia SC-002, enriquecimiento FR-003).

## Constitution Check

Sin violaciones.

## Project Structure

```text
agent/src/storage/
├── mod.rs          # seed_admin_if_empty extendido (nombre/Telegram/permisos/ingreso)
└── seed_data.rs     # nuevo: seed_data_if_empty(conn) — el resto de la semilla
```

`main.rs` llama a `storage::seed_data::seed_data_if_empty(&conn)` justo después de
`seed_admin_if_empty`, antes de arrancar la conexión con el control plane.
