# 047 — Integración EntitlementHub: plazas y miembros por familia

**Branch**: `feature/047-entitlement-hub-accounts` (desde `develop`)
**Objetivo**: GastosFamiliares usa EntitlementHub como sistema efectivo de
plazas/miembros por familia (M2M auth, resolución de `accountId`, invitar,
consultar plazas, dar de baja). EntitlementHub se considera terminado — todo
el trabajo es consumidor, en `agent/`.

## Contrato verificado (fuente: código real, no specs .md — ver `## Evidencia`)

- Auth: `POST {issuer}/realms/{realm}/protocol/openid-connect/token`,
  `grant_type=client_credentials`, `client_id=gastos-familiares-service`.
  Sin refresh-on-401 automático documentado del lado servidor — lo
  implementamos nosotros (igual que keycloak-admin: cache con margen de
  expiración, reintento manual en 401).
- `GET /api/v1/me/accounts?userId&productId` → `[{id,displayName,status}]`
  (array plano, `[]` si no hay cuentas, nunca 404).
- `GET /api/v1/accounts/{accountId}?userId&productId` →
  `{accountId,displayName,seatLimit:int?,activeMembers:int,
  pendingInvitations:int,availableSeats:int?,currentUserRole:string?}`.
  404 `{error:"ACCOUNT_NOT_FOUND"}` si no existe o sin rol.
- `POST /api/v1/accounts/{id}/invitations` body
  `{actor,email,role,locale?}` → 201 `{id,seatReserved:true}`.
  Errores reales: 403 `NOT_ACCOUNT_ADMIN`, 403 `ENTITLEMENT_INACTIVE`
  (no está en contracts/.md de EntitlementHub, solo en su código — ojo),
  409 `ALREADY_MEMBER`, 409 `INVITATION_ALREADY_PENDING`,
  409 `NO_AVAILABLE_SEATS`.
- `DELETE /api/v1/accounts/{id}/members/{memberId}?requesterUserId` →
  éxito **200** `{removed:true}` (NUNCA 204). Errores: 403
  `NOT_ACCOUNT_ADMIN`, 409 `LAST_OWNER_CANNOT_BE_REMOVED`, 404
  `ACCOUNT_NOT_FOUND`.
- 401 de autorización de servicio → body **vacío** (no JSON). 403 por rol
  incorrecto → `{error:"forbidden"}`. Sin `Idempotency-Key` en estos 4
  endpoints (solo en `/usage/consume`, fuera de alcance). Sin OpenAPI —
  el código de `AccountsEndpoints.cs` es la fuente de verdad.

## Convenciones del repo a seguir (ver `## Evidencia`)

- Dominio nuevo en `agent/src/domain/entitlement_hub.rs` (o similar),
  mismo patrón que `family_contributions.rs`: structs
  `Request`/`Response` serde camelCase, `DomainError` custom
  (`NotFound|Validation|Conflict|Internal`), funciones que reciben
  `&rusqlite::Connection`.
- Cliente HTTP replicando `mcp-gateway/crates/keycloak-admin/src/client.rs`
  (reqwest + thiserror + cache de token `Arc<Mutex<Option<CachedToken>>>`),
  pero viviendo en `agent/` (no en mcp-gateway) porque el `accountId`
  persistido y el dispatch de negocio viven ahí.
- Migración `agent/migrations/V16__entitlement_hub.sql` + entrada en
  `agent/src/storage/migrations.rs`. Aditiva, nunca rollback.
- Capacidad nueva expuesta añadiendo un `match` en
  `agent/src/rpc/dispatch.rs` (no tocar `main.rs`), con su propio enum
  `Route`.
- Tests inline `#[cfg(test)] mod tests`, SQLite in-memory. Sin
  testcontainers en el repo — para el cliente HTTP, mock manual (sin
  crate de mocking HTTP ya presente; evaluar `wiremock` o un servidor
  `httptest`/`axum` mínimo en tests si hace falta, confirmar en Task 1).
- **Gap de CI real**: `agent-build.yml` corre test/clippy/fmt solo sobre
  `agent/` — como el nuevo código vive en `agent/`, SÍ queda cubierto.
  Si algo termina en `mcp-gateway/`, no hay gate automático (anotar si
  ocurre).
- Secretos: `client_secret` de `gastos-familiares-service` vía variable de
  entorno nueva (seguir patrón `KEYCLOAK_ADMIN_CLIENT_SECRET` de
  `mcp-gateway/bin/mcp-server/src/main.rs:49-58`), nunca en logs.

## Tareas

