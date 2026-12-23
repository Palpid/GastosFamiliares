# Contrato RPC: `specs/029-agent-rest-api-auth`

## `GET /api/auth/me`

Requiere sesión válida (token en el payload cifrado, como toda operación salvo el login).

**Request**: `{ "token": "<jwt-de-sesion>" }`

**Response 200**:
```json
{ "id": 1, "name": "Ana Admin", "username": "ana", "role": "Admin" }
```

**Errores**: 401 (token ausente/inválido/expirado), 404 (el miembro del token ya no existe).
