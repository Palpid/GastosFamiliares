# Research: Copias de seguridad en el agente remoto

## R1 — Snapshot consistente vía `VACUUM INTO`, fichero `.sqlite` directo

**Decisión**: `conn.execute_batch(&format!("VACUUM INTO '{path}'"))` — mismo mecanismo que
`VacuumDatabaseAsync` del backend .NET, nativo de SQLite: crea una copia consistente sin bloquear
la conexión en uso. El resultado se guarda directamente como `backup_<timestamp>.sqlite` (sin
`.zip`/`metadata.json`/imágenes — spec.md Assumptions).

**Rationale**: `VACUUM INTO` ya es la primitiva real que usa .NET para la consistencia (FR-001);
envolverlo en un `.zip` sin contenido adicional real (no hay imágenes que empaquetar todavía)
sería forma sin sustancia.

## R2 — Retención y estado como claves de `settings`

**Decisión**: la retención lee `Backup:RetentionDays` de la tabla `settings` ya existente
(`specs/022`) — sin tabla nueva. El estado del último backup (fecha/éxito/error) se guarda también
como claves de `settings` (`Backup:LastDate`, `Backup:LastSuccess`, `Backup:LastError`) en vez de
recalcularse de `ListBackupsAsync` como hace .NET (que infiere el estado del backup más reciente en
disco) — más simple y sobrevive a que el propio fichero se haya movido/borrado manualmente.

**Rationale**: reutiliza el mecanismo genérico ya portado (`specs/022`) en vez de crear una tabla
dedicada para tres valores — mismo espíritu que Principio VI de la constitución (config en BD,
sin tabla ad-hoc por feature).

## R3 — Programación diaria por defecto (FR-006)

**Decisión**: la tarea en segundo plano (mismo patrón que `specs/023` R1: conexión SQLite propia)
calcula, cada vez que despierta, los segundos hasta las 3:00 del día siguiente (o de hoy si aún no
han pasado las 3:00), duerme ese tiempo, y entonces comprueba `Backup:Enabled` antes de generar la
copia — si no hay ajuste explícito, `Backup:Enabled` no existe en `settings` y por defecto se
considera activado (igual que `BackupSettingsDto.Enabled` por defecto `false`... ver nota).

**Nota de fidelidad**: `BackupSettingsDto.GetSettings` en .NET usa
`string.Equals(enabledValue, "true", ...)`, que da `false` si `Backup:Enabled` no está configurado
— es decir, **la programación automática está desactivada por defecto** hasta que un administrador
la active explícitamente desde ajustes. Se replica igual: sin la clave `Backup:Enabled = "true"`
explícita, la tarea diaria no crea backups (aunque sigue corriendo su bucle de espera).