- [x] **T01 — Cliente HTTP EntitlementHub** (`agent/src/entitlement_hub/client.rs`
      o similar): auth M2M con cache+expiración+reintento-en-401, y los 4
      métodos (`list_my_accounts`, `get_account`, `create_invitation`,
      `remove_member`) con los shapes exactos de arriba. Config vía env vars
      (`ENTITLEMENT_HUB_BASE_URL`, `ENTITLEMENT_HUB_AUTH_ISSUER_URL` —
      renombrada desde `ENTITLEMENT_HUB_REALM`, ver hallazgo de host
      separado más abajo —, `ENTITLEMENT_HUB_CLIENT_ID`,
      `ENTITLEMENT_HUB_CLIENT_SECRET`, `ENTITLEMENT_HUB_PRODUCT_ID`).
      Tests: token cache/expiración, reintento
      401, deserialización de cada shape y de cada error.
      — Hecho 2026-10-21: `agent/src/entitlement_hub/{mod.rs,client.rs}`,
      registrado en `main.rs`. 14 tests inline con `wiremock` (nueva
      dev-dependency, justificada en el propio `Cargo.toml` y en el código).
      `cargo build`/`test entitlement_hub`/`clippy --all-targets -D warnings`/
      `fmt --check` limpios en `agent/`. `ENTITLEMENT_HUB_PRODUCT_ID` NO se
      implementó como env var: el `productId` es parámetro de cada llamada
      (ver razonamiento en el propio contrato de la tarea), así que no hace
      falta esa variable de entorno.
- [x] **T02 — Modelo de dominio + persistencia de `accountId`**: nueva
      columna/tabla para guardar `accountId` por familia (migración V16),
      módulo `agent/src/domain/entitlement_hub.rs` con
      `resolve_and_store_account_id(conn, http_client, user_id, product_id)`
      — llama a T01, persiste, es idempotente (si ya está guardado, no
      vuelve a llamar). Tests con SQLite in-memory.
      — Hecho 2026-10-21: `agent/src/domain/entitlement_account.rs`,
      `resolve_and_store_account_id(conn, client, product_id)`. Decisión: NO
      migración V16 — se reutiliza `agent_meta` (clave
      `entitlement_hub_account_id`), tabla "de uso libre" de V1 que ningún
      módulo de dominio tocaba todavía (cambio mínimo, Principio VII). Owner
      = `members.role = 'Admin'` vinculado en `member_keycloak_links`. 0
      cuentas → `DomainError::NotFound`; >1 cuentas → NO se persiste
      automáticamente, `tracing::warn!` + `DomainError::Conflict` pidiendo
      intervención manual (evita fijar silenciosamente la cuenta
      equivocada). `product_id` sigue siendo parámetro de la función (igual
      que en el cliente de T01); la lectura real de `ENTITLEMENT_HUB_PRODUCT_ID`
      queda para el disparador de T03-T05, que es quien construirá la
      llamada. 10 tests nuevos (idempotencia sin red, 0/1/N cuentas, sin
      admin vinculado), `cargo build`/`test`/`clippy --all-targets -D
      warnings`/`fmt --check` limpios en `agent/` (408 tests OK; 4 fallos en
      `recurring_expenses` preexistentes en la rama base `947be7e`, no
      relacionados, sensibles a la fecha del sistema). Commit `611b849`.
- [x] **T03 — Consultar plazas**: handler que llama `get_account` y expone
      `{seatLimit, activeMembers, pendingInvitations, availableSeats,
      currentUserRole}` vía dispatch.rs + tool MCP en `tools.rs`.
      — Hecho 2026-10-21: `domain::entitlement_account::get_account_availability`
      (nueva, reutiliza `AccountDetails` de T01 directamente, ahora con
      `#[derive(Serialize)]` añadido). Decisión sobre el `userId` del llamante:
      `rpc::dispatch` no tiene hoy ningún mecanismo que traduzca "qué Member
      humano hizo esta llamada RPC" a su `keycloak_sub` (`SessionClaims` solo
      lleva el id local, username y role) — se reutiliza el `keycloak_sub` del
      admin/owner (mismo que T02), decisión consciente documentada en el propio
      código, válida porque es una consulta de solo lectura. Ruta `GET
      /api/entitlement-hub/account` (enum `EntitlementHubRoute` en
      `dispatch.rs`), tool MCP `gastos_get_entitlement_hub_account`.
      `ENTITLEMENT_HUB_PRODUCT_ID` se lee en el handler de dispatch (no en
      cliente/dominio, igual que se dejó anotado en T02). 5 tests de dominio
      nuevos (wiremock, mismo patrón T01/T02) + 3 de dispatch (ruta/sesión/
      config — sin red ni fichero real, ver razonamiento inline en el propio
      test), 8/8 en verde (`cargo test entitlement` → 37 passed: 16 dominio +
      18 cliente + 3 dispatch). `cargo test` completo en `agent/`: 417
      passed, 4 failed (mismos fallos preexistentes de `recurring_expenses`
      de T02, sensibles a fecha de sistema, no relacionados). `cargo
      build`/`clippy --all-targets -D warnings`/`fmt --check` limpios en
      `agent/`. En
      `mcp-gateway/`: build/test/fmt limpios (contador de catálogo de tools
      actualizado a 106); `cargo clippy --all-targets -D warnings` falla por un
      `clippy::result_large_err` preexistente y no relacionado en
      `crates/keycloak-admin/src/routes.rs:67` (confirmado con `git stash` que
      ya fallaba en la rama sin tocar) — con `--no-deps` (aislando el lint a
      `mcp-server`) queda limpio. Commit `e5f48fd`. T03 cerrada.
