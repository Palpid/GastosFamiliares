# Research: Gestión de miembros a través del agente remoto

Sin `NEEDS CLARIFICATION`. Una única decisión no trivial:

## R1 — Extender `members` sin romper el login existente

**Decisión**: `V4__members_full.sql` solo añade columnas (`name TEXT NOT NULL DEFAULT ''`,
`type TEXT NOT NULL DEFAULT 'Adult'`, `telegram_id INTEGER`, `permissions TEXT NOT NULL DEFAULT ''`,
`monthly_income REAL NOT NULL DEFAULT 0`) — nunca toca `username`/`password_hash`/`role`/
`is_active`, que `agent/src/auth/login.rs` ya usa en producción desde `specs/017`.

**Rationale**: FR-007 exige que el login siga funcionando sin cambios; una migración puramente
aditiva sobre columnas nuevas no puede romperlo (mismo criterio que `V3__tickets_full.sql` de
`specs/018`).

**Alternatives considered**: crear una tabla `member_profiles` separada (1:1 con `members`) para no
tocar la tabla de login en absoluto — rechazado por añadir un JOIN a cada operación sin beneficio:
`ALTER TABLE ADD COLUMN` ya es seguro y es el patrón ya validado en `specs/018`.
