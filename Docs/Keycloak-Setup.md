# Configuración de Keycloak (specs/017 + specs/037)

Documenta la configuración real en Keycloak necesaria para el agente + mcp-gateway,
por si hubiera que reinstalar/recrear el realm o los clientes desde cero.

- **Instancia**: `https://auth.example.com`
- **Realm de negocio**: `control_gastos`
- Las familias NO se modelan como Keycloak Organizations ni Groups — el realm es un
  pool de usuarios compartido sin concepto de familia. La separación por familia es
  100% responsabilidad del agente local (tabla `member_keycloak_links` en su SQLite
  por instancia). Ver spec 037 para el contexto completo.

## Cliente público: `control-gastos-web`

Usado por `McpLinkPage.tsx` (frontend) para el flujo Authorization Code + PKCE de
vinculación Keycloak↔Member (specs/037 T017).

| Campo | Valor |
|---|---|
| Client ID | `control-gastos-web` |
| Client type | OpenID Connect, público (**Client authentication: Off**) |
| Standard flow | On |
| Direct access grants / Implicit / Service account roles | Off |
| PKCE Method | `S256` |
| Valid redirect URIs | `http://localhost:5173/*`, `https://gastosfamiliares.example.com/*` |
| Web origins | `http://localhost:5173`, `https://gastosfamiliares.example.com` |

Configurado en el frontend vía `frontend/.env.worker` (committeado, sin secretos —
cliente público):

```
VITE_KEYCLOAK_BASE_URL=https://auth.example.com
VITE_KEYCLOAK_REALM=control_gastos
VITE_KEYCLOAK_CLIENT_ID=control-gastos-web
```

## Cliente confidencial: `mcp-gateway`

Usado por `mcp-gateway/crates/keycloak-admin` (T007) para dar de alta/bloquear
usuarios vía la Keycloak Admin REST API (client-credentials grant), disparado
cuando un Member activa/desactiva el MCP (T008-T011).

| Campo | Valor |
|---|---|
| Client ID | `mcp-gateway` |
| Client type | OpenID Connect, confidencial (**Client authentication: On**) |
| Standard flow | Off |
| Service account roles | **On** |
| Service account role asignado | `manage-users` del cliente `realm-management` |

**Cómo recrearlo si se pierde**:
1. Clients → Create client → Client ID `mcp-gateway`, Next.
2. Capability config: Client authentication **On**, desmarcar Standard flow, marcar
   Service account roles. Next → Save (dejar Login settings vacío, no aplica).
3. Pestaña **Service account roles** → Assign role → Filter by clients → buscar
   `manage-users` (Client ID `realm-management`) → Assign.
4. Pestaña **Credentials** → copiar el Client Secret generado.

El secreto vive solo en `mcp-gateway/.env` (gitignored, plantilla en
`mcp-gateway/.env.example`) como `KEYCLOAK_ADMIN_CLIENT_SECRET`. Si se pierde, la
pestaña Credentials tiene un botón "Regenerate".

## Otros clientes del realm (no tocados por specs/017/037)

`account`, `account-console`, `admin-cli`, `broker`, `realm-management`,
`security-admin-console` — clientes estándar que Keycloak crea por defecto en
cualquier realm nuevo, sin configuración manual añadida.