> **Retirado en specs/048 (2026-10-23)**: tras el bloqueante crítico de T06 (ver más abajo —
> EntitlementHub compara el `userId` recibido contra su `Guid` interno, nunca el `sub` de Keycloak
> que un backend externo puede enviar), el usuario decidió abandonar la dependencia del invite-flow
> de EntitlementHub para el alta/baja de miembros de familia. `invite_member`/`remove_member` (T04/
> T05 de esta feature) se retiraron por completo en `feature/048-local-oauth21-mcp-activation`
> (commits `80eaba0`/`56152a7`/`5e7c834`/`6d18460`) — el alta/baja de miembros es ahora 100% local.
> `GetAccount` (T03) se conserva intacto como panel de solo lectura en Settings. El texto de T04/T05
> de abajo se mantiene como historial de lo que se construyó y por qué, no como estado actual del
> código.

- [x] **T04 — Invitar miembro**: handler que exige plazas disponibles
      (vuelve a consultar antes, no confía en caché), llama
      `create_invitation`, traduce cada error (403/409) a mensaje claro para
      el usuario final, vía dispatch.rs + tool MCP. **Nota del verificador
      independiente de T03**: usar el `keycloak_sub` del admin como `userId`
      aquí NO es un atajo — EntitlementHub exige contractualmente que quien
      invita sea owner/admin de la cuenta (`403 NOT_ACCOUNT_ADMIN` si no),
      así que es la única opción correcta, igual que en T03/T05. Si algún
      día hace falta auditar "qué Member local disparó la invitación"
      (distinto de "con qué identidad de EntitlementHub se hizo"), la
      traducción sería barata: `resolve_admin_keycloak_sub` ya hace
      `JOIN member_keycloak_links`/`members` — cambiar su `WHERE` a filtrar
      por `members.id` de `SessionClaims.sub` en vez de `role = 'Admin'`
      resolvería el `keycloak_sub` del llamante real para fines de log, sin
      construir infraestructura nueva.
      — Hecho 2026-10-21: `domain::entitlement_account::invite_member` (reutiliza
      `resolve_and_store_account_id`/`resolve_admin_keycloak_sub` de T02-T03), vuelve a consultar
      `get_account` justo antes de invitar y bloquea localmente si `available_seats` es `Some(n)`
      con `n <= 0` (no bloquea si es `None`, plan sin límite). `validate_email` propia, sin
      librería nueva (no vacío + forma `local@dominio.tld`). `map_create_invitation_error` traduce
      cada error real a `DomainError` específico: `NOT_ACCOUNT_ADMIN`→`Internal` (desincronización
      local/EntitlementHub, no reparable cambiando el email/rol), `ENTITLEMENT_INACTIVE`/
      `ALREADY_MEMBER`/`INVITATION_ALREADY_PENDING`/`NO_AVAILABLE_SEATS`→`Conflict` con mensaje
      específico; el caso `NO_AVAILABLE_SEATS` en la llamada real (tras pasar la comprobación
      previa) se documenta explícitamente como condición de carrera esperada, no un bug. Ruta
      `POST /api/entitlement-hub/invitations` (`EntitlementHubRoute::InviteMember`), tool MCP
      `gastos_invite_entitlement_hub_member` (catálogo actualizado a 107). 17 tests de dominio
      nuevos + 3 de dispatch (parseo de ruta, 401, 500 sin product_id) — 46/46 en verde en
      `cargo test entitlement`. `cargo test` completo en `agent/`: 426 passed, 4 failed (mismos
      fallos preexistentes de `recurring_expenses`, sensibles a fecha de sistema, confirmados de
      nuevo, no relacionados). `cargo build`/`clippy --all-targets -D warnings`/`fmt --check`
      limpios en `agent/`. En `mcp-gateway/`: build/test (workspace completo, 26 tests) limpios;
      `clippy -p mcp-server --all-targets --no-deps -D warnings` limpio; el `clippy` del workspace
      completo sigue fallando solo por el mismo `clippy::result_large_err` preexistente de
      `keycloak-admin/src/routes.rs:67` (confirmado, no relacionado, ya anotado en T03/T07).
      Commit `42ae73c`. T04 cerrada.
