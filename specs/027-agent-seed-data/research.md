# Research: Arranque y datos semilla del agente remoto

## R1 — Orden de siembra preserva el hueco de FR-002 sobre `members` (ver spec.md Assumptions)

**Decisión**: `seed_data_if_empty` siembra en el mismo orden que `SeedDataService.InitializeAsync`
(.NET): miembros de ejemplo, luego categorías, proveedores, locales, artículos, equivalencias — y
se llama **después** de `seed_admin_if_empty`. Igual que en .NET, esto hace que la comprobación
"tabla `members` vacía" del seed de miembros de ejemplo nunca sea cierta en un arranque real (el
admin ya ocupa la tabla).

**Rationale**: replicar el comportamiento observado, no una interpretación de la intención — mismo
criterio que otros hallazgos "CONTRADICTED"/"INFERRED" ya documentados en las specs retrospectivas
de este proyecto (p. ej. `specs/012` FR-004 sobre `Member.Permissions`).

## R2 — Enriquecimiento idempotente sin `UPDATE` a ciegas

**Decisión**: para cada artículo de la semilla, si ya existe uno con ese nombre, se actualiza
**solo** el campo que esté vacío/nulo (`code`, `vat_rate`, `keywords`), dejando el resto (incluida
`category_id`, `origin`, `is_active`, `description`) intacto — igual que
`SeedGenericArticlesAsync` en .NET, que solo llama a `UpdateAsync` si `needsUpdate` es cierto tras
comprobar cada campo por separado.
