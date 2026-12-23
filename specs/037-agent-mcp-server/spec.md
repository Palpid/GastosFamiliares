# Feature Specification: Servidor MCP integrado en la plataforma

**Feature Branch**: `037-agent-mcp-server`

**Created**: 2026-08-28

**Status**: Draft

**Input**: User description: "Activar MCP (Model Context Protocol) directamente desde la
plataforma del agente remoto, reutilizando lo máximo posible del proyecto ya existente
`D:\Desarrollo\GastosFamiliaresMcp` (servidor MCP en Rust, ~78 herramientas que ya replican 1:1 la
API REST del backend .NET, autenticación OAuth 2.1 contra Keycloak con Dynamic Client Registration
y Protected Resource Metadata, control de scope ya genérico). Flujo deseado: desde Ajustes del
backoffice (ya logueado en una instancia concreta), un interruptor 'Activar MCP'. Con MCP activado,
`https://<portal>/<InstanceId>/mcp` da acceso al servidor MCP de esa instancia. Si quien accede (un
cliente MCP) no tiene cuenta en el realm de Keycloak con su email, el propio flujo OAuth le obliga a
darse de alta y fijar contraseña — comportamiento estándar de Keycloak. Tras autenticarse, se
comprueba/concede el scope `mcp:gastos_familiares`; sin él, acceso denegado. A partir de ahí, el
cliente MCP puede usar las herramientas de esa instancia. Restricción arquitectónica real: el
agente Rust no expone una API REST plana — toda petición viaja cifrada de extremo a extremo entre
navegador y agente (ECDH por sesión); el control plane solo retransmite bytes cifrados. Un MCP
integrado en la plataforma tendría que comportarse como 'un navegador más'. También pendiente de
resolver: cómo se vincula la identidad de Keycloak con un Member concreto de una instancia
concreta."

## Nota de investigación previa (hallazgos reales, no asumidos)

- `D:\Desarrollo\GastosFamiliaresMcp` es un proyecto Rust real y funcional (workspace
  `crates/mcp-auth` + `crates/gastos-client` + `bin/mcp-server`, ~3.240 líneas), desplegado hoy en
  `mcpgasto.example.com` contra el backend `.NET` (`GASTOS_API_URL=http://localhost:5159`).
  Expone 78 herramientas MCP (una por endpoint REST del `.NET`) vía transporte HTTP "streamable"
  (`rmcp` + `axum`), protegidas por un middleware que exige un JWT de Keycloak con un scope
  concreto (`AuthContext::has_scope`, hoy configurado a `mcp:tools`) — ese mecanismo de scope ya es
  genérico y reutilizable tal cual para `mcp:gastos_familiares`.
- El realm de Keycloak (`https://auth.example.com/realms/mcp-gest`) ya existe y ya se usa en
  producción por este mismo servidor MCP — no hay que crear infraestructura de autenticación desde
  cero, solo decidir cómo se integra con instancias concretas del agente.
- **Hallazgo que cambia el diseño de fondo**: el agente remoto (`specs/017-036`) no tiene ninguna
  API REST plana a la que un servidor MCP externo pueda simplemente apuntar — cada petición de
  negocio viaja cifrada de extremo a extremo entre el navegador y el agente (intercambio de claves
  ECDH por sesión de navegador, `specs/017` FR-021/FR-021a); el control plane (`worker/`) solo
  retransmite bytes ya cifrados, nunca los descifra (`handleGatewayRequest`,
  `worker/src/server/registry.ts`). Un servidor MCP que quiera invocar las 78 herramientas de una
  instancia concreta MUST comportarse como un cliente autenticado más de ese canal — completando su
  propio intercambio de claves por sesión, no reenviando peticiones HTTP planas como hace hoy
  `GastosFamiliaresMcp` contra el `.NET`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Activar MCP para mi instancia desde Ajustes (Priority: P1)

Como Member de una instancia del agente, quiero un ajuste propio (ligado a mi email) para activar
el acceso vía MCP a mis propios datos, para poder usar asistentes de IA compatibles con MCP
(Claude, etc.) sobre mi propia familia, sin que nadie más quede expuesto ni yo mismo mientras no
lo active explícitamente.

**Why this priority**: Es el punto de entrada de toda la feature — sin este ajuste, no hay forma
de habilitar ni deshabilitar el acceso MCP por persona; por defecto MUST estar desactivado (dato
familiar sensible), y cada Member controla el suyo de forma independiente.