- [x] **T05 — Dar de baja miembro**: handler `remove_member`, traduce
      `LAST_OWNER_CANNOT_BE_REMOVED`/`NOT_ACCOUNT_ADMIN`, vía dispatch.rs +
      tool MCP.
      — Hecho 2026-10-21: investigado (no asumido) de dónde sale el `memberId` de
      `DELETE /accounts/{id}/members/{memberId}` leyendo el código real de EntitlementHub
      (`AccountsEndpoints.cs`/`RemoveAccountMemberUseCase.cs`/`IAccountMembershipRepository.cs`,
      `/desarrollo2/EntitlementHub`): es el mismo `Guid` que `userId` en el resto de la API (el
      caso de uso lo llama `targetUserId` internamente), no un id de membresía opaco distinto. El
      `GET /accounts/{id}/members` que sí documenta el `.md` de specs del lado EntitlementHub
      existe de verdad pero `ListMembersAsync` devuelve `MemberSnapshot(UserId, AccountRole,
      Status)` — sin email — así que añadirlo como método nuevo del cliente NO habría resuelto
      "a quién corresponde este email"; **no se añadió ningún método nuevo a
      `EntitlementHubClient`**. Decisión: como el `memberId` real es el `keycloak_sub` del
      miembro objetivo y GastosFamiliares ya lo tiene en local (`member_keycloak_links`, igual que
      `resolve_admin_keycloak_sub`), la tool MCP/handler de dominio recibe el **email** del
      miembro a dar de baja (mismo criterio de usabilidad que T04), nunca un id opaco.
      `domain::entitlement_account::remove_member` (+ `resolve_target_keycloak_sub_by_email`,
      sin filtrar `is_active` a propósito — el caso de uso más plausible es liberar la plaza de
      alguien ya desactivado localmente) y `map_remove_member_error` (403
      `NOT_ACCOUNT_ADMIN`→`Internal`, 409 `LAST_OWNER_CANNOT_BE_REMOVED`→`Conflict` con mensaje
      específico, 404 `ACCOUNT_NOT_FOUND`→`NotFound`). Ruta `DELETE /api/entitlement-hub/members`
      (`EntitlementHubRoute::RemoveMember`), tool MCP `gastos_remove_entitlement_hub_member`
      (catálogo actualizado a 108). 7 tests de dominio nuevos (wiremock, mismo patrón T01-T04) +
      2 de dispatch nuevos (401 sin sesión, 500 sin `ENTITLEMENT_HUB_PRODUCT_ID`) — 56/56 en verde
      en `cargo test entitlement`. `cargo test` completo en `agent/`: 436 passed, 4 failed (mismos
      fallos preexistentes de `recurring_expenses`, sensibles a fecha de sistema, confirmados de
      nuevo, no relacionados). `cargo build`/`clippy --all-targets -D warnings`/`fmt --check`
      limpios en `agent/`. En `mcp-gateway/`: build/test (26 tests, catálogo 108) limpios;
      `clippy -p mcp-server --all-targets --no-deps -D warnings` limpio; `fmt --check` limpio; el
      `clippy` del workspace completo sigue fallando solo por el mismo
      `clippy::result_large_err` preexistente de `keycloak-admin/src/routes.rs:67` (confirmado de
      nuevo, no relacionado, ya anotado en T03/T04/T07). No se tocó la migración (`agent_meta`
      sigue bastando, igual que T02) ni se desactivó/borró ningún `Member` local — T05 es
      exclusivamente la baja en EntitlementHub (liberar la plaza). Commit `e828d5e`.
- [ ] **T06 — Verificación en vivo (quickstart)**: contra Keycloak +
      EntitlementHub reales (como hicieron 038-046), documentar en
      `quickstart.md` los 4 flujos + al menos un camino de error de cada
      endpoint (sin plazas, no-admin, último owner, token caducado).
      **BLOQUEADA (2026-10-22)**: defecto en EntitlementHub impide
      resolver ningún `accountId` real — ver entrada de progreso al
      final y `Docs/bug-entitlementhub-userid-interno-vs-keycloak-sub.md`.
- [x] **T07 — Polish**: `cargo test`/`clippy -D warnings`/`fmt` limpios en
      `agent/`; revisar que no hay secretos en logs; actualizar
      `Docs/07_integracion_servicios_externos.md` si algo del contrato real
      difiere de lo documentado (ya se detectó una discrepancia:
      `ENTITLEMENT_INACTIVE` en invitaciones). Hallazgos no bloqueantes
      pendientes de la revisión nativa de T01 (ambos commits aprobados,
      ninguno abrió corrección — anotados aquí para no perderlos):
      test con mutación de env var global sin guard de concurrencia
      (`ENTITLEMENT_HUB_BASE_URL` en `from_env_con_base_url_http_no_falla_solo_avisa`),
      `encode_path_segment` sin cobertura de segmentos `.`/`..`/vacíos,
      `truncate_body_for_log` sin test que ejercite la rama de truncado
      real (body >500 chars), falta rate-limit/sampling en los nuevos
      `tracing::warn!` de bodies de error (riesgo de inundar logs en una
      caída sostenida de EntitlementHub), y la validación https de
      `base_url` solo avisa, no rechaza (aceptado conscientemente, no es
      bloqueante hoy). De la revisión independiente de T03: ningún test de
      dispatch ejercita el camino feliz completo de
      `EntitlementHubRoute::GetAccount` de extremo a extremo (sesión OK +
      `own_conn` real + HTTP mockeado) — coherente con la convención del
      resto de `dispatch.rs` (el happy path de negocio lo cubren los tests
      de dominio), no es una regresión, pero si se quiere cobertura
      end-to-end del wiring del dispatcher falta ese caso. También:
      `AccountDetails.current_user_role` siempre refleja el rol del ADMIN
      (porque `userId` = su `keycloak_sub`), no el del miembro real que
      llama — ya documentado como limitación consciente en el código, pero
      cualquier consumidor futuro (tool MCP, UI) que use ese campo para
      decidir algo debe saber que está leyendo el rol del admin, no el
      propio.

