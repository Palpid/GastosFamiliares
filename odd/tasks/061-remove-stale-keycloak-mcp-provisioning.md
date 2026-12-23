# 061 — Retirar el aprovisionamiento Keycloak muerto del flujo "Activar MCP"

## Objetivo

Al activar MCP para un miembro, la UI pide un email y dice que "es necesario para el
alta en Keycloak". El usuario reportó esto como incoherente: specs/048 sustituyó
Keycloak por un authorization server OAuth 2.1 100% local para el **gate** de MCP
(`mcp_route.rs`, introspección local sin red). Verificado: es correcto para el gate,
pero el flujo de **activación** (`agent/src/domain/members.rs::set_mcp_enabled` →
`agent/src/rpc/dispatch.rs::SetMcpEnabled`) nunca se tocó — sigue llamando a
`domain::mcp_bridge::ensure_user`/`set_enabled`, que crean un usuario real en Keycloak
y disparan su correo de "pon tu contraseña", una cuenta que el nuevo gate local ni
siquiera consulta (el `/login` del AS local valida contra `POST /api/auth/login`,
credenciales locales ya existentes).

La propia tarea 048 documentó esto como deuda aplazada explícitamente: *"`crates/
mcp-auth` queda en el workspace sin consumidores ... limpieza fuera de alcance de esta
tarea."*

## Alcance autorizado por el usuario: limpieza completa

1. Quitar el requisito de email + las llamadas a Keycloak (`ensure_user`/`set_enabled`)
   del flujo `set_mcp_enabled` (agent) y de su copy en el frontend
   (`SettingsPage.tsx`, placeholder "Necesario para el alta en Keycloak").
2. Eliminar del workspace `mcp-gateway` los crates confirmados sin consumidor vivo tras
   (1) — candidatos: `crates/mcp-auth` (confirmado por la propia tarea 048) y
   `crates/keycloak-admin` (a confirmar: su único consumidor conocido hasta ahora es
   `ensure_user`/`find_user_by_email` desde el flujo que se retira en (1); verificar
   que nada más en el repo lo necesita antes de borrarlo — en particular `/mcp/link`
   y `/api/members/link-keycloak`, que usan Keycloak como IdP para otro propósito
   distinto: resolver el `keycloak_sub` del admin que `EntitlementHub` necesita. Ese
   flujo NO debe tocarse).
3. Limpiar env vars/config residuales de Keycloak admin que queden huérfanas.

## Explícitamente fuera de alcance

- `/mcp/link` (`McpLinkPage.tsx`, `api/keycloakAuth.ts`, `POST /api/members/link-
  keycloak`, tabla `member_keycloak_links`): sigue siendo necesario — es la única vía
  para que `domain::entitlement_account::resolve_admin_keycloak_sub` obtenga el
  `keycloak_sub` del admin, que `EntitlementHub` exige para resolver la cuenta de la
  familia. No se retira.
- El gate de `/mcp` (`mcp_route.rs`) y el AS OAuth 2.1 local: ya están correctos
  (specs/048), no se tocan.
- El bug ya reportado del tab "Cuenta EntitlementHub" (Error 500 en la instancia demo,
  pendiente de confirmar si reproduce en una cuenta real) es un hallazgo aparte, no
  entra en esta tarea.

## Tareas

- [x] **T01 — Mapeo de dependencias** (delegado, exploración de solo lectura).
      Resultado:
      - `mcp-auth` ya fue borrado en specs/049 T10 (commit `82ef216`) — nada que hacer.
      - `keycloak-admin` tiene **3** call sites desde `agent/src/rpc/dispatch.rs`, no 2:
        `SetMcpEnabled` → `ensure_user`+`set_enabled` (lo ya previsto en T02), Y
        `MemberRoute::SetPassword` (línea ~694) → `mcp_bridge::set_password` →
        `/internal/keycloak/set-password`, condicionado por `member.mcp_linked` (flag
        del flujo `/mcp/link`, que SÍ debe sobrevivir — pero el flag no implica que
        exista cuenta Keycloak con contraseña administrada, ya que esa cuenta la crea
        `ensure_user`, que se está retirando). Para poder borrar el crate entero (T03)
        hace falta retirar también esta tercera llamada — se incorpora a T02.
      - Confirmado con evidencia: `/mcp/link` y `POST /api/members/link-keycloak` NO
        dependen de `keycloak-admin` en absoluto (solo `INSERT` local en SQLite del
        `keycloak_sub` que ya trae el navegador) — sobreviven intactos sin cambios.
      - 2 tests de integración (`tests/fused_control_plane_routes.rs`,
        `tests/oauth_security_flow.rs`) construyen `AppConfig` con los 4 campos
        `keycloak_*` dummy — hay que actualizarlos en T03.
- [x] **T02 — Retirar el aprovisionamiento Keycloak de `set_mcp_enabled` Y de
      `SetPassword`** (agent + frontend). Quitar: la exigencia de email y las llamadas
      a `mcp_bridge::ensure_user`/`set_enabled` en `SetMcpEnabled`; la llamada a
      `mcp_bridge::set_password` en `MemberRoute::SetPassword` (dispatch.rs ~694); el
      campo `keycloakWarning`; el placeholder/copy de Keycloak en `SettingsPage.tsx`.
      No tocar `member_keycloak_links`/`mcp_linked`/`/mcp/link` (sobreviven). Verificar
      que activar MCP y cambiar contraseña siguen funcionando end-to-end contra el
      gate local real, sin requerir email ni tocar Keycloak.
      **Resultado:**
      - El parámetro `email` de `set_mcp_enabled` (agent) no tenía ningún otro uso
        legítimo (confirmado leyendo `MemberResponse`/`CreateMemberRequest`/
        `UpdateMemberRequest` y el frontend: `email` solo existía para Keycloak) — se
        eliminó del todo, no solo la validación: ya no es parámetro de la función ni
        de `SetMcpEnabledRequest` (agent + frontend `types.ts`), y el `UPDATE` SQL ya
        no toca la columna `email` (la columna de `members` se deja intacta, como
        dato histórico heredado, ver comentario en `MemberResponse::email`).
      - `agent/src/rpc/dispatch.rs::MemberRoute::SetMcpEnabled` ya no llama a
        `ensure_user`/`set_enabled`; la respuesta ya no lleva `keycloakWarning`
        (`SetMcpEnabledResponse` en `types.ts` actualizado a juego).
      - `agent/src/rpc/dispatch.rs::MemberRoute::SetPassword` ya no llama a
        `mcp_bridge::set_password` tras cambiar la contraseña local.
      - `identity`/`instance_id`/`control_plane_http_base` quedan como parámetros
        inertes (prefijo `_`) en `handle_member_route` — ya no se usan para nada ahí,
        pero quitarlos de verdad cascadea a la firma pública de `dispatch()` y, desde
        ahí, a `agent/src/main.rs` (fuera del alcance de edición autorizado de esta
        tarea). Se documenta en el propio código (comentario en `dispatch()`) como
        limpieza pendiente, no como regresión.
      - `frontend/src/pages/SettingsPage.tsx`: quitado el campo de email y su
        placeholder "Necesario para el alta en Keycloak", y el manejo de
        `keycloakWarning`/toast asociado.
      - Tests actualizados en `agent/src/domain/members.rs` (los 3 que probaban la
        exigencia/reutilización de email se sustituyeron por 2 que prueban activar/
        desactivar sin email) y en `agent/src/rpc/dispatch.rs` (reescrito el test E2E
        de `PUT /api/members/{id}/mcp`, eliminados los 2 tests de
        `keycloak_warning_message` — la función entera se retiró al quedar sin
        llamador).
      - Verificación real ejecutada (no en vivo contra un `mcp-gateway` real, pero sí
        de extremo a extremo vía `dispatch()` con sesión real, igual que antes):
        `cargo fmt --all -- --check` limpio, `cargo clippy --all-targets -- -D
        warnings` sin hallazgos, `cargo test --all-targets` → 435 passed; 0 failed (no
        se reprodujeron los 4 fallos de `recurring_expenses` por fecha documentados
        como entorno conocido — no aplicaron en esta ejecución). Frontend: `npx tsc -b`
        y `npm run build` sin errores.
      - Commit: `fix(agent): retira el aprovisionamiento muerto de Keycloak al activar
        MCP`.
- [x] **T03 — Eliminar `mcp-gateway/crates/keycloak-admin` entero** (ya sin
      consumidor tras T02): quitarlo de `mcp-gateway/Cargo.toml::members` y de
      `mcp-gateway/bin/mcp-server/Cargo.toml`; quitar `AppConfig`/`build_app` en
      `lib.rs` y los 4 `env::var(KEYCLOAK_*)` de `main.rs`; actualizar los 2 tests de
      integración afectados; limpiar `KEYCLOAK_BASE_URL`/`KEYCLOAK_REALM`/
      `KEYCLOAK_ADMIN_CLIENT_ID`/`KEYCLOAK_ADMIN_CLIENT_SECRET` de
      `mcp-gateway/docker-compose.yml` y de
      `.github/workflows/control-plane-deploy.yml`. No tocar las `VITE_KEYCLOAK_*`
      del frontend (son del flujo `/mcp/link`, distinto).
      **Resultado:**
      - Confirmado antes de borrar (no se asumió vigente el mapeo de T01): tras T02,
        `keycloak_admin_router`/`ControlPlaneKeyResolver`/`KeycloakAdminClient`/
        `KeycloakAdminConfig`/`KeycloakAdminState` solo seguían importados desde
        `mcp-gateway/bin/mcp-server/src/lib.rs` — ningún otro fichero del workspace
        (incluido `admin_route.rs`, que es un módulo distinto, no relacionado con
        Keycloak) los usaba.
      - Directorio `mcp-gateway/crates/keycloak-admin/` borrado por completo.
      - `mcp-gateway/Cargo.toml::members` y
        `mcp-gateway/bin/mcp-server/Cargo.toml::[dependencies]` actualizados.
      - `lib.rs`: quitados el `use keycloak_admin::{...}`, los 4 campos
        `keycloak_*` de `AppConfig`, la construcción de `KeycloakAdminClient`/
        `KeycloakAdminState` y el `.merge(keycloak_admin_router(...))` de
        `build_app`. Se actualizó también el doc de `internal_gateway_secret`
        (ya no tiene uso "saliente", solo protege la ruta entrante de
        `admin_route`).
      - `main.rs`: quitadas las 4 lecturas `env::var(KEYCLOAK_*)` y sus 4 campos en la
        construcción de `AppConfig`.
      - `tests/fused_control_plane_routes.rs` y `tests/oauth_security_flow.rs`:
        quitados los 4 campos `keycloak_*` dummy de cada `AppConfig` de prueba.
      - `mcp-gateway/docker-compose.yml`: quitadas las 4 variables `KEYCLOAK_*`; el
        comentario que decía "sigue vivo, no es código muerto" (línea ~56-59)
        reemplazado por una nota de que esa conclusión quedó superada por esta
        tarea.
      - `.github/workflows/control-plane-deploy.yml`: quitadas las 4 líneas que
        escribían esas variables al `.env` del VPS, incluida la referencia a
        `secrets.KEYCLOAK_ADMIN_CLIENT_SECRET` (sin otro uso en el workflow).
      - `VITE_KEYCLOAK_*` del frontend: no tocadas (confirmado con `rg`, cero
        referencias cambiadas).
      - **Desviación/hallazgo no previsto:** el fallo de clippy documentado como "el
        único preexistente" (`keycloak-admin/src/routes.rs:67`, specs/046) no era el
        único — `cargo clippy --all-targets -- -D warnings` en `mcp-gateway` tenía
        **otros 2 fallos preexistentes, ajenos y sin relación con Keycloak**, en
        `crates/control-plane-relay` (crate no tocado por esta tarea, fuera del
        alcance de edición autorizado):
        - `registry.rs:62` — `clippy::result_unit_err` (`send_text` devuelve
          `Result<(), ()>`).
        - `ws.rs:173` — `clippy::too_many_arguments` (`handle_auth_response`, 8/7).
        Confirmado con `git stash`/`git stash pop` que ambos existían YA antes de
        este cambio (clippy sobre el estado base del branch, con `keycloak-admin`
        todavía presente, mostraba los mismos 2 + el de `routes.rs:67`). Tras T03,
        el de `routes.rs:67` desapareció con el crate (como se esperaba), pero estos
        2 siguen ahí — `mcp-gateway` NO queda limpio de clippy tras esta tarea. Se
        reporta explícitamente, no se ignora ni se corrige (fuera del alcance de
        edición autorizado de esta tarea).
      - `cargo fmt --all -- --check` en `mcp-gateway` tampoco queda limpio: 22
        diffs preexistentes en ficheros no tocados por esta tarea (`admin_route.rs`,
        `oauth_route.rs`, `relay_http_route.rs`, `static_route.rs`,
        `crates/control-plane-relay/*`) — confirmado idéntico con `git stash`, drift
        de versión de `rustfmt` (local: `1.10.0-stable`, 2026-10-13) ajeno a esta
        tarea.
      - `cargo test --all-targets` en `mcp-gateway`: 87 passed; 0 failed.
      - `mcp-gateway/Cargo.lock` regenerado solo por `cargo build`/`test` (sin editar
        a mano); ya no contiene `keycloak-admin`.
      - Commit: `chore(mcp-gateway): elimina el crate keycloak-admin sin consumidores`.

## Verificación

- `cargo fmt --all -- --check`: limpio en `agent`; en `mcp-gateway` quedan 22 diffs
  preexistentes y ajenos (drift de versión de `rustfmt`, confirmado con `git stash`
  que ya existían antes de T02/T03, en ficheros fuera del alcance de esta tarea).
- `cargo clippy --all-targets -- -D warnings`: limpio en `agent`; en `mcp-gateway`
  quedan 2 fallos preexistentes y ajenos en `crates/control-plane-relay`
  (`registry.rs:62`, `ws.rs:173` — confirmados con `git stash` como ya existentes
  antes de esta tarea, fuera de su alcance de edición). El fallo documentado como
  "el único preexistente" (`keycloak-admin/src/routes.rs:67`) sí desapareció al
  borrar el crate en T03, como se esperaba — pero no era el único.
- `cargo test --all-targets`: agent 435 passed/0 failed (no se reprodujeron los 4
  fallos de `recurring_expenses` documentados como entorno conocido); mcp-gateway
  87 passed/0 failed.
- `tsc -b` y `npm run build` en frontend: sin errores.
- Verificación en vivo (activar MCP para un miembro real sin email, contra un
  `mcp-gateway` real desplegado) NO se ejecutó en esta sesión — solo se verificó de
  extremo a extremo contra `dispatch()` con tests reales (sesión firmada, cifrado
  real, SQLite real). Pendiente si se quiere confirmación en el entorno real.
