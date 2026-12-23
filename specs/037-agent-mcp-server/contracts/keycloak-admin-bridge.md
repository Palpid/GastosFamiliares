# Contrato: API interna de administración de Keycloak (crate `keycloak-admin`)

Expuesta por el `mcp-gateway`, llamada únicamente por agentes (nunca por el control plane ni por
ningún cliente MCP) — FR-005a, FR-005b, FR-009.

## Autenticación

Cada petición MUST ir firmada con la identidad Ed25519 del agente (misma clave que ya usa para el
handshake de conexión al control plane, `specs/017` FR-002a) — el `mcp-gateway` verifica la firma
contra el `InstanceId` reclamado antes de procesar cualquier operación. Sin credencial de
administración de Keycloak distribuida al agente en ningún momento (research.md, Decisión 4).

## Operaciones

### `POST /internal/keycloak/ensure-user`

**Request**: `{ "instanceId": "...", "email": "..." }` (firmado)
**Efecto**: si no existe un usuario de Keycloak con ese email, lo crea con la acción requerida
`UPDATE_PASSWORD` (dispara el correo nativo de Keycloak de verificación/fijar contraseña) —
FR-005a.
**Response**: `{ "created": bool, "sub": "..." }` — el `sub` se usa después para el vínculo
(`domain::members::link_keycloak_account`, iniciado por el propio usuario desde
`/<InstanceId>/mcp/link`, ver `account-linking-page.md`).

### `POST /internal/keycloak/set-password`

**Request**: `{ "instanceId": "...", "email": "...", "password": "..." }` (firmado; el cuerpo
entero viaja por TLS, nunca por el canal del control plane) — FR-005b.
**Efecto**: llama a la API de administración de Keycloak para fijar esa contraseña directamente
(sin marcar `UPDATE_PASSWORD` de nuevo — es un cambio, no un alta).
**Response**: `{ "success": bool }`.

### `POST /internal/keycloak/set-enabled`

**Request**: `{ "instanceId": "...", "email": "...", "enabled": bool }` — FR-009.
**Efecto**: bloquea (`enabled: false`) o desbloquea (`enabled: true`) el usuario de Keycloak —
nunca lo borra.
**Response**: `{ "success": bool }`.

## Errores

Cualquier fallo (Keycloak no disponible, email no encontrado en `set-password`/`set-enabled`)
MUST devolver un error explícito al agente — el agente decide cómo reflejarlo al usuario (p. ej.
"MCP activado localmente, pero no se pudo aprovisionar en Keycloak — reintentará" en vez de fallar
silenciosamente la propia actualización del ajuste local).
