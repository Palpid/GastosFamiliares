# Contrato: operaciones RPC de informes

Exigen sesión válida. `{type}` es uno de: `AportacionVsGasto`, `EvolucionTemporal`, `TopProductos`,
`TopCategorias`, `ConsumoArticulo`.

| Operación | Payload | Respuesta 200 |
|---|---|---|
| `GET /api/reports/{type}` | `{ fromDate?, toDate?, articleId?, groupBy? }` en el body | `ReportResponse` |
| `GET /api/reports/{type}/export` | igual que arriba | `{ csv: string }` (research.md R2) |
