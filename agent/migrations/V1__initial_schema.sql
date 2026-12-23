-- V1 — esquema inicial del agente (specs/017-remote-local-agent, Foundational T009).
-- Migraciones siempre aditivas (continúa el Principio II de la constitución del proyecto .NET,
-- reimplementado aquí sin Evolve — ver research.md R4).

-- Tabla genérica de metadatos locales del agente (uso libre, no ligada a ninguna capacidad de
-- negocio concreta) — confirma que el mecanismo de migraciones funciona desde el primer arranque.
CREATE TABLE IF NOT EXISTS agent_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Subconjunto MÍNIMO de specs/012-member-management necesario para que el login local (US1,
-- FR-004) funcione. NO es el port completo de esa capacidad (permisos, Telegram, ingresos
-- mensuales, etc. quedan fuera — ver T044 y la "Nota de alcance" de tasks.md): esta tabla solo
-- cubre lo indispensable para validar credenciales y emitir un SessionToken (FR-024).
CREATE TABLE IF NOT EXISTS members (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    username      TEXT UNIQUE,
    password_hash TEXT,
    role          TEXT NOT NULL DEFAULT 'User',
    is_active     INTEGER NOT NULL DEFAULT 1
);
