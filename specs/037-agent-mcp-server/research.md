# Research: Servidor MCP integrado en la plataforma

## Decisión 1 — Nuevo servicio Rust (`mcp-gateway`), no Node ni dentro del agente

**Decisión**: El endpoint `/<InstanceId>/mcp` lo sirve un servicio Rust nuevo, portado desde
`D:\Desarrollo\GastosFamiliaresMcp`, desplegado como contenedor adicional junto al control plane
Node (`worker/`), que actúa de proxy inverso hacia él para las rutas `/mcp*`.

**Rationale**: `GastosFamiliaresMcp` ya es Rust, con `crates/mcp-auth` (Keycloak OAuth 2.1
completo) y `rmcp` (protocolo MCP) ya funcionando en producción — portarlo conserva casi todo ese
código tal cual (Principio VII). Reescribirlo en Node/TypeScript para vivir dentro de `worker/`
exigiría reimplementar DCR/PRM/JWKS/`rmcp` desde cero en otro lenguaje, perdiendo exactamente lo
que la petición original pedía reutilizar. Vivir dentro del propio binario del agente tampoco vale:
el agente es un proceso por instancia/familia, mientras que el `mcp-gateway` (como el control
plane) es multi-tenant por diseño — necesita enrutar por `InstanceId` a cualquier agente conectado,
igual que ya hace `worker/`.

**Alternatives considered**: Añadir el servidor MCP como parte del control plane Node (mismo
proceso) — rechazado por el motivo de arriba (perdería todo el código ya escrito). Un servicio
serverless/función aparte sin estado — rechazado, `rmcp` con transporte streamable HTTP necesita
mantener sesión (igual que ya exige `LocalSessionManager` en `GastosFamiliaresMcp`).

## Decisión 2 — El `mcp-gateway` "hace de navegador": ECDH por sesión con las mismas primitivas del agente

**Decisión**: Un nuevo crate `agent-channel` dentro de `mcp-gateway/` implementa exactamente el
mismo protocolo que ya habla `secureChannel.ts` en el frontend: por cada sesión MCP (o de forma
perezosa, en la primera llamada de herramienta), genera un par de claves X25519 efímero, completa
`POST /<InstanceId>/session-init` contra el control plane (contrato ya fijado,
`specs/017/contracts/agent-worker-protocol.md`, sin cambios), deriva el secreto compartido y cifra
cada payload de herramienta con ChaCha20-Poly1305 antes de enviarlo como `POST
/<InstanceId>/api/...` (mismo `handleGatewayRequest` ya existente). La sesión se cachea en memoria
del `mcp-gateway` mientras la sesión MCP siga viva.

**Rationale**: Es exactamente el contrato ya validado y en producción (specs/017 FR-021/FR-021a) —
ni el control plane ni el agente necesitan saber que quien habla al otro lado es un servidor MCP
en vez de un navegador; el aislamiento entre instancias (FR-013 de specs/017) se hereda gratis. El
agente ya usa `x25519-dalek`/`chacha20poly1305` para su propio lado del protocolo — el
`mcp-gateway` reutiliza las mismas crates, no una implementación de criptografía distinta.

**Alternatives considered**: Que el control plane descifre/re-cifre en el punto medio para
simplificar el `mcp-gateway` — rechazado explícitamente: rompería la garantía de "el control plane
nunca ve datos en claro" que ya es el pilar de specs/017, y que esta spec no debe debilitar.
Extender el protocolo del agente con un modo "sin cifrar para servicios de confianza" — rechazado
por la misma razón: crearía una segunda clase de acceso con menos garantías que el propio
navegador, para una superficie (un agente de IA con acceso de lectura+escritura completo,
confirmado en `/speckit-clarify`) que si acaso necesita MÁS garantías, no menos.

## Decisión 3 — Vinculación Keycloak↔Member: página propia `/<InstanceId>/mcp/link`

**Decisión**: Página nueva en el frontend (`McpLinkPage.tsx`), servida por el control plane bajo
`/<InstanceId>/mcp/link`. El usuario llega aquí ya autenticado en Keycloak (sesión de navegador
normal); la página pide sus credenciales LOCALES de Member (username/password del backoffice,
mismo formulario que el login ya existente) y las envía cifradas por el canal ya existente
(secureChannel.ts, sin protocolo nuevo) a una operación nueva del agente
(`domain::members::link_keycloak_account`) que verifica esas credenciales y, si son válidas,
persiste el vínculo (Keycloak `sub`/email ↔ `Member.id`) en su propia base — nunca en el
`mcp-gateway` ni en Keycloak.

**Rationale**: Es la interpretación más directa de la respuesta del usuario en `/speckit-clarify`
("el sistema tendría que hacer una llamada a api... nuestra api revisaría si ese email existe") —
una superficie propia, no algo construido dentro del protocolo MCP en sí (que no tiene un patrón
estándar para "rellena este formulario" a mitad de una llamada de herramienta). Reutiliza el
formulario de login ya existente casi tal cual.