**Independent Test**: Con una instancia recién creada (ningún Member con MCP activado), confirmar
que `/<InstanceId>/mcp` no responde (o responde con "MCP no activado") hasta que algún Member lo
active desde su propio ajuste en Ajustes; tras activarlo, la misma URL empieza a participar en el
protocolo MCP (aunque la autenticación del paso siguiente aún la bloquee sin credenciales
válidas).

**Acceptance Scenarios**:

1. **Given** una instancia donde ningún `Member` tiene MCP activado (valor por defecto), **When**
   se visita `/<InstanceId>/mcp`, **Then** la respuesta indica claramente que MCP no está
   disponible para esa instancia — nunca un error genérico ni una ruta 404 indistinguible de
   "instancia inexistente".
2. **Given** una sesión de backoffice válida como un `Member` de una instancia, **When** ese Member
   activa "MCP activado" en su propio ajuste de Ajustes, **Then** `/<InstanceId>/mcp` empieza a
   participar en el protocolo MCP (metadatos de recurso protegido descubribles, `www-authenticate`
   en un 401 sin token) y ese Member queda de alta en Keycloak si no lo estaba ya (FR-005a).
3. **Given** un Member con MCP activo, **When** desactiva su propio ajuste (o un admin lo hace por
   él), **Then** su cuenta de Keycloak queda bloqueada de inmediato y cualquier sesión MCP suya dejar
   de funcionar — sin afectar a otros Members de la misma instancia que sigan con MCP activo.

### User Story 2 - Darme de alta y conectar mi cliente MCP por primera vez (Priority: P1)

Como usuario que quiero conectar un cliente MCP (p. ej. Claude) a mi instancia, quiero que el
propio flujo de autorización me pida mi email y, si no tengo cuenta todavía, me deje crear una con
contraseña, para no tener que gestionar una cuenta aparte manualmente antes de poder usar MCP.

**Why this priority**: Es el flujo de autenticación real que hace utilizable la feature para un
usuario nuevo — sin él, User Story 1 solo activa un interruptor sin efecto práctico.

**Independent Test**: Con MCP activado en una instancia y un cliente MCP real (p. ej. Claude)
apuntando a `/<InstanceId>/mcp`, completar el flujo de autorización con un email que nunca se usó
antes en el realm — el propio Keycloak pide alta + contraseña; al terminar, el cliente MCP queda
autorizado y puede listar las herramientas disponibles.

**Acceptance Scenarios**:

1. **Given** un cliente MCP apuntando a `/<InstanceId>/mcp` sin token, **When** intenta llamar a
   cualquier herramienta, **Then** recibe una respuesta que le dirige al flujo de autorización
   OAuth de Keycloak (metadatos de recurso protegido + Dynamic Client Registration, igual que ya
   hace `GastosFamiliaresMcp` hoy).
2. **Given** un email que nunca se autenticó en el realm, **When** completa el flujo de
   autorización, **Then** Keycloak le ofrece darse de alta (email + contraseña) antes de conceder
   el token — comportamiento nativo de Keycloak, no una pantalla propia de esta feature.
3. **Given** un email que ya tiene cuenta en el realm (de otra instancia, o de una sesión previa),
   **When** completa el flujo de autorización, **Then** solo se le pide su contraseña ya existente,
   sin tener que registrarse de nuevo.
4. **Given** un token de Keycloak válido pero sin el scope `mcp:gastos_familiares`, **When** se usa
   contra `/<InstanceId>/mcp`, **Then** el acceso se deniega explícitamente (nunca un error
   genérico ni una lista de herramientas vacía sin explicación).

### User Story 3 - Usar las herramientas MCP de mi instancia (Priority: P1)

Como usuario ya autorizado (User Story 2 completada), quiero que las herramientas MCP hagan
exactamente lo mismo que el backoffice web sobre mis datos, para poder gestionar tickets, gastos,
miembros, etc. desde un asistente de IA con la misma fiabilidad que desde el navegador.

**Why this priority**: Es el valor real de la feature — sin esto, activarla no serviría para nada
más allá de la autenticación.

**Independent Test**: Con una sesión MCP autorizada, invocar una herramienta de lectura (listar
tickets) y una de escritura (crear un gasto manual) y comprobar en el backoffice web que el
resultado es idéntico al de hacerlo desde el navegador.

**Acceptance Scenarios**:

1. **Given** una sesión MCP autorizada para la instancia A, **When** se invoca una herramienta de
   lectura (p. ej. listar tickets), **Then** el resultado es el mismo que `GET` desde el navegador
   autenticado en esa misma instancia.
