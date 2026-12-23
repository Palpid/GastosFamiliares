# Contrato: informes ampliados y recurrentes

Todas exigen sesión válida.

## Filtro común (US1)

`ReportFilter` (ver data-model.md) se envía tal cual en el `body` de `POST /api/reports` — mismo
despacho genérico ya existente (`specs/026`), sin ruta nueva. Un campo no aplicable al
`reportType` solicitado se ignora silenciosamente (FR-005).

## Informes nuevos (US2/US3)

| `reportType` | Filtros que usa | Respuesta |
|---|---|---|
| `IngresosGastosAhorro` | periodo | `ReportResponse` — tabla con ingresos, gastos, ahorro neto, % ahorro, variación vs periodo anterior e interanual (`null` si sin datos suficientes) |
| `EvolucionCategoria` | periodo, `categoryId`, agrupación temporal | `ReportResponse` — serie temporal de gasto de esa categoría (y su subárbol) |
| `ComparacionPrecioArticulo` | periodo, `genericArticleId` | `ReportResponse` — precio medio por establecimiento |
| `InformeProveedor` | periodo, `providerId` | `ReportResponse` — gasto total, nº compras, importe medio, desglose |

Mismo mecanismo que los 5 tipos ya existentes — `POST /api/reports` con `reportType` +
`ReportFilter`, `GET /api/reports/{type}/export` para CSV (ya genérico, sin cambio).

## `GET /api/recurring-expenses` (US4, nuevo)

**Response**: `RecurringExpenseProposal[]` (ver data-model.md) — sin filtro de periodo (analiza
todo el histórico disponible para detectar periodicidad).

## MCP (obligatorio)

- `gastos_get_report`/`gastos_export_report_csv`: sin cambio — ya reenvían cualquier `reportType`
  genéricamente, cubren los 4 informes nuevos sin tool dedicada.
- `gastos_list_recurring_expenses`: tool nueva, sin parámetros, reenvía a
  `GET /api/recurring-expenses`.