## Evidencia (de la exploración, no repetir investigación)

Ver memoria Engram `discovery/contrato-real-entitlementhub-...` (sesión
2026-10-21) y `discovery/estado-integraci-n-entitlementhub-gastosfamiliares-...`
para los informes completos de los dos exploradores (convenciones del repo +
contrato de EntitlementHub con cita `path:line`). Esa memoria es un atajo de
conveniencia para releer el razonamiento de la exploración, **no la única
evidencia** del contrato: la fuente primaria es el código real de
EntitlementHub, `AccountsEndpoints.cs` (servicio externo, no vive en este
repo), ya resumido con sus shapes/errores exactos en la sección
"Contrato verificado" de arriba (líneas 9-35 de este mismo fichero) y
reflejado, endpoint a endpoint, en el propio cliente HTTP de este repo con
cita `path:line` auditable por cualquier mantenedor sin acceso a Engram:

- Doc de módulo (auth M2M, cache de token, por qué `#![allow(dead_code)]`):
  `agent/src/entitlement_hub/client.rs:1-16`.
- Auth M2M + cache/expiración/reintento-en-401:
  `agent/src/entitlement_hub/client.rs:390-486`
  (`execute_with_retry`/`acquire_token`/`fetch_new_token`).
- `GET /api/v1/me/accounts`:
  `agent/src/entitlement_hub/client.rs:225-247` (`list_my_accounts`).
- `GET /api/v1/accounts/{accountId}`:
  `agent/src/entitlement_hub/client.rs:249-276` (`get_account`).
- `POST /api/v1/accounts/{id}/invitations`:
  `agent/src/entitlement_hub/client.rs:278-308` (`create_invitation`).
- `DELETE /api/v1/accounts/{id}/members/{memberId}`:
  `agent/src/entitlement_hub/client.rs:309-335` (`remove_member`).
- Mapeo de errores de negocio (`{"error":"CODIGO"}` → variant):
  `agent/src/entitlement_hub/client.rs:488-523` (`map_error_response`).

Verificar el contrato real ya no depende de abrir Engram: basta con leer estas
líneas de `client.rs` (y sus doc-comments) y compararlas contra
`AccountsEndpoints.cs` del lado EntitlementHub.

## Progreso

- 2026-10-21: Exploración completa (2 agentes read-only, contrato y
  convenciones verificados). Branch `feature/047-entitlement-hub-accounts`
  creado desde `develop`. Arrancando T01.
- 2026-10-21: T01 implementada (commit `b59116b`), 14/14 tests, clippy/fmt
  limpios. Revisión nativa (RDD, 4 lentes: risk/resilience/readability/
  reliability) **aprobada** — 13 hallazgos, todos informativos/no
  bloqueantes (ninguno abrió corrección), lineage
  `review-52bcd099d478d3f1`, autoridad quemada. Lanzado un pase de pulido
  acotado para resolver los hallazgos de valor real (taxonomía de errores,
  logging de bodies descartados, timeout del fetch de token, encoding de
  paths, deduplicar lock logic) antes de T02.
- 2026-10-21: Pase de pulido completado (commit `947be7e`, 18/18 tests,
  clippy/fmt limpios). Segunda revisión nativa (mismos 4 lentes) también
  **aprobada**, lineage `review-a9732da4cb6e03f8`, autoridad quemada. 11
  hallazgos nuevos, todos informativos/no bloqueantes — anotados en T07
  para no perderlos, sin reabrir este candidato. T01 cerrada. Arrancando
  T02.
- 2026-10-21: El usuario detectó (y verifiqué) que el riesgo "alto" de
  `process_boundary`/`shell_process` de ambas revisiones de T01 era un
  falso positivo: `wiremock` corre un servidor HTTP en el mismo proceso
  (confirmado en `Cargo.lock`, sin ningún crate de spawn de procesos en su
  árbol de dependencias), no lanza nada externo. Decisión: **RDD
  desactivado para este clon** (`gentle-ai review mode disable --scope
  clone`) — de aquí en adelante, verificación vía `cargo test/clippy/fmt`
  propios + verificador independiente de contexto fresco cuando
  `gentle-ai review assess` marque alto/no evaluable, en vez del ciclo de
  revisión nativa interactivo.
