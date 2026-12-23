# Implementation Plan: Catálogo de productos a través del agente remoto

**Branch**: `021-agent-product-catalog` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

## Summary

Añadir `categories` y extender `generic_articles` (ya existente desde `specs/018`) con los campos
que le faltan; CRUD de categorías/artículos y listado+borrado de equivalencias por el despacho RPC.

## Technical Context

**Storage**: `V6__product_catalog.sql` — `CREATE TABLE categories` + `ALTER TABLE generic_articles
ADD COLUMN` (origin, is_active, code, vat_rate, keywords, description). No toca
`article_equivalences` (sin cambios de esquema).

**Testing**: `cargo test` + test `dispatch()` de extremo a extremo por operación de escritura.

## Constitution Check

Mismo análisis que rondas anteriores — sin violaciones.

## Project Structure

```text
agent/
├── migrations/V6__product_catalog.sql
├── src/domain/catalog.rs   # nuevo: categories + generic_articles (extiende) + equivalences (listar/borrar)
└── src/rpc/dispatch.rs     # + rutas /api/categories*, /api/genericarticles*, /api/articleequivalences*
```

Nota de nombres de ruta: el frontend ya usa `/genericarticles` y `/articleequivalences` (sin guion,
`frontend/src/api/client.ts`) — se replican tal cual, no `/generic-articles`.
