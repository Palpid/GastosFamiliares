# Research: Catálogo de productos a través del agente remoto

## R1 — Extender `generic_articles` sin romper la normalización de `specs/018`

**Decisión**: `V6__product_catalog.sql` solo añade columnas a `generic_articles`
(`origin TEXT NOT NULL DEFAULT 'Manual'`, `is_active INTEGER NOT NULL DEFAULT 1`, `code TEXT`,
`vat_rate REAL`, `keywords TEXT`, `description TEXT`) — no toca `id`/`name`/`category_id`, que
`domain::tickets::normalize_line` ya usa desde `specs/018`.

**Rationale**: mismo criterio que `V4`/`V5` — aditiva, no rompe consumidores existentes.

## R2 — Nombre duplicado (FR-001)

**Decisión**: `generic_articles.name` ya es `UNIQUE` desde `V3` (creada para la normalización). Al
crear, se comprueba primero con un `SELECT` explícito para devolver `DomainError::Conflict` con el
mensaje de negocio exacto en vez de dejar que el `UNIQUE` de SQLite devuelva un error genérico de
integridad — mismo criterio que `ProviderUseCases`/`GenericArticleUseCases` del backend .NET
(comprobación explícita antes del `INSERT`, no delegada al motor de BD).

## R3 — Origen no reconocido (FR-002)

**Decisión**: si `origin` no es exactamente `"Manual"` o `"Predefinido"` (comparación exacta, sin
normalizar mayúsculas — igual que el `Enum.TryParse` de .NET con `ignoreCase: true`, que si acepta
variantes de mayúsculas pero no valores arbitrarios), se guarda como `"Manual"`. Replicado con
`match request.origin.as_deref() { Some(s) if s.eq_ignore_ascii_case("predefinido") => "Predefinido", _ => "Manual" }`.
