# 063 — Vinculación real de la familia a EntitlementHub

## Objetivo

Hacer que la pestaña "Cuenta EntitlementHub" (`SettingsPage.tsx`) funcione de verdad:
hoy devuelve siempre 400 porque depende de `member_keycloak_links`, una tabla que
ningún camino de producción puede poblar desde que specs/048 retiró Keycloak del
flujo de activación de MCP (`McpLinkPage.tsx`/`linkKeycloak` quedaron inalcanzables:
`getKeycloakConfig()` devuelve `null` sin `VITE_KEYCLOAK_*`, que el pipeline de
despliegue no define).

## Problema

- `agent/src/domain/entitlement_account.rs::resolve_admin_keycloak_sub` exige una fila
  en `member_keycloak_links` para un member con rol `Admin`.
- La única escritura de producción a esa tabla es `link_keycloak_account`, alcanzable
  solo vía `/mcp/link` (Keycloak PKCE) — flujo muerto desde specs/048.
- Resultado: la pestaña EntitlementHub está rota para cualquier familia real.

## Decisión (confirmada con el usuario)

El propio usuario de la familia vincula su cuenta de EntitlementHub por Authorization
Code + PKCE contra el Keycloak de EntitlementHub, usando el client público ya
existente y reutilizable `my-client-id` (realm `my-realm`,
`https://auth.example.com`) — confirmado contra `EntitlementHub/keycloak/realm/
my-realm-export.json` y `Docs/07_integracion_servicios_externos.md:619-625`
de ese repo. No hace falta crear ningún client nuevo; el redirect URI que se use
(`/entitlement-hub/link`) ya cae bajo el wildcard `https://*.example.com/*`.

El `sub` resultante se guarda a nivel de **familia** (no de member concreto, a
diferencia del viejo `member_keycloak_links`) en `agent_meta`, mismo patrón que
`ACCOUNT_ID_META_KEY`.

## Alcance

- Reutilizar tal cual la infraestructura PKCE genérica ya existente en
  `frontend/src/api/keycloakAuth.ts` (`buildAuthorizeUrl`/`startLogin`/
  `parseCallbackParams`/`exchangeCodeForTokens`/sesión cacheada) — es genérica,
  parametrizada por `KeycloakConfig`, no hace falta reimplementarla.
- No se toca el flujo viejo (`McpLinkPage.tsx`, `keycloakAuth.getKeycloakConfig`,
  `linkKeycloak`, `member_keycloak_links`, `link_keycloak_account`,
  `handle_link_keycloak`) — sigue siendo código muerto preexistente, fuera de
  alcance de esta tarea (mismo criterio que specs/048 con `mcp-auth`).

## Tareas

- [x] **T01** (agent/): `entitlement_account.rs` — sustituir
      `resolve_admin_keycloak_sub`/`ADMIN_ROLE` por `store_linked_sub`/
      `resolve_linked_sub` sobre `agent_meta` (clave nueva, p. ej.
      `entitlement_hub_linked_sub`), mismo patrón que `store_account_id`/
      `read_stored_account_id`. `resolve_linked_sub` devuelve
      `DomainError::NotFound` (no `Validation`) si no hay nada vinculado todavía —
      así el 404 ya diferenciado en el frontend (`entitlementHub.getAccount`,
      `client.ts:914-916`, estado `notLinked`) sigue funcionando sin tocarlo.
- [x] **T02** (agent/): `dispatch.rs` — nueva variante `EntitlementHubRoute::Link`
      (`POST /api/entitlement-hub/link`, body `{keycloakSub: String}`,
      `rename_all = "camelCase"` como el resto), llama a `store_linked_sub` tras
      `require_session`. `GetAccount` pasa a usar `resolve_linked_sub` en vez de
      `resolve_admin_keycloak_sub`.
- [x] **T03** (frontend/): `api/keycloakAuth.ts` — añadir
      `getEntitlementHubKeycloakConfig(): KeycloakConfig` con los valores fijos
      confirmados (`baseUrl: 'https://auth.example.com'`,
      `realm: 'my-realm'`, `clientId: 'my-client-id'`) — nunca `null`, a
      diferencia de `getKeycloakConfig()` (no depende de ningún `VITE_*`).
- [x] **T04** (frontend/): `api/client.ts` — tipo `LinkEntitlementHubRequest
      {keycloakSub: string}` + `entitlementHub.link(instanceId, data)` (mismo
      patrón `remoteRequest` que el resto de `entitlementHub`/`remoteAuth`).
- [x] **T05** (frontend/): nueva página `pages/EntitlementHubLinkPage.tsx`, mismo
      esqueleto que `McpLinkPage.tsx` pero usando
      `getEntitlementHubKeycloakConfig()` y, tras obtener la identidad de Keycloak,
      llamando directo a `entitlementHub.link(instanceId, {keycloakSub: identity.sub})`
      — sin paso de usuario/contraseña local (esto no vincula un Member concreto,
      vincula la familia). Tras éxito, navega a `/settings?tab=entitlement-hub`.
- [x] **T06** (frontend/): `App.tsx` — ruta `/entitlement-hub/link` (lazy, fuera de
      `ProtectedRoute`, igual que `/mcp/link`).
- [x] **T07** (frontend/): `SettingsPage.tsx` (`EntitlementHubTab`) — cuando
      `notLinked`, botón "Vincular cuenta EntitlementHub" que navega a
      `/entitlement-hub/link`.

## Criterios de aceptación

- `cargo test -p agent` y `cargo fmt --all -- --check` / `cargo clippy --all-targets
  -- -D warnings` limpios en `agent/`.
- `tsc -b` y `npm run build` limpios en `frontend/`.
- Flujo manual: sin vínculo → pestaña muestra botón → redirect a Keycloak → vuelta →
  cuenta vinculada → pestaña muestra plazas/plan reales.

## Evidencia de verificación (T01-T07, implementadas)

Ejecutado en `/desarrollo2/GastosFamiliares` tras implementar T01-T07:

- `cd agent && cargo test` → `test result: ok. 409 passed; 0 failed; 0 ignored; 0
  measured; 0 filtered out; finished in 14.75s`.
  - Nota: la primera pasada falló por un test preexistente que el cambio de T01/T02
    dejó obsoleto —
    `dispatch_entitlement_hub_account_exito_pide_la_cuenta_por_ws_y_cachea_el_accountid`
    (`agent/src/rpc/dispatch.rs`) sembraba `member_keycloak_links` (patrón viejo) en
    vez de `agent_meta` vía `store_linked_sub` (patrón nuevo); al no encontrar nada
    vinculado, `GetAccount` devolvía 404 sin enviar nunca la
    `EntitlementHubAccountRequest` por el canal de salida, y el test quedaba
    colgado esperando esa petición indefinidamente (detectado por timeout real,
    no una aserción fallida). Corregido actualizando ese test para sembrar
    `agent_meta` con `store_linked_sub(&own_conn, "sub-admin")` en vez de
    `member_keycloak_links` — ya no es código ajeno a esta tarea, es parte directa
    del cambio de T01/T02 y queda arreglado dentro de este mismo trabajo.
- `cd agent && cargo fmt --all -- --check` → sin salida (limpio).
- `cd agent && cargo clippy --all-targets -- -D warnings` → `No issues found`.
- `cd frontend && npx tsc -b` → sin salida (limpio).
- `cd frontend && npm run build` → build completo sin errores (incluye el nuevo
  chunk `EntitlementHubLinkPage-*.js`).

No se ejecutó el flujo manual real contra Keycloak (`auth.example.com`) — queda
pendiente de validación manual por el usuario, tal como indica el criterio de
aceptación.