2. **Given** la misma sesión, **When** se invoca una herramienta de escritura (p. ej. crear un
   gasto manual), **Then** el ticket aparece en el backoffice web de esa instancia, igual que si se
   hubiera creado desde el navegador.
3. **Given** una sesión MCP autorizada para la instancia A, **When** se intenta usarla (por
   configuración incorrecta del cliente, o cualquier otra vía) contra los datos de la instancia B,
   **Then** el acceso se rechaza — el aislamiento entre instancias ya garantizado para el navegador
   (`specs/017` FR-013) MUST mantenerse igual de estricto para MCP.
4. **Given** cualquier fallo de la herramienta invocada (dato inválido, recurso inexistente),
   **When** ocurre, **Then** el cliente MCP recibe un error MCP explícito y comprensible — nunca un
   timeout silencioso ni una respuesta vacía sin explicación.

### Edge Cases

- ¿Qué pasa si el agente de una instancia con MCP activado está desconectado (apagado) en el
  momento de una llamada MCP? Mismo comportamiento que ya existe para el navegador cuando la
  instancia no está disponible (`specs/017` User Story 1, escenario 3) — un error explícito de
  "instancia no disponible", nunca un colgado indefinido.
- ¿Qué pasa si se revoca el scope `mcp:gastos_familiares` de un usuario mientras tiene una sesión
  MCP activa? La siguiente llamada de herramienta con ese token MUST fallar por falta de scope, no
  seguir funcionando hasta que expire el token por otros motivos.
- ¿Qué pasa si dos usuarios distintos, cada uno con su propio email/cuenta de Keycloak, están
  vinculados al mismo Member de la misma instancia? Fuera de alcance de esta ronda — se asume una
  relación 1:1 entre una cuenta de Keycloak y un Member por ahora (ver Clarifications).
- ¿Qué pasa con las 78 herramientas ya catalogadas en `GastosFamiliaresMcp` que no tienen
  equivalente todavía en el agente Rust (p. ej. análisis de extractos por IA, `specs/007`, nunca
  portado)? Esas herramientas MUST NOT ofrecerse — el catálogo MCP de esta instancia refleja
  únicamente las capacidades que el agente Rust realmente tiene (misma disciplina de transparencia
  ya aplicada en la landing pública, sección "Qué no está implementado todavía").

## Clarifications

### Session 2026-08-28

- Q: ¿Debe el paso de "confirmar con las credenciales ya existentes del Member" (FR-005) tener
  protección contra fuerza bruta (límite de intentos/bloqueo)? → A: No — mismo comportamiento que
  el login normal del backoffice hoy (sin límite de intentos explícito propio de este paso); no se
  introduce ningún mecanismo nuevo en esta spec.
- Q: ¿Cómo se gestiona de verdad el ciclo de vida de la cuenta de Keycloak de un Member (alta,
  revocación, cambio de contraseña) — un panel propio en Ajustes que administra Keycloak por
  detrás, o dejarlo en manos de la UI nativa de Keycloak? → A: MCP se activa **a nivel de Member**
  (cada Member tiene un email, no solo un interruptor único de instancia). Al activar MCP para un
  Member, el sistema llama a una API propia (no Keycloak directamente desde el cliente) con ese
  email; esa API comprueba si ya existe en Keycloak y, si no, lo da de alta vía la API de
  administración de Keycloak — el propio flujo nativo de Keycloak (email de verificación/reseteo)
  es quien le pide al usuario fijar su contraseña, sin pantalla de alta propia. Un cambio de
  contraseña del Member hecho en nuestro sistema también se propaga a Keycloak vía API — pero esa
  llamada concreta MUST vivir donde ya vive la contraseña en claro (el agente, tras el canal
  cifrado de extremo a extremo), nunca en el control plane ni en el cliente/navegador. Revocación
  individual: desmarcar MCP para un Member concreto MUST bloquear (no borrar) su usuario en
  Keycloak vía la misma API de administración — revoca el acceso de inmediato sin perder la cuenta
  ni el vínculo, reactivable si se vuelve a marcar.
