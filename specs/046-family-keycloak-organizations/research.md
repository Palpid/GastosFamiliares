# Research: Un email de Keycloak no puede ser administrador de dos familias a la vez

## Nota de segundo pivote (alta obligatoria del admin, revertida)

La Decisión 2/3/4 de abajo (asistente de alta obligatorio en el primer arranque, eliminar
`seed_admin_if_empty`) se implementó, probó, y **revirtió** en la misma sesión — el usuario
decidió volver al comportamiento original (*"Volvamos al origen. Sembraremos el usuario admin
con la contraseña... Si no usan mcp, no hay registro"*). `seed_admin_if_empty` sigue existiendo
tal cual estaba antes de esta spec; no hay ningún asistente de configuración inicial. Se conservan
aquí como referencia histórica de lo que se intentó y por qué se descartó — ver spec.md para el
relato completo. La única decisión que sigue vigente es la Decisión 1.

## Nota de primer pivote (Organizations)

El diseño inicial (Decisiones 1-3 de la primera versión de este documento) usaba Keycloak
Organizations: una Organization por familia, con endpoints `POST/GET
/admin/realms/{realm}/organizations`, membership, etc. Se implementó por completo y se verificó
en vivo en el realm real (activar el interruptor "Organizations" en Realm Settings, crear/borrar
una Organization de prueba desde la consola) — funcionaba. El usuario decidió después que era una
solución sobredimensionada para el problema real (*"Unico control, no podemos tener mismo email o
mismo nombre"*), así que se retiró Organizations por completo (interruptor vuelto a "Off" en el
realm real) y se sustituyó por el diseño de abajo. Los hallazgos de la investigación en vivo se
conservan aquí porque siguen siendo información real verificada, útil si Organizations volviera a
plantearse en el futuro.

### Hallazgos verificados en vivo sobre Keycloak Organizations (ya no usados por esta spec)

- El interruptor "Organizations" vive en `Realm Settings → General`, on/off directo por realm —
  no es un flag de arranque del servidor (`--features=organizations`) en esta versión de
  Keycloak, GA por realm.
- No existe ningún rol `manage-organization`/similar independiente en `realm-management` en esta
  versión — el rol `manage-realm` (que el client `mcp-gateway` ya tenía desde specs/037) ya cubre
  la gestión de Organizations sin necesitar ampliar roles.
- El campo `Domain` del formulario de creación de una Organization es **opcional** — se puede
  crear sin ningún dominio asociado.

## Decisión 1 — Dónde vive el control de unicidad (diseño final)

**Decisión**: un atributo de usuario de Keycloak, `familyInstanceId`, fijado al `InstanceId` de la
familia que dio de alta ese email por primera vez. `ensure_user(email, instance_id)`:
1. Busca el usuario por email (`GET /users?email=...&exact=true&briefRepresentation=false` — el
   `briefRepresentation=false` explícito hace falta porque la búsqueda por defecto omite
   `attributes`).
2. Si existe y su `familyInstanceId` es de OTRA familia → `EmailBelongsToOtherFamily` (FR-006).
3. Si existe y su `familyInstanceId` es de esta familia, o no tiene ninguno todavía → lo reutiliza
   (y si no tenía atributo, se lo fija ahora vía `PUT /users/{id}`) (FR-007).
4. Si no existe → lo crea con `attributes: { familyInstanceId: [instance_id] }` en el mismo `POST`
   que ya existía.

**Rationale**: cambio mínimo sobre el código ya existente — mismo endpoint `POST
/internal/keycloak/ensure-user`, mismo `ensure_user`, sin añadir ninguna llamada nueva a la Admin
API más allá de leer/escribir un atributo estándar de `UserRepresentation`. Cero infraestructura
nueva en Keycloak (nada que activar a nivel de realm), cero rol nuevo que asignar.

**Alternatives considered**:
- Keycloak Organizations (implementado y descartado, ver nota de pivote arriba) — resolvía el
  mismo problema con mucha más superficie (activar la feature, crear/gestionar Organizations,
  membership) para un control que solo necesita comparar un valor.
- Tabla propia en `mcp-gateway` (`email → instance_id`) fuera de Keycloak — descartada: Keycloak ya
  tiene un lugar natural para este dato (`attributes` del propio usuario), añadir persistencia
  propia en `mcp-gateway` sería una dependencia nueva sin necesidad real.

## Decisión 2 — Alta del administrador en el primer arranque (sin cambios respecto al diseño original)

**Decisión**: nueva operación RPC en el agente, exenta de `require_session` igual que el login
(`POST /api/setup/admin`, disponible únicamente mientras la tabla `members` esté vacía — `409` en
cuanto exista al menos un Member). El frontend, en su punto de entrada (`LoginPage`), primero
consulta `GET /api/setup/status` y, si `needsSetup: true`, muestra el asistente en vez del login
normal. El email+contraseña viajan por el mismo `SessionCipher` end-to-end ya usado por el resto
de operaciones (specs/017) — nunca en claro, nunca a través del control plane.

**Rationale**: reutiliza exactamente el patrón ya establecido para operaciones sin sesión (`POST
/api/auth/login`) — cero superficie nueva de transporte.

## Decisión 3 — Elimina `seed_admin_if_empty`, sustituye por rechazo explícito

**Decisión**: `agent/src/storage/mod.rs::seed_admin_if_empty` se elimina. El arranque del agente
ya no siembra ningún Member — la tabla `members` queda vacía hasta que se completa el asistente de
alta (Decisión 2).

**Rationale**: FR-001, cambio mínimo — una función menos, sin sustituirla por lógica equivalente
en otro sitio (el alta real la cubre el nuevo endpoint).

**Efecto colateral real encontrado**: `storage::seed_data::seed_data_if_empty` llamaba a
`seed_members_if_empty`, que solo se saltaba porque `members` nunca estaba vacía en producción
(siempre la dejaba `seed_admin_if_empty` con 1 fila). Sin ese guardián implícito, sembraría 3
miembros de ejemplo sin credenciales antes del alta real, bloqueando el asistente para siempre —
se retira esa llamada (no solo el guardián).

## Decisión 4 — Política de contraseña del alta

**Decisión**: `agent/src/domain/members.rs::set_password` hoy NO aplica ninguna política de
longitud/complejidad. Como este alta es el único guardián de acceso a una instancia nueva, se
introduce aquí un mínimo explícito (8 caracteres), sin retrofitearlo a `set_password` existente
(Principio VII: extender sin romper comportamiento ya en producción).

**Rationale**: dejar el alta inicial sin ningún mínimo sería un hueco de seguridad real e
innecesario en la única puerta de entrada de una instancia nueva.