- 2026-10-21: T02 implementada (commits `611b849`, `37dce4d`), 10/10 tests,
  clippy/fmt limpios. Verificador independiente (contexto fresco, sin RDD):
  sin hallazgos bloqueantes; 2 sugerencias — comentario de test engañoso
  en `una_cuenta_se_persiste_y_se_devuelve` (no verificaba persistencia
  real, simulaba una segunda lectura con datos distintos) y
  `resolve_admin_keycloak_sub` no filtraba `members.is_active` (un Admin
  desactivado pero vinculado seguiría siendo elegido). Ambas corregidas
  inline (commit `cf1488e`): filtro `is_active = 1` + test nuevo
  (`admin_desactivado_no_se_elige_falla_antes_de_tocar_la_red`) + comentario
  corregido — 11/11 tests, clippy/fmt limpios. T02 cerrada. Arrancando T03.
- 2026-10-21: T03 implementada (commits `e5f48fd`, `68b5b37`), verificada
  (417/421 tests en `agent/` — 4 fallos preexistentes confirmados de nuevo,
  no relacionados; `mcp-gateway/` verde salvo un `clippy::result_large_err`
  preexistente en `keycloak-admin` sin relación, confirmado aislando el
  lint al propio crate). Verificador independiente (sin RDD): **sin
  hallazgos bloqueantes**. 3 sugerencias registradas en T07/T04 (ver
  arriba): la traducción Member→keycloak_sub sería barata si hace falta
  para auditoría, `current_user_role` refleja al admin no al llamante real,
  y falta un test de dispatch end-to-end (no bloqueante, convención ya
  existente). T03 cerrada. Arrancando T04.
- 2026-10-21: T04 implementada (commit `42ae73c`), 46/46 tests. Al
  investigarlo se confirmó un gap arquitectónico **preexistente y de todo
  el sistema** (no de esta spec): `dispatch()` descarta el body de
  cualquier error (`Err(status) => (status, String::new())`) y
  `mcp-gateway` lo traduce a un mensaje genérico "HTTP {status}" — los
  mensajes de error específicos (sin plazas, ya es miembro...) nunca
  llegan al LLM/usuario final, solo a logs. **Decisión del usuario:
  aceptarlo, no ampliar el alcance de specs/047** (arreglarlo tocaría ~15
  rutas existentes que hoy funcionan). Verificador independiente (sin
  RDD): sin hallazgos bloqueantes; 2 puntos reales — `validate_email`
  dejaba pasar emails con más de una arroba (`a@b@c.d`), corregido inline
  (commit `1f6286e`, test nuevo); y dudaba sobre el casing de `actor`
  ("owner" vs "Owner") — **verificado contra el código real de
  EntitlementHub** (`CreateAccountInvitationUseCase.cs:24-32,71-75`): el
  campo `actor` es solo texto libre para el log de auditoría, la
  autorización real se decide por `requesterUserId` (nuestro admin
  `keycloak_sub`) vía `GetMemberRoleAsync`, así que `"owner"` en minúsculas
  no rompe nada — sin cambios necesarios ahí. T04 cerrada. Arrancando T05.
- 2026-10-21: T05 implementada (commits `e828d5e`, `e526d15`), 56/56
  tests. Investigación propia confirmó contra el código real de
  EntitlementHub (`RemoveAccountMemberUseCase.cs`) que el `memberId` de
  `DELETE .../members/{memberId}` es el mismo `keycloak_sub`/`userId` que
  el resto de la API (no un id de membresía separado) — la tool recibe un
  email, resuelto localmente vía `member_keycloak_links`/`members.email`,
  sin filtrar `is_active` (deliberado: el caso típico es liberar la plaza
  de alguien ya desactivado).
  **Verificador independiente — hallazgo BLOQUEANTE confirmado**: como el
  `requesterUserId` hacia EntitlementHub es siempre el `keycloak_sub` del
  admin local, `dispatch.rs` nunca comprobaba el rol de quien invoca
  `InviteMember`/`RemoveMember` — cualquier Member con `role='User'` podía
  dar de baja a CUALQUIER otro miembro, incluido el propio admin, sin que
  EntitlementHub pudiera rechazarlo (nunca veía al llamante real). La
  descripción de `gastos_remove_entitlement_hub_member` afirmaba una
  protección que no existía.
  **Fix aplicado** (commit `add299e`): `handle_entitlement_hub_route` liga
  los `SessionClaims` y rechaza con 403 antes de tocar BD/red si
  `claims.role != ADMIN_ROLE` para `InviteMember`/`RemoveMember`
  (`GetAccount` sigue abierto, de solo lectura, decisión de T03). 3 tests
  de dispatch nuevos con JWT real firmado (403 en ambas rutas de escritura
  sin rol Admin, confirmación de que `GetAccount` sigue permitido).
  **Segunda verificación independiente, dedicada a confirmar el cierre**:
  el chequeo se evalúa antes de cualquier acceso a BD/red, usa la misma
  constante `ADMIN_ROLE` sin duplicar el literal, no rompe el camino
  legítimo del admin (tests preexistentes de T04/T05 con `role='Admin'`
  siguen llegando hasta la lógica real), y no existe otro camino de
  bypass (ninguna tool MCP con path arbitrario/passthrough, las 3 tools de
  esta spec tienen cada una su endpoint fijo). Veredicto: **hallazgo
  cerrado, sin nada bloqueante**. Nota arquitectónica no bloqueante
  anotada: el rol en `SessionClaims` es una foto del momento del login
  (token válido 24h) — si un admin es degradado a mitad de sesión, su
  token seguiría clasificándolo como Admin hasta expirar; es el modelo de
  sesión ya existente en todo el fichero, no algo introducido aquí.
  T05 cerrada (incluyendo el fix de seguridad). Pendiente: T06
  (verificación en vivo) y T07 (polish final).