**Alternatives considered**: Pedir las credenciales como parámetros de una herramienta MCP
especial (`gastos_link_account`) — rechazado: expondría la contraseña del Member al propio cliente
MCP (Claude, etc.) en texto de la conversación, exactamente lo que el cifrado de extremo a extremo
del resto del sistema evita en todos los demás flujos. Una invitación por email gestionada por un
admin — rechazada en `/speckit-clarify` a favor de reutilizar las credenciales ya existentes.

## Decisión 4 — Puente de administración de Keycloak: nuevo crate `keycloak-admin`, dentro del `mcp-gateway`

**Decisión**: Un crate nuevo `keycloak-admin` (dentro de `mcp-gateway/`, no del agente) posee las
credenciales de administración de Keycloak (client credentials grant contra el realm) y expone una
API interna (autenticada, ver contrato) con 3 operaciones: `ensure_user(email)` (FR-005a),
`set_password(email, password)` (FR-005b), `set_enabled(email, enabled)` (FR-009/reactivación). El
agente llama a esta API — nunca al revés — autenticándose con la misma identidad criptográfica
Ed25519 que ya usa para el handshake de conexión al control plane (`specs/017` FR-002a), sin
distribuir ninguna credencial de Keycloak a cada instalación del agente.

**Rationale**: Centralizar las credenciales de administración de Keycloak en un único servicio
(que ya vive en infraestructura propia, el mismo VPS) es muchísimo más seguro que darle a cada
agente instalado (potencialmente cientos, en máquinas de usuarios finales) permiso para gestionar
CUALQUIER usuario del realm. La identidad Ed25519 del agente ya es su credencial de confianza
frente al control plane — reutilizarla aquí evita inventar un segundo sistema de credenciales.
FR-005b exige explícitamente que la llamada de cambio de contraseña se origine en el agente (única
parte del sistema que legítimamente ve la contraseña en claro) — encaja directamente con este
diseño.

**Alternatives considered**: Que el propio `mcp-gateway` inicie el aprovisionamiento (en vez del
agente) al detectar la activación de MCP — rechazado: el `mcp-gateway` no tiene forma de enterarse
de que un Member activó MCP salvo preguntándole al agente por el canal cifrado, así que el agente
ya tiene que ser quien dispara la llamada de todos modos; más simple que el agente llame
directamente. Credenciales de administración de Keycloak distribuidas a cada agente — rechazado
por el riesgo de seguridad ya explicado.

## Decisión 5 — Catálogo de herramientas: 78 menos las que no tienen equivalente real (FR-006)

**Decisión**: Se porta el catálogo de `GastosFamiliaresMcp` (nombres, descripciones, esquemas)
casi 1:1, EXCLUYENDO explícitamente la única herramienta sin consumidor real en el agente Rust:
`gastos_learn_bank_format` (`POST /api/Banks/{id}/learn-format`, interpretación de extractos por
IA — nunca portada, `specs/007`/`specs/024`). El resto (77) mapea directamente a las 16
capacidades ya portadas (`specs/018-036`) usando el mismo contrato de rutas HTTP ya documentado
por cada una.

**Rationale**: FR-006 exige explícitamente no prometer una capacidad no portada — mismo principio
de transparencia ya aplicado en la landing pública y en la propia investigación de `specs/036`
(donde se encontró y se dejó fuera de alcance el mismo hueco, interpretación de extractos por IA).

**Alternatives considered**: Portar las 78 y dejar que la herramienta sin consumidor real devuelva
un error MCP al invocarla — rechazado: FR-006 pide explícitamente que el catálogo NO la ofrezca en
absoluto, no que falle de forma controlada al intentarlo.

## Decisión 6 — Esquema: `Member` gana `email`/`mcp_enabled`; vínculo en tabla nueva

**Decisión**: Migración aditiva `V11__mcp_keycloak_link.sql`: añade `email TEXT` y `mcp_enabled
INTEGER NOT NULL DEFAULT 0` a `members`, más una tabla nueva `member_keycloak_links` (`member_id`
FK, `keycloak_sub TEXT UNIQUE`, `linked_at`) — separada de `members` porque el vínculo es opcional
y 1:1 con el `sub` de Keycloak (no con el email, que puede cambiar), evitando forzar `NULL`s en la
tabla principal por cada campo nuevo.

**Rationale**: Mismo patrón aditivo ya usado en todas las migraciones anteriores del agente
(`V4__members_full.sql` en adelante) — ninguna migración de esta spec borra ni renombra columnas
existentes.

**Alternatives considered**: Guardar el vínculo como una fila más en `domain::settings` (clave/valor
plano) — rechazado: el vínculo es una relación con cardinalidad e integridad propias (un `sub` no
puede vincularse a dos Members a la vez), mejor modelada como tabla con `UNIQUE`, no como texto
libre en un almacén clave/valor genérico.
