# Contrato RPC: `specs/031-agent-ticket-capture-vision`

## `POST /api/tickets/process-image` (interina — ver spec.md "Nota de alcance")

Requiere sesión válida. Crea el ticket `Pending` con la imagen recibida y lo procesa con el
proveedor de visión activo (`Vision:Provider`/`Vision:ApiKey` en ajustes) en un solo paso.

**Request**:
```json
{
  "imageBase64": "<jpeg en base64>",
  "registeredByMemberId": 1,
  "ticketDate": "2026-08-25"
}
```
`ticketDate` es opcional (por defecto, hoy UTC) — la IA puede sobreescribirla si detecta una fecha
distinta en el ticket.

**Response 200**:
```json
{
  "extraction": { "providerName": "Mercadona", "total": 12.5, "lines": [ ... ], ... },
  "isDuplicate": false,
  "errorMessage": null,
  "providerLinked": true
}
```
Si la llamada a la IA falla (red, HTTP no 2xx, JSON inválido), sigue devolviendo **200** — el
ticket queda `Failed` y `errorMessage` describe el fallo (FR-002: nunca 500 por un fallo del
proveedor de IA).

**Errores**:
- `400`: `imageBase64` no es base64 válido; `registeredByMemberId` no existe (`404` en realidad,
  ver nota); `Vision:ApiKey` no configurado; el proveedor activo no está en catálogo y no hay
  overrides `Vision:Model`/`Vision:BaseUrl`.
- `404`: `registeredByMemberId` no corresponde a ningún miembro.
