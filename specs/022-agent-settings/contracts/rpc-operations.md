# Contrato: operaciones RPC de ajustes generales

| Operación | Payload | Respuesta 200 |
|---|---|---|
| `GET /api/settings` | — | `{ settings: SettingItem[] }` |
| `PUT /api/settings` | `{ settings: SettingItem[] }` | `{ settings: SettingItem[] }` (releído tras el upsert) |

`SettingItem`: `{ key, value, updatedAt }`. Ambas exigen sesión válida.
