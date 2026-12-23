# Research: Ajustes generales a través del agente remoto

## R1 — Upsert de clave/valor

**Decisión**: `INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP)
ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP` — un solo
`execute` por clave dentro de una transacción, sin `SELECT` previo (SQLite soporta `ON CONFLICT`
nativamente desde hace años, disponible en la versión bundled).

**Rationale**: mismo comportamiento que `ISettingsProvider.SetManyAsync` (.NET) — crear si no
existe, actualizar si existe — con una sola sentencia por clave, sin round-trip extra.
