# Research: Proveedores y ubicaciones a través del agente remoto

## R1 — Catálogo abierto de tipos (FR-001)

**Decisión**: `provider_types(id, name UNIQUE COLLATE NOCASE)`. Resolver un tipo es: `SELECT id,
name FROM provider_types WHERE name = ?1 COLLATE NOCASE`; si existe, se devuelve su grafía
canónica ya almacenada (no la recién tecleada); si no, `INSERT` y se usa la recién creada — mismo
comportamiento que `ProviderUseCases.ResolveTypeAsync` del backend .NET.

**Rationale**: `COLLATE NOCASE` delega la comparación insensible a mayúsculas en SQLite en vez de
normalizar en Rust (menos código, mismo resultado, ya usado implícitamente por el `UNIQUE` de
`generic_articles.name`/`article_equivalences.specific_text` en `specs/018`, aunque ahí no hacía
falta insensibilidad a mayúsculas).

## R2 — Borrado de proveedor con dependientes (FR-002)

**Decisión**: antes de `DELETE`, contar filas en `locations` y `tickets` con ese `provider_id`; si
alguna cuenta es > 0, `DomainError::Conflict` con el mensaje exacto (`"No se puede eliminar «{name}»:
tiene {N} ubicación(es) y {M} ticket(s) asociados. Desactívalo en su lugar."`) — mismo texto que el
backend .NET, mapeado a 409 por `contracts/http-api-gateway.md` §4.

**Rationale**: replica el comportamiento ya CONFIRMED sin reinterpretarlo; el agente no tiene
constraints FK activas para `provider_id` en `tickets` (columna sin `REFERENCES` física, ver
`specs/018` data-model.md), así que sin esta comprobación explícita el borrado no fallaría solo —
haría falta implementarla igual que en .NET, no delegarla a SQLite.
