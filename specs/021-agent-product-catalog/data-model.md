# Data Model: Catálogo de productos a través del agente remoto

## `categories` (nueva)

| Columna | Tipo | Nota |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | |
| `name` | `TEXT NOT NULL` | |
| `description` | `TEXT` | |
| `parent_category_id` | `INTEGER` | persistido, sin lógica de árbol (Assumptions de spec.md) |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | |

## `generic_articles` (extiende `V3__tickets_full.sql`)

| Columna | Tipo | Nota |
|---|---|---|
| `id`, `name`, `category_id` | — | ya existentes desde `specs/018` |
| `origin` | `TEXT NOT NULL DEFAULT 'Manual'` | nueva — `Manual`\|`Predefinido` |
| `is_active` | `INTEGER NOT NULL DEFAULT 1` | nueva |
| `code` | `TEXT` | nueva |
| `vat_rate` | `REAL` | nueva |
| `keywords` | `TEXT` | nueva |
| `description` | `TEXT` | nueva |

## `article_equivalences` — sin cambios de esquema (ya existente desde `specs/018`)