- **2026-10-21 — T07 cerrada.** Writer delegado resolvió los 4 hallazgos
  no bloqueantes accionables del tracker (los dos restantes —
  rate-limit/sampling en `tracing::warn!` y https-solo-avisa — quedan
  aceptados conscientemente, sin tocar, igual que `current_user_role` y
  la ausencia de test e2e feliz de `GetAccount`): (1) test de env var
  `from_env_con_base_url_http_no_falla_solo_avisa` ahora protegido con un
  `static Mutex<()>` de módulo (sin dependencia nueva) que cubre todo el
  ciclo set_var→from_env→assert→remove_var; (2) `encode_path_segment`
  cubierto para `.`/`..`/vacío — confirmado que `reqwest::Url` normaliza
  esos segmentos a cadena vacía (RFC 3986), no al literal ni
  percent-encoded; (3) `truncate_body_for_log` cubierto con los 3 casos
  reales (passthrough, truncado ASCII, truncado multibyte UTF-8
  verificando borde de carácter); (4) `Docs/07_integracion_servicios_externos.md`
  actualizado: §3.4 documenta `403 ENTITLEMENT_INACTIVE` en invitaciones
  (discrepancia real con el contrato propio de EntitlementHub, detectada
  en T04) y §3.7 documenta `403 NOT_ACCOUNT_ADMIN`/`404 ACCOUNT_NOT_FOUND`
  en la baja, que faltaban junto al ya existente `409
  LAST_OWNER_CANNOT_BE_REMOVED`. Auditoría de secretos en logs (hecha por
  mí directamente, no por el writer): ningún `tracing::warn!` de este
  módulo loguea `client_secret` ni el token — solo `base_url` (sin
  secreto) y cuerpos de error de negocio del propio EntitlementHub.
  Commits: `17dca27` (tests), `783c06f` (docs). `gentle-ai review assess`
  devolvió `high`/`unassessable` (por los ficheros sin trackear de la
  sesión — `.atl/`, `.codegraph/`, `Docs/08...` —, no por el diff en sí),
  así que se siguió el nivel alto: self-verificación del writer (33/33
  tests de `entitlement_hub`, 443/447 del total con los 4 fallos
  preexistentes ya conocidos, clippy y fmt limpios) + spot-check propio
  (reproducido) + **verificador independiente dedicado**, que reprodujo
  todo de cero (incluyendo una prueba offline con un `examples/*.rs`
  desechable para confirmar la normalización RFC 3986 de `reqwest::Url`
  en vez de fiarse del comentario del test) y devolvió **CERRADO, sin
  hallazgos bloqueantes**. T07 cerrada. Pendiente: T06 (verificación en
  vivo contra Keycloak + EntitlementHub reales).

