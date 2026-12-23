# Quickstart: validar copias de seguridad a través del agente remoto

1. `GET /api/backups/settings` sin configurar nunca → `retentionDays: 30`, programación diaria a
   las 3:00 (FR-006).
2. `PUT /api/backups/settings` con `telegramChannelId: "no-es-un-numero"` → `400` (FR-008).
3. `POST /api/backups/trigger` → `200`, fichero `.sqlite` real en el directorio de backups.
4. `GET /api/backups` → incluye el fichero del paso 3, con tamaño > 0.
5. Crear un miembro, disparar otra copia, borrar el miembro, `POST /api/backups/{filename}/restore`
   con la copia del paso 3 → el miembro del paso 3 (si existía) vuelve a estar presente.
6. `POST /api/backups/../../etc/restore` (intento de recorrido de rutas) → `400` (FR-010).
7. `dotnet test` sigue en verde.
