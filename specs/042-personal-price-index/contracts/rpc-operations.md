# Contrato: evolución de precios e IPC personal

Todas exigen sesión válida. Rutas nuevas, módulo `domain::price_index` (research.md Decisión 6) —
no reutilizan el despacho genérico `POST /api/reports` de `specs/026`/`specs/041`.

## `GET /api/price-index/settings` (US3)

**Response**: `PriceIndexSettings` (ver data-model.md) — `null`/ausente en ambos campos si el
periodo base todavía no se ha configurado.

## `PUT /api/price-index/settings` (US3)

**Body**: `{ baseFromDate: string, baseToDate: string }`. Upsert de
`PriceIndex:BaseFromDate`/`PriceIndex:BaseToDate` en `settings` (mecanismo ya existente,
Principio VI). No valida que el rango tenga compras — un periodo base sin compras simplemente
produce una cesta vacía (índice no calculable, error explícito al consultarlo).

## `GET /api/price-index/evolution?genericArticleId=X&fromDate=&toDate=` (US1)

**Response**: `ArticlePriceEvolution` (data-model.md). `genericArticleId` obligatorio;
`fromDate`/`toDate` opcionales (por defecto, todo el histórico disponible del artículo).

## `GET /api/price-index/spend-decomposition` (US2)

**Query**: `genericArticleId` **o** `categoryId` (mutuamente excluyentes) +
`period1From`/`period1To`/`period2From`/`period2To`.

**Response**: `ArticleSpendDecomposition` o `CategorySpendDecomposition` (data-model.md) según cuál
de los dos identificadores se envió.

## `GET /api/price-index/ipc?toDate=` (US3)

**Response**: `PersonalPriceIndex` (data-model.md). Requiere `PriceIndexSettings` ya configurado
(error de validación explícito si no) — `periodFrom`/`periodTo` del periodo consultado se derivan
de `toDate` (mismo mes que `toDate`, día 1 a `toDate`) igual que el resto de informes del sistema.

## `GET /api/price-index/establishment-comparison?genericArticleId=X&fromDate=&toDate=` (US4)

**Response**: `EstablishmentPriceComparison` (data-model.md). Convive con
`reports.rs::comparacion_precio_articulo` de `specs/041` sin sustituirla (research.md Decisión 5).

## MCP (obligatorio)

6 tools nuevas en `mcp-gateway/bin/mcp-server/src/tools.rs`, cada una reenviando 1:1 a su ruta:

| Tool | Ruta |
|---|---|
| `gastos_get_price_index_settings` | `GET /api/price-index/settings` |
| `gastos_set_price_index_settings` | `PUT /api/price-index/settings` |
| `gastos_get_price_evolution` | `GET /api/price-index/evolution` |
| `gastos_get_spend_decomposition` | `GET /api/price-index/spend-decomposition` |
| `gastos_get_personal_ipc` | `GET /api/price-index/ipc` |
| `gastos_compare_establishment_prices` | `GET /api/price-index/establishment-comparison` |

Actualizar el test de conteo de herramientas (`el_catalogo_registra_todas_las_herramientas_...`)
en el mismo commit.
