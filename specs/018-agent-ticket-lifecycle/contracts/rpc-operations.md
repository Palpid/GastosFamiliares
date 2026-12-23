# Contrato: operaciones RPC del ciclo de vida de tickets

Extiende `specs/017-remote-local-agent/contracts/http-api-gateway.md` §1 (operación =
`"<MÉTODO> <ruta>"`, misma ruta que ya usa `frontend/src/api/client.ts` contra el backend .NET) con
las 8 operaciones de esta feature. El cuerpo (payload) de cada operación es el mismo JSON que ya
viaja hoy al backend .NET (mismos DTOs `Application/DTOs/TicketDtos.cs`, en `camelCase`), cifrado
por `SessionCipher` antes de transportarse (sin cambios respecto al contrato ya vigente).

Todas exigen sesión válida (`require_session`, FR-024) — sin excepciones.

| Operación | Payload de entrada | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/tickets` | `TicketFilterRequest` (query params ya traducidos a JSON por `secureChannel.ts`) | `TicketResponse[]` | — |
| `GET /api/tickets/ids` | igual que arriba | `number[]` (ids en el mismo orden que el listado) | — |
| `GET /api/tickets/{id}` | — | `TicketDetailResponse` | `404` si no existe |
| `POST /api/tickets` | `CreateManualExpenseRequest` | `TicketDetailResponse` (líneas con ids reales, no placeholders negativos — mejora sobre el .NET actual, ver Nota) | `404` si `registeredByMemberId` no existe |
| `PUT /api/tickets/{id}/review` | `SaveTicketReviewRequest` | `TicketDetailResponse` | `404` si no existe; `400` si los repartos no cuadran (FR-001, ver data-model.md) |
| `DELETE /api/tickets/{id}` | — | cuerpo vacío | `404` si no existe |
| `PATCH /api/tickets/{id}/status` | `StatusTransitionRequest` (`{ "status": "Valid"|"Invalid"|"NeedsReview" }`) | `{ id, validationStatus, processingStatus }` | `404` si no existe; `400` si `status` es `Pending` o desconocido (FR-002) |
| `GET /api/tickets/{id}/image` | — | `{ contentType, dataBase64 }` (ver `research.md` R3) | `404` si no existe el ticket o no tiene imagen |
| `POST /api/tickets/normalize` | `NormalizeRequest` (`{ specificText, genericArticleName? }`) | `NormalizeResult` | — (nunca falla por "no encontrado": devuelve `found: false` si no hay equivalencia ni se pudo crear) |

## Nota — placeholders de línea al crear gasto manual

El backend .NET (`TicketManualExpenseUseCases.CreateManualExpenseAsync`) devuelve las líneas recién
creadas con `id` placeholder negativo (`-(i+1)`) porque no vuelve a leer de BD tras el insert. El
agente Rust, al hacer el insert dentro de la misma conexión SQLite, puede leer el `id` real
(`last_insert_rowid()`) sin coste adicional — se devuelve el id real. Esto es una mejora estricta
(el frontend nunca depende de que sea negativo; solo lo usa como clave React) y no rompe ningún
contrato: **decisión de diseño, no un requisito nuevo**, documentada aquí para que quien la revise
no la confunda con una regresión de paridad.

## Mapeo de errores (hereda `contracts/http-api-gateway.md` §4 del agente)

- Entidad no encontrada (`ticket`, `member`) → `404`.
- Validación de negocio fallida (repartos que no cuadran, transición a `Pending`, `status`
  desconocido) → `400`.
- Cualquier otro fallo no anticipado → `500`, cuerpo vacío (igual que ya hace `dispatch.rs` para
  errores no mapeados).
