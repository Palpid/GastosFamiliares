# Contrato: operación RPC del dashboard

Exige sesión válida.

| Operación | Payload | Respuesta 200 |
|---|---|---|
| `GET /api/dashboard/summary` | `{ fromDate, toDate }` en el body | `DashboardSummaryResponse` |
