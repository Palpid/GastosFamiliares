# Contrato: operaciones RPC de copias de seguridad

Todas exigen sesión válida.

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/backups` | — | `{ backups: BackupInfoDto[] }` | — |
| `POST /api/backups/trigger` | — | `TriggerBackupResponse` | `500` si falla la creación |
| `POST /api/backups/{filename}/restore` | — | vacío | `400` recorrido de rutas; `404` fichero inexistente |
| `GET /api/backups/settings` | — | `BackupSettingsDto` | — |
| `PUT /api/backups/settings` | `UpdateBackupSettingsRequest` | `BackupSettingsDto` | `400` si `telegramChannelId` no es numérico (FR-008) |
| `GET /api/backups/status` | — | `BackupStatusResponse` | — |

`BackupInfoDto`: `{ filename, date, sizeBytes }` (sin `dbSize`/`imageCount` — no hay imágenes que
contar en esta ronda, ver spec.md Assumptions).
