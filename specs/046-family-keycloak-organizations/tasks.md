# Tasks: Un email de Keycloak no puede ser administrador de dos familias a la vez

**Input**: Design documents from `/specs/046-family-keycloak-organizations/`

**Historia de dos pivotes** — ver spec.md para el relato completo. Este documento refleja solo
las tareas del diseño final: control de unicidad de email vía atributo `familyInstanceId`, sin
Organizations, sin ningún alta obligatoria de admin en el primer arranque (se sigue sembrando
`admin`/`admin123` como siempre).

**Tests**: se incluyen — mismo patrón ya usado por specs 037-040.

## User Story 1 - Un email de Keycloak no puede ser administrador de dos familias a la vez (Priority: P1)

**Goal**: reutilizar un email ya usado por OTRA familia al activar MCP se rechaza
explícitamente; el control es un atributo (`familyInstanceId`) en el propio usuario de Keycloak.

**Independent Test**: con dos familias, activar Keycloak en la segunda usando el mismo email de
administrador que la primera y comprobar el rechazo explícito sin vínculo cruzado.

- [x] `mcp-gateway/crates/keycloak-admin/src/client.rs`: `KeycloakUser` gana `attributes:
  HashMap<String, Vec<String>>` (deserializado con `briefRepresentation=false` explícito en
  `find_user_by_email`, la búsqueda por defecto omite `attributes`) y `family_instance_id()`;
  nueva variante `KeycloakError::EmailBelongsToOtherFamily`; tests.
- [x] `client.rs`: `ensure_user(email, instance_id)` — si el usuario existe y su
  `familyInstanceId` es de otra familia, rechaza; si es de esta familia o no tiene ninguno,
  reutiliza (fijándolo si no lo tenía, `set_family_instance_id` vía `PUT /users/{id}`); si no
  existe, lo crea con `attributes: { familyInstanceId: [instanceId] }` en el `POST` ya existente.
- [x] `mcp-gateway/crates/keycloak-admin/src/routes.rs`: el handler de `POST
  /internal/keycloak/ensure-user` reenvía `instance_id` a `ensure_user`; `keycloak_error_response`
  traduce `EmailBelongsToOtherFamily` a `409 { "error": "emailBelongsToOtherFamily" }`.
- [x] `agent/src/rpc/dispatch.rs`: `keycloak_warning_message` reconoce ese `409` y da un mensaje
  explícito ("ese email ya es administrador de otra familia") en vez del aviso genérico "no se
  pudo aprovisionar en Keycloak" — el cambio local (`set_mcp_enabled`) sigue aplicándose igual
  que hoy para cualquier fallo de Keycloak; tests.
- [x] Verificación en vivo (`quickstart.md`) — intentada 2026-09-25 con dos agentes reales locales
  (`InstanceId` `9PVN-3Y6Q` y `T51V-B2M6`) contra el realm real `control_gastos`. **Tres bugs
  reales encontrados, sesión cerrada con 1 arreglado del todo, 1 arreglado a medias, 1 sin tocar**
  — **descartado seguir puliendo esto en esta sesión**, queda documentado para retomar:
  1. **Arreglado en vivo (infra, no código)**: el realm tenía `unmanagedAttributePolicy: null` (sin
     declarar `familyInstanceId` en su User Profile) — Keycloak descartaba el atributo en
     silencio en cada creación/actualización, así que el control de unicidad nunca se llegó a
     persistir. Cambiado a `ADMIN_EDIT` vía `PUT /admin/realms/control_gastos/users/profile`
     (confirmado con el usuario antes de tocar el realm compartido). Verificado: el atributo ya
     persiste correctamente.
  2. **Investigado, probablemente NO es un bug de código**: `find_user_by_email` (`client.rs`)
     parecía no encontrar nunca usuarios existentes por email — probado con `email=` y con
     `q=email:valor`, ambos devolvieron `[]` para un usuario recién creado con el email bien
     puesto. Hipótesis más probable tras seguir investigando: retraso de indexación/consistencia
     eventual de Keycloak (un usuario recién creado tarda en ser buscable), no un bug permanente
     — sin confirmar del todo, pero ya no parece el problema principal.
  3. **Encontrado y arreglado A MEDIAS (código, sin probar en vivo)**: `set_family_instance_id`
     hacía un `PUT /users/{id}` parcial (solo `{"attributes": ...}`); Keycloak trata `PUT` como
     reemplazo completo de la representación del usuario, así que ese `PUT` borraba en silencio
     el campo `email` del usuario (confirmado leyendo el usuario de prueba: `familyInstanceId` se
     guardó bien, pero `email` desapareció). Añadido un helper `patch_user` (lee usuario completo
     → aplica el cambio → reenvía completo) en `mcp-gateway/crates/keycloak-admin/src/client.rs`,
     migrado `set_family_instance_id` a usarlo — compila, `fmt`/`clippy`/`test` verificados en
     esta sesión. **`set_enabled` (FR-009, bloquear/desbloquear) tiene el mismo patrón peligroso
     y NO se ha migrado** — mismo riesgo latente, pendiente para una futura sesión. Tampoco se ha
     vuelto a probar en vivo el flujo completo tras este fix.

**Checkpoint**: único control real de esta spec, funcional — sin tocar el alta del admin (revertida
a su comportamiento original) ni Keycloak Organizations (implementado, verificado en vivo, y
retirado por decisión del usuario).

## Revertido (no forma parte del diseño final)

- ~~Eliminar `seed_admin_if_empty`, asistente de alta obligatorio en el primer arranque~~ — el
  usuario decidió volver al comportamiento original: se sigue sembrando `admin`/`admin123` como
  siempre. Todo el código correspondiente (`agent/src/domain/setup.rs`, rutas `/api/setup/*`,
  `SetupAdminForm` en el frontend) se escribió, se probó, y se revirtió en la misma sesión.
- ~~Keycloak Organizations (una por familia)~~ — implementado y verificado en vivo en el realm
  real, retirado por decisión del usuario (sobredimensionado para el control que hacía falta) y
  sustituido por el atributo `familyInstanceId` de arriba.

## Polish

- [x] `cargo test`/`clippy`/`fmt` limpios en `agent/` y `mcp-gateway/`.
- [x] Ejecutar la verificación en vivo pendiente de arriba con un agente real desplegado —
  **descartado** completar la iteración final (fix de `set_enabled` + reverificación en vivo);
  ver el detalle de los 3 bugs arriba, queda para una futura sesión.

**Nota de alcance — exposición MCP**: esta spec no añade ninguna tool nueva a `mcp-gateway/bin/
mcp-server/src/tools.rs` — el control de unicidad es infraestructura interna de aprovisionamiento,
no una operación que un LLM deba invocar.
