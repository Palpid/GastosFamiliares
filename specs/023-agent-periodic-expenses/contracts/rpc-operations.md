# Contrato: operaciones RPC de gastos periódicos

Todas exigen sesión válida.

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/periodicexpenses` | — | `PeriodicExpenseResponse[]` | — |
| `GET /api/periodicexpenses/{id}` | — | `PeriodicExpenseResponse` | `404` |
| `POST /api/periodicexpenses` | `CreatePeriodicExpenseRequest` | `PeriodicExpenseResponse` | — |
| `PUT /api/periodicexpenses/{id}` | `UpdatePeriodicExpenseRequest` | `PeriodicExpenseResponse` | `404` |
| `DELETE /api/periodicexpenses/{id}` | — | vacío | `404` |

Sin operación RPC para disparar la generación — es una tarea interna del agente, cada hora
(FR-001), sin contraparte en la API pública (igual que en el sistema .NET).
