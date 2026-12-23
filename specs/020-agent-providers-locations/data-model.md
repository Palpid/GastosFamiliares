# Data Model: Proveedores y ubicaciones a través del agente remoto

## `provider_types` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `name` | `TEXT NOT NULL UNIQUE COLLATE NOCASE` | catálogo abierto, ver research.md R1 |

## `providers` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `name` | `TEXT NOT NULL` | |
| `type` | `TEXT` | grafía canónica resuelta contra `provider_types` |
| `aliases` | `TEXT` | |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | |

## `locations` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `provider_id` | `INTEGER NOT NULL REFERENCES providers(id)` | |
| `name` | `TEXT NOT NULL` | |
| `address` | `TEXT` | |
| `city` | `TEXT` | |
| `postal_code` | `TEXT` | |
| `nif` | `TEXT` | |
| `phone` | `TEXT` | |
| `email` | `TEXT` | |
| `website` | `TEXT` | |
| `type` | `TEXT` | |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | |
