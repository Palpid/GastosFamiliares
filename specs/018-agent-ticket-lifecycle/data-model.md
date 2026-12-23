# Data Model: Ciclo de vida completo de tickets a través del agente remoto

Espejo del modelo relacional ya vigente en el backend .NET (`GastosFamiliares.Domain.Entities`),
portado a SQLite en `agent/migrations/V3__tickets_full.sql`. Sin cambios de negocio — solo el mismo
modelo, disponible también para el agente.

## `tickets` (extiende `V2__tickets_minimal.sql`)

| Columna | Tipo SQLite | Nulo | Nota |
|---|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | no | ya existente (V2) |
| `description` | `TEXT` | sí | ya existente (V2); pasa a nullable — un gasto manual puede no traer descripción |
| `ticket_date` | `TEXT` (ISO 8601) | no | ya existente (V2) |
| `total` | `REAL` | no | ya existente (V2) |
| `image_path` | `TEXT` | sí | nueva |
| `received_date` | `TEXT` (ISO 8601 datetime) | no | nueva, default `CURRENT_TIMESTAMP` |
| `registered_by_member_id` | `INTEGER` | no | nueva, FK a `members.id` |
| `processing_status` | `TEXT` | no | nueva — `Pending`\|`Processing`\|`Completed`\|`Failed` |
| `validation_status` | `TEXT` | no | nueva — `Pending`\|`Valid`\|`Invalid`\|`NeedsReview` |
| `provider_id` | `INTEGER` | sí | nueva — FK lógica a proveedor (`specs/005`, aún no portado; se guarda sin FK física) |
| `location_id` | `INTEGER` | sí | nueva — igual que `provider_id` |
| `ticket_number` | `TEXT` | sí | nueva |
| `cashier` | `TEXT` | sí | nueva |
| `tax_base` | `REAL` | no | nueva, default `0` |
| `vat_total` | `REAL` | no | nueva, default `0` |
| `type` | `TEXT` | no | nueva — `Gasto`\|`Ingreso`, default `Gasto` |
| `entry_method` | `TEXT` | no | nueva — `Telegram`\|`Web`\|`Manual`\|`BankStatement` |
| `confidence` | `REAL` | sí | nueva — confianza de IA, `NULL` para entradas manuales |

## `ticket_lines` (nueva)

| Columna | Tipo | Nulo | Nota |
|---|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | no | |
| `ticket_id` | `INTEGER` | no | FK `tickets.id`, `ON DELETE CASCADE` a nivel de aplicación (FR-004; ver Nota de borrado) |
| `original_text` | `TEXT` | no | |
| `specific_article` | `TEXT` | sí | |
| `generic_article` | `TEXT` | sí | |
| `category` | `TEXT` | sí | |
| `quantity` | `REAL` | no | |
| `unit` | `TEXT` | sí | |
| `unit_price` | `REAL` | no | |
| `line_total` | `REAL` | no | |
| `vat_rate` | `REAL` | no | |
| `confidence` | `REAL` | sí | |
| `generic_article_code` | `TEXT` | sí | |
| `article_type` | `TEXT` | sí | |
| `has_vat_breakdown` | `INTEGER` | sí | booleano 0/1, igual convención que el DTO .NET (`HasVatBreakdown`) |
| `tax_base` | `REAL` | sí | |
| `vat_amount` | `REAL` | sí | |
| `requires_review` | `INTEGER` | sí | booleano 0/1 |
| `classification_source` | `TEXT` | sí | |

## `expense_splits` (nueva)

| Columna | Tipo | Nulo | Nota |
|---|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | no | |
| `ticket_id` | `INTEGER` | no | FK `tickets.id` |
| `member_id` | `INTEGER` | no | FK `members.id` |
| `percentage` | `REAL` | no | 0–100, suma de todos los repartos de un ticket = 100 ± tolerancia |
| `amount` | `REAL` | no | suma de todos los repartos de un ticket = `tickets.total` ± tolerancia |

## `contribution_splits` (nueva)

Misma forma que `expense_splits` — reparto de la **aportación** (quién paga) frente al reparto del
**gasto** (a quién corresponde), ambos conceptos ya distintos en `specs/003-expense-splits`.

## `generic_articles` (nueva, subconjunto mínimo de `specs/004-product-catalog`)

| Columna | Tipo | Nulo | Nota |
|---|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | no | |
| `name` | `TEXT` | no | `UNIQUE` |
| `category_id` | `INTEGER` | sí | FK lógica a categoría (`specs/004`, no portado aún) |

## `article_equivalences` (nueva)

| Columna | Tipo | Nulo | Nota |
|---|---|---|---|
| `id` | `INTEGER PRIMARY KEY AUTOINCREMENT` | no | |
| `specific_text` | `TEXT` | no | `UNIQUE` |
| `generic_article_id` | `INTEGER` | no | FK `generic_articles.id` |

## `members` (ya existente desde `V1__initial_schema.sql` — sin cambios)

**Corrección frente a la versión original de este documento**: no es una tabla nueva de esta
feature. Ya la creó `specs/017-remote-local-agent` (T008) para el login local, con columnas
`id`/`username`/`password_hash`/`role`/`is_active` (sin `name`). `expense_splits`/
`contribution_splits` la referencian por `id` tal cual — sin duplicarla ni añadirle columnas.

## Nota de borrado en cascada (FR-004)

Igual que en `TicketReviewUseCases.DeleteAsync` (.NET): el borrado se gestiona **explícitamente en
código de aplicación** (`agent/src/domain/tickets.rs::delete`), no delegado a
`ON DELETE CASCADE` de SQLite — mismo orden (líneas → repartos de gasto → repartos de aportación →
cabecera), dentro de una única transacción SQLite para que sea atómico.

## Reglas de validación heredadas (sin cambio de negocio)

- Guardar una revisión (`FR-001`) sustituye por completo líneas y ambos tipos de reparto — borrar
  todo lo existente del ticket e insertar lo recibido, dentro de una transacción.
- La suma de `percentage` de cada tipo de reparto debe ser 100 ± 0.01; la suma de `amount` debe
  igualar `tickets.total` ± tolerancia proporcional — mismo cálculo que
  `TicketReviewUseCases.ValidateSplitPercentages`/`ValidateSplitAmounts`.
- Transición de `validation_status` a `Pending` desde cualquier operación de esta capacidad se
  rechaza explícitamente (FR-002).
