# Data Model: Gestión de miembros a través del agente remoto

## `members` (extiende `V1__initial_schema.sql`)

| Columna | Tipo | Nulo | Nota |
|---|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | no | ya existente |
| `username` | `TEXT UNIQUE` | sí | ya existente |
| `password_hash` | `TEXT` | sí | ya existente |
| `role` | `TEXT NOT NULL DEFAULT 'User'` | no | ya existente |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | no | ya existente |
| `name` | `TEXT NOT NULL DEFAULT ''` | no | nueva |
| `type` | `TEXT NOT NULL DEFAULT 'Adult'` | no | nueva — `Adult`\|`Child`, sin efecto funcional (FR-004 de `specs/012`, preservado) |
| `telegram_id` | `INTEGER` | sí | nueva — `UNIQUE` lógico (no se fuerza a nivel de esquema porque el admin sembrado no tiene uno; validado en dominio si hace falta) |
| `permissions` | `TEXT NOT NULL DEFAULT ''` | no | nueva — texto libre, sin efecto funcional |
| `monthly_income` | `REAL NOT NULL DEFAULT 0` | no | nueva |

Sin tablas nuevas — solo extiende la ya existente.
