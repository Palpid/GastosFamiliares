# 062 — Mover el secreto M2M de EntitlementHub del agente al control-plane

## Estado: solo tracking — NO autorizada para implementar todavía

El usuario pidió explícitamente crear esta tarea antes de tocar nada ("tarea
propia antes de tocar"). Este documento registra el hallazgo, el diseño
propuesto y las preguntas abiertas. Ningún archivo de código se toca hasta
que el usuario autorice explícitamente empezar.

## Objetivo

La pestaña "Cuenta EntitlementHub" da Error 500 en producción real (no solo
en instancias demo) porque `ENTITLEMENT_HUB_PRODUCT_ID` (y presumiblemente
`ENTITLEMENT_HUB_BASE_URL`/`AUTH_ISSUER_URL`/`CLIENT_SECRET`) no están
configuradas en el entorno del proceso `agent`. Investigando el porqué, el
usuario señaló que no tiene sentido que esas variables vivan en `agent/`:
confirmado — es un fallo de diseño real, no solo una variable que falta.

## Hallazgo (verificado en código y en el documento original)

`odd/tasks/047-entitlement-hub-accounts.md:44-47,61-74` decidió poner el
cliente HTTP de EntitlementHub (con su `client_secret` M2M) en `agent/`,
justificado así: *"porque el `accountId` persistido y el dispatch de negocio
viven ahí"* — una decisión por localidad de código, no por quién controla el
proceso.

El problema: `agent` es el binario que **cada familia se descarga y ejecuta
por su cuenta** (verificado en esta misma sesión, descargándolo de la página
pública de producción). `ENTITLEMENT_HUB_CLIENT_SECRET` es un secreto M2M
**único y compartido para todas las familias** — cualquier instalación
autoalojada tendría que tenerlo en su propio entorno para que la pestaña
funcione. Eso significa:

1. Cualquier familia podría extraer ese secreto de su propia instalación.
2. Con él, podría autenticarse como el servicio M2M de EntitlementHub y
   llamar a `GET /api/v1/me/accounts?userId=...` / `GET /api/v1/accounts/
   {id}?userId=...` con el `userId` (keycloak_sub) de **otra familia** — la
   API de EntitlementHub no ata el M2M token a una familia concreta, el
   aislamiento depende solo del parámetro `userId` que pone quien llama
   (confirmado en el contrato de `odd/tasks/047...md:9-35`, sección
   "Contrato verificado").

Es decir: un secreto de alcance "todo EntitlementHub" distribuido a cada
instalación autoalojada = cualquier familia puede consultar la cuenta de
EntitlementHub de cualquier otra familia. Vulnerabilidad de autorización
cruzada entre tenants, no solo un detalle de configuración.

## Diseño propuesto (a validar/afinar antes de implementar)

Mover `EntitlementHubClient`/`EntitlementHubConfig` (y las 4 variables de
entorno reales) de `agent/` a `mcp-gateway/` (el control-plane, que **tú**
despliegas y controlas centralmente vía secrets de GitHub Actions — mismo
sitio que `ADMIN_SECRET`/`INTERNAL_GATEWAY_SECRET` en
`mcp-gateway/docker-compose.yml`). El `agent` deja de hablar directamente con
EntitlementHub; en su lugar, le pide al control-plane los datos de la cuenta
(pasándole solo el `keycloak_sub` del admin y el `productId`, nunca el
secreto), y el control-plane hace la llamada real a EntitlementHub en su
nombre.

### Complicación real encontrada: el mecanismo que se reutilizaría ya no existe

El patrón natural para esto — el agente firma una petición HTTP con su
identity key hacia una ruta interna del control-plane, que verifica la firma
contra la clave pública del agente ya conocida por la conexión WS activa — es
exactamente el que tenía el puente de Keycloak (`/internal/keycloak/*`,
`ControlPlaneKeyResolver`/`VerifyingKeyResolver` del crate `keycloak-admin`).
**specs/061 (esta misma sesión) retiró ese crate entero por quedar sin
consumidores**, tras eliminar el aprovisionamiento muerto de Keycloak del
flujo "activar MCP". Esta tarea necesitará, por tanto, uno de:

- (a) Reconstruir un mecanismo equivalente de petición firmada
  agente→control-plane (Ed25519 + resolución de clave pública vía el
  `ConnectionRegistry` ya existente, que SÍ sigue vivo — `find_agent_public_key`
  en `mcp-gateway/crates/control-plane-relay/src/registry.rs` no se tocó).
- (b) Usar el canal WebSocket ya establecido entre agente y control-plane
  (`agent-connect`, gestionado por `control-plane-relay`) con un nuevo tipo
  de envelope **iniciado por el agente** (hoy el protocolo de `Envelope`
  solo modela RPC iniciada por el frontend y relayed hacia el agente —
  `RpcRequest`/`RpcResponse` en `agent/src/rpc/envelope.rs` y
  `mcp-gateway/crates/control-plane-relay/src/relay.rs` — habría que
  comprobar si admite la dirección contraria sin rediseñar el protocolo).

Ninguna opción es trivial; cuál es más barata/limpia es parte de lo que debe
decidirse en el diseño de detalle antes de implementar, no en este documento.

### Alcance explícitamente NO tocado por esta tarea

- El flujo `/mcp/link` (Keycloak como IdP para vincular el admin, usado solo
  para obtener `keycloak_sub` localmente) — sigue intacto, no es la fuente
  del problema.
- El gate de `/mcp` / AS OAuth 2.1 local (specs/048) — no relacionado.

## T01 — Resuelto: opción (b), nuevo envelope WS, no HTTP firmado

Investigado el protocolo real (`agent/src/rpc/envelope.rs`,
`mcp-gateway/crates/control-plane-relay/src/protocol.rs`,
`agent/src/main.rs::run_connection`, `mcp-gateway/crates/control-plane-relay/
src/ws.rs`). Hallazgo clave: `agent/src/rpc/envelope.rs::CorrelationRegistry`
**ya existe, probada, marcada `#[allow(dead_code)]`**, con este doc
comment literal: *"Se conserva aquí, probado, como utilidad simétrica
reutilizable si una futura capacidad de negocio (T044) necesita que el
propio agente inicie una operación asíncrona."* — exactamente este caso.

Decisión: **opción (b)**. Nuevo par de variantes de `Envelope` (duplicadas,
a mano, en las dos copias independientes del protocolo — mismo patrón ya
existente para el resto de variantes, ningún crate compartido entre los dos
workspaces Cargo):

```rust
EntitlementHubAccountRequest {
    request_id: String,
    instance_id: String,
    keycloak_sub: String,
    product_id: String,
},
EntitlementHubAccountResponse {
    request_id: String,
    instance_id: String,
    status: u16,
    payload: String, // JSON plano — NO es tráfico de sesión de navegador
                      // (no pasa por SessionCipher), va dentro del WSS ya
                      // autenticado por el handshake Ed25519 de conexión
                      // (AuthChallenge/AuthResponse) — no hace falta cifrado
                      // ni firma adicional, ni un secreto nuevo tipo
                      // INTERNAL_GATEWAY_SECRET.
},
```

Por qué no (a): el mecanismo de petición HTTP firmada + resolución de clave
pública (`ControlPlaneKeyResolver`/`VerifyingKeyResolver`) vivía en el crate
`keycloak-admin`, que esta misma sesión (specs/061) borró por quedar sin
consumidores. Reconstruirlo sería readir código que acabamos de confirmar
como deuda innecesaria. La opción (b) además es más simple: la conexión WS
ya está mutuamente autenticada desde que se estableció (challenge/response
Ed25519), así que no hace falta ninguna capa de autenticación nueva.

### Diseño de detalle (T02)

**Lado agente** (`agent/`):
- `run_connection` necesita un `CorrelationRegistry` compartido (vive junto
  a `session_ciphers`, mismo scope del bucle) y acceso al `write` (o un
  `mpsc::UnboundedSender` que alimente el mismo sink) desde dentro de
  `dispatch()` — hoy `dispatch()` solo retorna un valor, no tiene forma de
  emitir un mensaje saliente adicional a mitad de su ejecución. Pasar ambos
  (`Arc<CorrelationRegistry>` + el sender) como parámetros nuevos de
  `dispatch()`, enhebrados hasta `handle_entitlement_hub_route`, igual que
  ya se hace con `identity`/`instance_id`/`control_plane_http_base`.
- `handle_entitlement_hub_route::GetAccount`: en vez de construir un
  `EntitlementHubClient` local con `EntitlementHubConfig::from_env()`,
  construye `Envelope::EntitlementHubAccountRequest` con un `request_id`
  nuevo (uuid), `registry.register(request_id)`, envía el envelope por el
  sender, espera el `oneshot::Receiver` (con timeout razonable — mirar
  `GATEWAY_TIMEOUT_MS` del lado gateway como referencia de orden de
  magnitud), y traduce la `EntitlementHubAccountResponse` recibida (o el
  timeout) a la respuesta HTTP de siempre.
- En el bucle de `run_connection`, el brazo `read.next()` necesita un nuevo
  caso `Envelope::EntitlementHubAccountResponse { request_id, .. } =>
  registry.resolve(&request_id, envelope).await` (mismo patrón que ya
  prueban los tests existentes de `CorrelationRegistry`).
- Retirar `agent/src/entitlement_hub/` entero (cliente HTTP, config,
  secretos) una vez ya no lo use nadie — se traslada a `mcp-gateway/`.
- `agent/src/domain/entitlement_account.rs` deja de construir
  `EntitlementHubClient` directamente; sus funciones puras (`resolve_admin_
  keycloak_sub`, el `accountId` cacheado en `agent_meta`) se quedan (no son
  secretos, son datos locales de la familia) pero la llamada de red la hace
  el nuevo mecanismo.

**Lado control-plane** (`mcp-gateway/`):
- `EntitlementHubClient`/`EntitlementHubConfig` (hoy en
  `agent/src/entitlement_hub/client.rs`) se trasladan tal cual a un nuevo
  módulo/crate de `mcp-gateway/` (p. ej. `mcp-gateway/crates/
  entitlement-hub-client/`, mismo patrón que tenía `keycloak-admin` antes de
  borrarse). Las 4 env vars reales (`ENTITLEMENT_HUB_BASE_URL`, `_AUTH_
  ISSUER_URL`, `_CLIENT_ID`, `_CLIENT_SECRET`) se leen en
  `mcp-gateway/bin/mcp-server/src/main.rs` y se inyectan en `AppConfig`
  (mismo patrón que tenían las `KEYCLOAK_ADMIN_*` antes de specs/061) y en
  `mcp-gateway/docker-compose.yml` + `.github/workflows/
  control-plane-deploy.yml` (nuevo secret de GitHub Actions
  `ENTITLEMENT_HUB_CLIENT_SECRET`, análogo a como ya se gestiona
  `ADMIN_SECRET`/`INTERNAL_GATEWAY_SECRET`). `ENTITLEMENT_HUB_PRODUCT_ID`
  NO se mueve — confirmado con el usuario que es fijo y único (un producto,
  varios planes vía `seatLimit`/`availableSeats` de la cuenta, no varios
  productId), así que puede seguir siendo un valor conocido en el propio
  agente al construir la petición, o moverse también al control-plane si se
  prefiere centralizar — decisión menor, no bloqueante.
- `ws.rs::handle_message` (o donde corresponda): nuevo caso para
  `Envelope::EntitlementHubAccountRequest` — valida que la conexión esté
  autenticada y que `instance_id` coincide con el de la conexión registrada
  (mismo chequeo anti-suplantación que ya hace `RpcRequest`), llama al
  cliente de EntitlementHub ya centralizado con el `keycloak_sub`/
  `product_id` del request, y empuja `EntitlementHubAccountResponse` de
  vuelta por el `tx` de esa misma conexión. No necesita el `CorrelationTable`
  de `RelayService` (eso es para correlacionar peticiones HTTP entrantes del
  navegador con respuestas async del agente — aquí el propio handler
  responde dentro de la misma llamada, sin esperar nada async adicional del
  lado gateway).

## Preguntas abiertas restantes

1. ¿Hace falta rotar `ENTITLEMENT_HUB_CLIENT_SECRET` una vez se confirme que
   pudo haber estado distribuido en instalaciones autoalojadas reales (no
   solo demos)? — decisión de seguridad a tomar aparte, posiblemente urgente
   independientemente de esta tarea. Sigue abierta, es T04.
2. ~~Timeout exacto para la espera del agente (T02 arriba)~~ — resuelto en
   T02: `ENTITLEMENT_HUB_REQUEST_TIMEOUT = 20s` en
   `agent/src/rpc/dispatch.rs`, claramente por debajo de `GATEWAY_TIMEOUT_MS`
   (30s, `mcp-gateway/crates/control-plane-relay/src/relay.rs`) — ver el
   comentario de la constante para el razonamiento completo.

## T02/T03 — Resueltas: implementación

### Desviaciones documentadas respecto al diseño de detalle de arriba

1. **Se pierde el atajo idempotente de `resolve_and_store_account_id`.** El
   diseño de T01 fija los campos exactos de `EntitlementHubAccountRequest`
   como `{request_id, instance_id, keycloak_sub, product_id}` — sin un
   `account_id` opcional que el agente pudiera reenviar para que el control
   plane se saltara `list_my_accounts` si ya se había resuelto antes. Como
   consecuencia, y a diferencia del código original en `agent/`, **cada
   consulta de "cuenta de EntitlementHub" dispara ahora siempre
   `list_my_accounts` + `get_account`** en el lado del control plane — que no
   tiene (ni debe tener) una base de datos por familia donde cachear nada.
   El agente sigue cacheando localmente el `accountId` recibido
   (`agent_meta`, vía `domain::entitlement_account::store_account_id`), pero
   ya solo como dato informativo local, no para evitar la llamada de red.
   Documentado en detalle en el doc de módulo de
   `mcp-gateway/crates/entitlement-hub-client/src/resolve.rs` y de
   `agent/src/domain/entitlement_account.rs`. Pérdida de eficiencia aceptada
   (una llamada HTTP extra por consulta en vez de cero), no de corrección.
2. **Complicación real no anticipada en el diseño: deadlock de lectura en
   `agent/src/main.rs::run_connection`.** El diseño de T02 asumía que el
   mismo bucle `read.next()` que despacha `RpcRequest` también podía resolver
   `EntitlementHubAccountResponse` en un nuevo `match` arm — pero
   `handle_entitlement_hub_route` se invoca de forma síncrona DENTRO de ese
   mismo bucle (para no tener que mover `conn: &rusqlite::Connection`,
   prestada y no `'static`, a una tarea separada); si esperase ahí mismo una
   respuesta que solo ese mismo bucle puede leer, el bucle nunca volvería a
   llamar a `read.next()` — deadlock real. Solución implementada: la lectura
   del socket se mueve a una tarea dedicada (`reader_task`), que resuelve
   ella misma `EntitlementHubAccountResponse` contra `CorrelationRegistry` y
   reenvía todo lo demás al bucle principal por un canal interno; una tarea
   de escritura dedicada simétrica (`writer_task`) drena hacia el sink WS, lo
   que a su vez es lo que permite que `dispatch()`/`handle_entitlement_hub_route`
   emitan el `EntitlementHubAccountRequest` sin poseer `write` directamente
   (el "mecanismo concreto" que T02 dejaba a decidir). Ver el doc de función
   de `run_connection` para el razonamiento completo.
3. **Mecanismo de correlación elegido: `CorrelationRegistry` tal cual, sin
   envolverla en un `Arc` adicional** — ya es `Clone`/`Arc`-backed por dentro
   (ver su propio doc), así que se clona directamente (mismo patrón que
   `RelayService`), en vez de `Arc<CorrelationRegistry>` como sugería el
   texto del diseño. Equivalente en comportamiento, una capa menos.
4. **Respuesta del control plane despachada vía `tokio::spawn`, no inline.**
   `ws.rs::handle_entitlement_hub_account_request` lanza la llamada real a
   EntitlementHub en su propia tarea y empuja la respuesta por `tx` cuando
   está lista, en vez de bloquear `handle_message`/el bucle de
   `handle_agent_connect` mientras espera esa llamada HTTP — evita que una
   EntitlementHub lenta retrase heartbeats u otros mensajes de la misma
   conexión. No usa `RelayService::pending_requests` (confirmado en el
   diseño: es para otra cosa).
5. **`ENTITLEMENT_HUB_BASE_URL`/`_AUTH_ISSUER_URL`/`_CLIENT_ID` se gestionan
   también como GitHub Secrets** en `control-plane-deploy.yml`, no solo
   `_CLIENT_SECRET` como decía literalmente el texto del diseño — esta
   sesión no tiene forma de confirmar con certeza los hosts/`client_id`
   reales de producción de EntitlementHub (a diferencia de
   `MCP_SERVER_PUBLIC_URL`, que sí es un valor ya conocido y escrito
   literalmente), así que se trató todo el grupo como secreto en vez de
   arriesgar un valor adivinado en claro en el workflow. Ajustable si el
   usuario confirma que alguno de los tres no es sensible.
6. **Test de integración de punta a punta ubicado en
   `mcp-gateway/crates/control-plane-relay/src/ws.rs`**, no en
   `mcp-gateway/bin/mcp-server/tests/{fused_control_plane_routes,
   oauth_security_flow}.rs` como sugería el texto de verificación — esos dos
   ficheros ejercitan el `Router` fusionado vía `tower::ServiceExt::oneshot`
   (HTTP puro), que no sirve para dirigir una conexión WS sin un socket real.
   `ws.rs` ya tenía exactamente el patrón necesario (`handle_message` con
   canales falsos, sin WS real) en sus propios tests — se añadieron ahí los
   dos nuevos: `entitlement_hub_account_request_con_instance_id_suplantado_se_descarta`
   y `entitlement_hub_account_request_exito_responde_con_los_detalles_de_la_cuenta`
   (este último con `wiremock`, de punta a punta: petición→cliente mockeado→
   respuesta). Los dos ficheros de `bin/mcp-server/tests/` SÍ se actualizaron
   (su `AppConfig` necesitaba el campo nuevo `entitlement_hub_config`).

### Verificación real ejecutada (no inventada)

`agent/` (`cd agent && cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test --all-targets`):
- `cargo fmt --all -- --check`: sin diffs.
- `cargo clippy --all-targets -- -D warnings`: sin hallazgos.
- `cargo test --all-targets`: **409 passed; 0 failed** (repetido 4 veces,
  sin flakiness). Ninguno de los 4 tests de `recurring_expenses` documentados
  como "pueden fallar por fecha de sistema" falló en esta sesión.

`mcp-gateway/` (`cd mcp-gateway && cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test --all-targets`):
- `cargo fmt --all -- --check`: 18 diffs, exactamente en los ficheros ya
  documentados como drift preexistente de `rustfmt` en specs/061
  (`admin_route.rs`, `oauth_route.rs`, `relay_http_route.rs`,
  `static_route.rs`, `crypto.rs`, `lib.rs`/`registry.rs`/`relay.rs` de
  `control-plane-relay`) — ninguno de esos ficheros se tocó en esta tarea.
  Ningún fichero nuevo/editado por T02/T03 aparece en el diff.
- `cargo clippy --all-targets -- -D warnings`: exactamente los 2 hallazgos ya
  documentados como preexistentes y ajenos (`registry.rs:62`,
  `ws.rs::handle_auth_response` — el número de línea cambió por las
  inserciones de esta tarea, pero es la misma función/motivo ya conocido).
  Ningún hallazgo nuevo.
- `cargo test --all-targets`: **116 passed; 0 failed** (repetido 4 veces,
  sin flakiness) — incluye los tests nuevos de `entitlement-hub-client`
  (27, movidos/adaptados de `agent/`) y los 2 nuevos de `ws.rs`.

### Dónde quedó cada pieza

- `agent/src/rpc/envelope.rs`: nuevas variantes `EntitlementHubAccountRequest`/
  `Response`; `CorrelationRegistry` ya no tiene `#[allow(dead_code)]` (tiene
  consumidor real).
- `mcp-gateway/crates/control-plane-relay/src/protocol.rs`: mismas dos
  variantes, mismo wire format.
- `agent/src/main.rs::run_connection`: reestructurado con `reader_task`/
  `writer_task` dedicadas (ver desviación 2 arriba).
- `agent/src/rpc/dispatch.rs`: `dispatch()` gana 2 parámetros
  (`outbound`/`correlation_registry`); `handle_entitlement_hub_route::GetAccount`
  construye y espera la petición WS en vez de hablar HTTP directo;
  `translate_entitlement_hub_response` (extraída, testeable sin esperar el
  timeout real) + tests nuevos (unitarios + uno de éxito de extremo a
  extremo con `tokio::spawn` simulando el control plane).
- `agent/src/domain/entitlement_account.rs`: solo lo puramente local
  sobrevive (`read_stored_account_id`/`store_account_id`/
  `resolve_admin_keycloak_sub`); `resolve_and_store_account_id`/
  `get_account_availability`/mapeos de error de red, retirados.
- `agent/src/entitlement_hub/`: borrado por completo.
- `mcp-gateway/crates/entitlement-hub-client/` (nuevo crate): `client.rs`
  (cliente HTTP movido tal cual) + `resolve.rs` (`resolve_account_details`,
  la lógica de 0/1/N cuentas sin caché local, ver desviación 1).
- `mcp-gateway/crates/control-plane-relay/src/ws.rs`: nuevo
  `AgentConnectState`, `handle_entitlement_hub_account_request` (chequeo
  anti-suplantación + `tokio::spawn`), `resolve_entitlement_hub_account_payload`.
- `mcp-gateway/bin/mcp-server/src/{main.rs,lib.rs}`: las 4 env vars reales se
  leen en `main.rs`, se inyectan en `AppConfig`/`build_app`.
- `mcp-gateway/docker-compose.yml` + `.github/workflows/control-plane-deploy.yml`:
  nuevas variables/secret (ver desviación 5).

## Tareas

- [x] T01 — Investigar protocolo `Envelope` agente↔control-plane; resuelto:
      opción (b), diseño de detalle arriba.
- [x] T02 — Implementado el nuevo par de variantes de `Envelope` (las dos
      copias), el enhebrado de `CorrelationRegistry`/sender en `agent/` (con
      el rediseño de lectura/escritura dedicada necesario para evitar el
      deadlock real encontrado — desviación 2), y el handler nuevo en
      `ws.rs` del lado `mcp-gateway/`. Verificación real arriba.
- [x] T03 — Movido `EntitlementHubClient`/`EntitlementHubConfig` (nuevo
      crate `entitlement-hub-client`) y las env vars reales de `agent/` a
      `mcp-gateway/`; retirado `agent/src/entitlement_hub/` por completo;
      actualizado `docker-compose.yml` y el workflow de deploy con las
      nuevas variables/secret. Tests movidos/adaptados, cobertura real
      conservada (auth M2M, cache de token, reintento en 401,
      deserialización de cada shape, 0/1/N cuentas, cuenta no encontrada,
      admin no vinculado/desactivado). Verificación real arriba.
- [ ] T04 — Verificación end-to-end en vivo (contra el EntitlementHub real
      autoalojado) + decisión sobre rotar el secreto actual. Pendiente de
      revisión del usuario sobre esta implementación antes de continuar.
- [x] T05 — Mover también `ENTITLEMENT_HUB_PRODUCT_ID` de `agent/` al
      control-plane (2026-11-08, reabierta durante la verificación de T04,
      al intentar levantar un agente de demo con el binario real: faltaba
      esa variable en el entorno del agente y dio 500).

      **Por qué se revisa la decisión original**: T01-T03 dejaron
      `ENTITLEMENT_HUB_PRODUCT_ID` explícitamente en `agent/` razonando que
      "en teoría cada familia podría tener un producto distinto" — pero el
      usuario confirmó que es un valor fijo e igual para todas las
      instalaciones ("un producto, varios planes"). Si es fijo y común,
      exigir que cada self-hosted lo configure es solo fricción de
      despliegue sin ningún beneficio real; mejor que lo posea el
      control-plane igual que los otros 4 valores de EntitlementHub.

      **Diferencia con T02/T03**: esto NO es sensible (no es un secreto M2M),
      así que se configura como variable de repositorio de GitHub
      (`vars.ENTITLEMENT_HUB_PRODUCT_ID`), no como `secrets.*` — mismo patrón
      que los 4 anteriores pero sin el motivo de seguridad, y con la ventaja
      de quedar legible para verificación futura (los secrets son de solo
      escritura).

      Alcance: quitar `product_id` del envelope
      `EntitlementHubAccountRequest`/`EntitlementHubAccountResponse` (las dos
      copias, `agent/src/rpc/envelope.rs` y
      `mcp-gateway/crates/control-plane-relay/src/protocol.rs`); el
      control-plane resuelve `product_id` desde su propia config
      (`EntitlementHubConfig::from_env()`) en vez de confiar en el valor que
      mande el agente; retirar `agent/src/rpc/dispatch.rs::entitlement_hub_product_id()`
      y el chequeo de 500 local (con sus tests); añadir
      `ENTITLEMENT_HUB_PRODUCT_ID` a `mcp-gateway/docker-compose.yml` y al
      workflow de deploy como `vars.*`.

      **Hecho** (2026-11-08, rama `fix/entitlement-hub-product-id-to-control-
      plane`): campo `product_id` retirado de las dos copias del envelope;
      `entitlement_hub_product_id()` y su chequeo de 500 retirados de
      `dispatch.rs`, junto con los 2 tests que solo cubrían ese 500 (ya
      código muerto, no mantenidos skip); `EntitlementHubConfig` gana el
      campo `product_id` (mismo patrón degrade-con-warn que los otros 4) y
      un getter `EntitlementHubClient::product_id()`;
      `resolve_account_details` ya no recibe `product_id` como parámetro,
      lo toma del cliente; `ws.rs` actualizado en el mismo sentido.
      `docker-compose.yml` y `control-plane-deploy.yml` añaden la variable
      (`vars.ENTITLEMENT_HUB_PRODUCT_ID`, no `secrets.*`). Verificación real:
      `cargo test entitlement`/`dispatch` en `agent/` (13 y 43 tests, verde);
      `cargo test -p entitlement-hub-client` (27) y `-p control-plane-relay`
      (28) en `mcp-gateway/`, verde; `cargo clippy --all-targets -D warnings`
      y `cargo fmt --check` limpios en `agent/`. En `mcp-gateway/` ambos
      comandos señalan fallos preexistentes en ficheros no tocados por esta
      tarea (`registry.rs`, `relay.rs`, `admin_route.rs`, etc. — deriva de
      versión de rustfmt/clippy, no introducida aquí); todo lo tocado por
      esta tarea pasa limpio.
