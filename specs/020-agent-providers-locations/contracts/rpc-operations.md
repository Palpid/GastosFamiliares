# Contrato: operaciones RPC de proveedores y ubicaciones

Todas exigen sesión válida.

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/providers` | — | `ProviderResponse[]` | — |
| `GET /api/providers/{id}` | — | `ProviderResponse` | `404` |
| `POST /api/providers` | `CreateProviderRequest` | `ProviderResponse` | — |
| `PUT /api/providers/{id}` | `UpdateProviderRequest` | `ProviderResponse` | `404` |
| `DELETE /api/providers/{id}` | — | vacío | `404`; `409` si tiene ubicaciones/tickets (FR-002) |
| `GET /api/locations` | — | `LocationResponse[]` | — |
| `GET /api/locations?providerId=` | `{ providerId }` en el body (igual convención que `TicketFilter`) | `LocationResponse[]` filtradas | — |
| `GET /api/locations/{id}` | — | `LocationResponse` | `404` |
| `POST /api/locations` | `CreateLocationRequest` | `LocationResponse` | — |
| `PUT /api/locations/{id}` | `UpdateLocationRequest` | `LocationResponse` | `404` |
| `DELETE /api/locations/{id}` | — | vacío | `404` |

Nota sobre `GET /api/locations` con filtro: el frontend hoy (`locations.getAll(providerId?)`) usa
query string sobre el canal self-hosted; por el canal remoto, igual que `tickets.getAll`
(`specs/018`), el filtro viaja en el body JSON, no en la URL — la operación RPC es la misma
`"GET /api/locations"` con o sin `providerId` en el payload.
