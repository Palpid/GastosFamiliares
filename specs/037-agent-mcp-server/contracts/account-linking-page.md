# Contrato: página de vinculación `/<InstanceId>/mcp/link`

FR-005 — vincula una cuenta de Keycloak (identidad del cliente MCP) con un `Member` real de la
instancia, usando las credenciales locales ya existentes de ese Member.

## Flujo

1. El usuario llega a `/<InstanceId>/mcp/link` (enlazado desde Ajustes tras activar MCP para su
   propio Member, o desde el mensaje de error que recibe su cliente MCP si intenta usar
   herramientas sin vínculo todavía).
2. Si no hay sesión de Keycloak activa en el navegador, la página redirige al login de Keycloak
   primero (flujo OAuth estándar, mismo realm que ya usa el `mcp-gateway`).
3. Con sesión de Keycloak activa, la página pide username + password LOCALES del Member (mismo
   formulario que el login normal del backoffice, `specs/017` User Story 1) — nunca pide de nuevo
   la contraseña de Keycloak.
4. El formulario se envía por el canal ya cifrado (secureChannel.ts, sin protocolo nuevo) contra
   una operación nueva del agente equivalente a `POST /api/Members/link-keycloak` con
   `{ username, password }` — el `sub`/email de Keycloak los aporta la propia página (ya los tiene
   de su sesión de Keycloak), no el formulario.
5. El agente verifica las credenciales (mismo criterio que `auth::login`) y, si son válidas,
   persiste el vínculo (`member_keycloak_links`, ver data-model.md) y responde éxito.
6. La página confirma "cuenta vinculada" — a partir de aquí, el cliente MCP que use ese token de
   Keycloak puede invocar herramientas contra esa instancia.

## Errores

- Credenciales locales incorrectas → mismo mensaje genérico que el login normal (nunca revela si
  el usuario existe o no).
- El `sub` de Keycloak ya está vinculado a OTRO Member (de esta o de otra instancia) → error
  explícito, sin sobrescribir el vínculo existente (mismo criterio 1:1 de spec.md Assumptions).
- `mcp_enabled` del Member es `false` en el momento de vincular → se permite vincular igualmente
  (el vínculo y el interruptor son independientes; sin vínculo tampoco hay acceso aunque
  `mcp_enabled` sea `true`, y viceversa — FR-004 exige AMBOS).