- **2026-10-21 — Bug real encontrado y cerrado antes de T06: `base_url`
  confundía el host de Keycloak con el de la API de negocio.**
  `EntitlementHubConfig.base_url` se usaba tanto para pedir el token
  (`{base_url}/realms/{realm}/protocol/openid-connect/token`) como para
  las 4 llamadas de negocio (`{base_url}/api/v1/...`). Nunca se detectó
  en T01-T05 porque todos los tests con `wiremock` mockean ambos en el
  mismo servidor falso. Verificado contra la topología real desplegada
  en `/desarrollo2/EntitlementHub` (`deploy/.env.example`,
  `deploy/docker-compose.yml`, y `KeycloakClientCredentialsHandler.cs` —
  el propio ejemplo que `Docs/07` recomienda seguir): son dos hosts
  distintos, Keycloak en `auth.example.com` y la API de negocio de
  EntitlementHub en `account.example.com`. Con un solo `base_url`,
  el primer paso de T06 habría fallado sí o sí. Bug de implementación de
  este repo (T01), no de EntitlementHub — no se tocó ese repo.
  **Fix** (commit `eba73ed`): se elimina el campo `realm`, se añade
  `auth_issuer_url: String` (URL completa del issuer de Keycloak
  incluyendo el realm, ej. `https://auth.example.com/realms/my-realm`,
  leída de la nueva env var `ENTITLEMENT_HUB_AUTH_ISSUER_URL`, siguiendo
  la misma convención `KEYCLOAK_ISSUER_URL` que ya usa el propio
  EntitlementHub) — `base_url`/`ENTITLEMENT_HUB_BASE_URL` queda
  exclusivamente para la API de negocio. `fetch_new_token()` construye
  ahora la URL del token solo desde `auth_issuer_url`; `business_url()`
  queda intacta, solo desde `base_url`. Se descubrió durante la
  implementación que `agent/src/domain/entitlement_account.rs` también
  construía un `EntitlementHubConfig {}` literal con `.realm` en su
  helper de test `client_for` (mi grep inicial lo pasó por alto — solo
  buscaba `\.realm\b`, no la clave de struct literal `realm:` — ampliada
  la superficie de edición del writer sobre la marcha); confirmado que
  es el único punto de construcción fuera de `client.rs` y que
  `dispatch.rs`/`mcp-gateway` quedan genuinamente inafectados (ambos
  solo llaman a `EntitlementHubConfig::from_env()` o no referencian este
  tipo en absoluto). Nuevo test de regresión
  (`pide_el_token_al_auth_issuer_url_y_las_llamadas_de_negocio_al_base_url_por_separado`)
  con **dos** `MockServer` independientes (uno para el token, otro para
  negocio) — el verificador independiente confirmó que de verdad
  detecta el bug original (revirtió `fetch_new_token` a la lógica
  previa en un cambio de scratch, el test falló con 404, lo revirtió).
  34/34 tests de `entitlement_hub`, 444/448 del total (mismos 4 fallos
  preexistentes), clippy y fmt limpios. Verificado CERRADO por el mismo
  verificador independiente, sin hallazgos bloqueantes (solo una nota
  cosmética: esta misma línea del tracker seguía mencionando
  `ENTITLEMENT_HUB_REALM`, ya corregida arriba). T06 puede continuar
  con las env vars correctas: `ENTITLEMENT_HUB_BASE_URL=https://account.example.com`,
  `ENTITLEMENT_HUB_AUTH_ISSUER_URL=https://auth.example.com/realms/my-realm`,
  `ENTITLEMENT_HUB_CLIENT_ID=gastos-familiares-service`,
  `ENTITLEMENT_HUB_CLIENT_SECRET` (secreto real, no vive en ningún
  repo), `ENTITLEMENT_HUB_PRODUCT_ID` (el producto real contratado por
  Gastos Familiares en EntitlementHub). *(Nota: ver el bloqueante crítico
  encontrado justo al arrancar T06 con estas env vars, más abajo — T06
  queda pausada hasta que se resuelva.)*

- **2026-10-22 — Bloqueante crítico encontrado al arrancar T06 de verdad:
  `GET /api/v1/me/accounts` (y el resto de endpoints de servicio de
  Accounts/Members) comparan `userId`/`memberId`/`requesterUserId`
  directamente contra el `Guid` **interno** de EntitlementHub
  (`UserEntity.Id`), nunca contra el `sub` de Keycloak — y un backend
  externo como este solo conoce el `sub`. Probado con dos usuarios reales
  con entitlements/suscripciones Stripe confirmadas en el panel admin
  (`user+test@example.com`, `user+test@example.com`): ambos
  devuelven `200 []` en `/me/accounts` pese a tener (o haber tenido)
  acceso real a Gastos Familiares — no porque no tengan cuenta, sino
  porque `AccountMembership.UserId` (interno) nunca puede coincidir con
  el `sub` que enviamos. Confirmado en código: `UserDirectory.cs` crea
  `UserEntity.Id = Guid.NewGuid()` sin relación con `KeycloakUserId`, y la
  única función que traduce uno al otro
  (`FindUserIdByKeycloakUserIdAsync`) solo se usa en
  `McpAuthorizationService.cs` (autorización MCP), nunca en
  `AccountsEndpoints.cs`. El contrato formal original
  (`specs/006.../contracts/accounts-members-api.md`) ni tenía este
  parámetro — hablaba de "usuario autenticado" (sesión), no de un
  `userId` explícito; se añadió después para uso M2M (documentado solo en
  `Docs/07`) sin la resolución necesaria.
  **Defecto de EntitlementHub, no de GastosFamiliares** — nuestro código
  (`agent/src/domain/entitlement_account.rs`) pasa correctamente el `sub`
  de Keycloak, tal como `Docs/07` documenta que debe hacerlo un backend
  externo. No se tocó ningún código ni dato de ningún repo — solo lectura
  e investigación. Reporte completo con evidencia y fix recomendado en
  `Docs/bug-entitlementhub-userid-interno-vs-keycloak-sub.md`.
  **T06 queda bloqueada por completo** (no solo el primer escenario: sin
  `accountId` real, ningún escenario siguiente — invitar, dar de baja —
  es alcanzable) hasta que esto se corrija del lado de EntitlementHub.
  Guardado en memoria (`gastosfamiliares`, discovery) para continuidad
  entre sesiones.