- Q: ¿Las herramientas MCP deben tener el mismo alcance que el Member en el navegador (lectura y
  escritura completas), o un nivel más restringido por defecto (p. ej. solo lectura) al ser un
  agente de IA quien llama, no una persona? → A: Mismo alcance que el Member en el navegador —
  lectura y escritura completas, sin restricción nueva (confirma FR-007 tal cual ya estaba
  redactado). Uso previsto explícito: que un LLM (Claude u otro) ayude a gestionar la vida
  doméstica de la familia con la misma capacidad de acción que el propio usuario, no como un
  visor de solo lectura.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Cada `Member` de una instancia MUST tener un ajuste propio "MCP activado" (booleano,
  por defecto desactivado) asociado a su email — no un único interruptor compartido por toda la
  instancia; activarlo/desactivarlo MUST requerir una sesión de backoffice ya autenticada como ese
  Member (o un admin de la instancia editando el ajuste de otro Member, mismo nivel de protección
  que el resto de Ajustes).
- **FR-001a**: `/<InstanceId>/mcp` MUST estar disponible en cuanto al menos un `Member` de esa
  instancia tenga MCP activado — no existe un interruptor de instancia aparte del agregado de los
  ajustes por Member.
- **FR-002**: Con ningún `Member` de una instancia con MCP activado, `/<InstanceId>/mcp` MUST
  responder de forma que distinga claramente "MCP no disponible para esta instancia" de "instancia
  inexistente" y de "error del servidor" — nunca un 404/500 indistinguible.
- **FR-003**: Con MCP activado, `/<InstanceId>/mcp` MUST implementar el transporte y el
  descubrimiento estándar de MCP (Protected Resource Metadata, Dynamic Client Registration) contra
  el mismo realm de Keycloak ya usado por `GastosFamiliaresMcp`
  (`auth.example.com/realms/mcp-gest`) — sin introducir un mecanismo de autenticación nuevo.
- **FR-004**: Toda llamada a una herramienta MCP MUST exigir un token de Keycloak válido con el
  scope `mcp:gastos_familiares` — sin él, acceso denegado con un error explícito, nunca una lista
  de herramientas vacía sin explicación ni un fallo silencioso.
- **FR-005**: Antes de conceder el scope `mcp:gastos_familiares` para una instancia concreta, el
  sistema MUST vincular la cuenta de Keycloak recién autenticada con un `Member` real de esa
  instancia, confirmando las credenciales locales ya existentes de ese `Member` (username/password
  del backoffice) — una vinculación por par (cuenta de Keycloak, instancia), reutilizable en
  siguientes accesos sin repetir la confirmación. Este paso de confirmación sigue el mismo
  comportamiento que el login normal del backoffice (sin límite de intentos propio distinto al que
  ya tenga, si alguno, el login del navegador).
- **FR-005a**: Al activar MCP para un `Member` (FR-001), el sistema MUST comprobar si ya existe una
  cuenta de Keycloak con el email de ese Member — si no existe, MUST darla de alta vía la API de
  administración de Keycloak (llamada servidor-a-servidor, nunca directa desde el cliente/navegador
  ni desde el propio cliente MCP); el propio flujo nativo de Keycloak (correo de
  verificación/restablecimiento) MUST ser quien le pida al usuario fijar su contraseña — sin
  pantalla de alta propia en esta plataforma.
- **FR-005b**: Un cambio de la contraseña local de un `Member` (ya vinculado a Keycloak) hecho
  desde el backoffice MUST propagarse a su cuenta de Keycloak vía la API de administración. Esta
  llamada MUST originarse donde la contraseña en claro ya está disponible de forma legítima (el
  agente, tras el canal cifrado de extremo a extremo) — MUST NOT pasar por el control plane ni por
  el cliente/navegador en ningún momento.
- **FR-006**: El catálogo de herramientas MCP ofrecido por una instancia MUST limitarse a las
  capacidades de negocio que el agente Rust de esa instancia realmente implementa hoy — ninguna
  herramienta MUST prometer una capacidad no portada (p. ej. interpretación de extractos por IA).
- **FR-007**: Cada llamada de herramienta MCP MUST producir en el agente el mismo efecto
  observable (mismos datos leídos, mismos cambios persistidos, mismas validaciones aplicadas) que
  la petición equivalente ya expuesta al backoffice web para esa instancia — sin una ruta de
  negocio paralela ni reglas distintas.
- **FR-008**: El aislamiento entre instancias ya garantizado para sesiones de navegador
  (`specs/017` FR-013) MUST mantenerse igual de estricto para sesiones MCP — una sesión MCP
  autorizada para una instancia MUST NOT poder leer ni modificar datos de otra.
- **FR-009**: Desactivar MCP para un `Member` concreto (FR-001) MUST bloquear (no borrar) su cuenta
  de Keycloak vía la API de administración, invalidando de inmediato cualquier sesión MCP activa
  vinculada a ese Member — no basta con dejar de aceptar sesiones nuevas. Volver a activarlo MUST
  desbloquear la misma cuenta ya existente, sin repetir el alta ni perder el vínculo (FR-005).
- **FR-010**: Un fallo de cualquier herramienta MCP (dato inválido, recurso inexistente, agente
  desconectado) MUST traducirse siempre a un error MCP explícito y comprensible — nunca un panic
  del agente, un timeout silencioso ni una respuesta vacía sin explicación.

### Key Entities

- **Vínculo Keycloak↔Member**: relación nueva, por instancia, entre una identidad de Keycloak
  (email/`sub`) y un `Member` local de esa instancia — necesaria para FR-005; no existe hoy en
  ningún lado (ni en el agente, ni en `GastosFamiliaresMcp`, que no distingue "de qué instancia" es
  cada llamada porque hoy solo habla con un backend único).
- **Ajuste "MCP activado"**: booleano por `Member` (FR-001), no por instancia — campo nuevo en el
  propio `Member` (o en un ajuste con clave por Member), junto con su email si no lo tenía ya.
- **Cuenta de Keycloak del Member**: entidad gestionada por Keycloak, no por el agente — el agente
  solo conoce su email y el estado del vínculo (FR-005a); la cuenta en sí (contraseña, bloqueo) se
  administra vía la API de administración de Keycloak, nunca se replica localmente.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Con ningún Member con MCP activado (valor por defecto), el 100% de las instancias
  existentes no exponen ninguna herramienta MCP — cero cambio de comportamiento para quien no lo
  active.
- **SC-002**: Un usuario nuevo (sin cuenta de Keycloak previa) completa el flujo de alta +
  vinculación + primera llamada de herramienta MCP con éxito, sin intervención manual de un
  administrador del sistema más allá de sus propias credenciales de Member ya existentes.
- **SC-003**: El 100% de las herramientas MCP ofrecidas producen resultados idénticos a la
  operación equivalente desde el backoffice web, verificado comparando ambos caminos sobre los
  mismos datos.
- **SC-004**: Ningún intento de acceso cruzado entre instancias (sesión MCP de A usada contra B)
  tiene éxito, en el 100% de los intentos probados.
- **SC-005**: Desactivar MCP corta el acceso de cualquier sesión activa en menos de 1 minuto.

## Assumptions

- **Vínculo Keycloak↔Member (FR-005)**: se resuelve pidiendo, tras el primer login de Keycloak
  para una instancia dada, confirmación con las credenciales YA existentes del `Member` local
  (mismo username/password que ya usa en el backoffice web) — vincula esa cuenta de Keycloak a ese
  `Member` concreto de esa instancia concreta, una sola vez; siguientes accesos no repiten la
  confirmación. Es la opción que reutiliza el mecanismo de identidad que la instancia ya tiene
  (el login local de Member), en vez de introducir un sistema de invitación/aprobación nuevo. Si
  al implementar esta ronda resulta que se prefiere otro mecanismo (p. ej. invitación explícita
  desde Ajustes por un admin), es una decisión a revisar en la fase de plan, no un hecho ya
  validado con el usuario.
- El realm de Keycloak (`auth.example.com/realms/mcp-gest`), su registro de cliente OAuth
  (Dynamic Client Registration) y el propio scope `mcp:gastos_familiares` se gestionan como
  infraestructura ya existente/operativa del usuario — esta spec no cubre su alta/configuración
  inicial en Keycloak, solo cómo la plataforma la consume.
- El transporte y el mecanismo criptográfico exactos con los que un servidor MCP "se comporta como
  un navegador más" frente al agente (cómo completa su propio intercambio de claves ECDH por
  sesión, dónde vive ese código, si corre dentro del control plane o como un servicio aparte) son
  decisiones técnicas de la fase de plan, no de esta spec — el contrato observable exigido aquí es
  el de FR-007 (mismo efecto que el backoffice web), no el mecanismo.
- Las ~78 herramientas ya catalogadas en `GastosFamiliaresMcp` (nombres, descripciones, esquemas de
  entrada) se reutilizan como catálogo de referencia — la fase de plan decide cuántas de ellas
  tienen ya equivalente real en el agente Rust (FR-006 excluye las que no) y si se portan todas de
  una vez o por rondas.
- Un `Member` puede vincularse a como mucho una cuenta de Keycloak activa a la vez por esta ronda
  (ver Clarifications) — permitir múltiples cuentas de Keycloak por Member, o un Member compartido
  entre varias cuentas, queda fuera de alcance.
