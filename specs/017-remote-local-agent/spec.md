# Feature Specification: Portal remoto con agente local

**Feature Branch**: `017-remote-local-agent`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Convertir Gastos Familiares en una aplicación con frontend centralizado en Cloudflare y backend funcional ejecutado mediante un agente local Rust instalado en la infraestructura del cliente.

## Clarifications

### Session 2026-08-25

- Q: ¿Cloudflare puede llegar a ver el contenido en claro de las peticiones/respuestas mientras las retransmite, o el payload debe ir cifrado de extremo a extremo entre el navegador y el agente para que Cloudflare solo transporte bytes opacos? → A: Cifrado de extremo a extremo a nivel de aplicación — Cloudflare nunca ve contenido en claro, ni siquiera transitoriamente.
- Q: ¿Cómo verifica el registro de Cloudflare que una conexión WebSocket que reclama un `InstanceId` concreto es realmente el agente legítimo de esa instalación? → A: Reto-respuesta firmado con la clave privada de la identidad criptográfica del agente (FR-002), en cada conexión.
- Q: ¿Qué orden de magnitud de agentes conectados simultáneamente debe soportar esta Fase 1? → A: Cientos (100–999 agentes concurrentes).
- Q: ¿Cuál es el tiempo máximo aceptable para que el agente se reconecte tras una interrupción temporal de red? → A: ≤30 segundos.
- Q: Cuando llega una nueva conexión para un `InstanceId` que ya tiene una conexión activa registrada, ¿qué debe hacer el registro? → A: La conexión nueva sustituye a la antigua inmediatamente (se cierra la vieja si seguía viva).

### Session 2026-08-25 (continuación)

- Q: ¿Este modo de acceso remoto (Cloudflare + agente) debe coexistir con el despliegue self-hosted actual (specs/001-016), o debe sustituirlo como única vía soportada? → A: Sustituye — el acceso remoto se convierte en la única vía soportada; specs/001-016 quedan deprecadas.
- Q: Dado que el acceso remoto sustituirá al despliegue actual, ¿esta spec debe fijar solo el contrato de conectividad, o debe ampliarse para incluir también las 16 capacidades de negocio como requisitos propios? → A: Se amplía — las 16 capacidades pasan a ser requisitos propios de esta spec, incorporados por referencia a specs/001-016 (ver FR-023).
- Q: `specs/006-rest-api-and-auth` documenta que hoy solo backups exige JWT — ahora que este agente será la única vía de acceso vía Internet, ¿el port debe corregir ese hueco o reproducirlo tal cual? → A: Corregir — el agente exige JWT válido de forma consistente en todos los endpoints.
- Q: ¿Debe existir algún control de admisión para agentes nuevos, o cualquier agente autenticado puede autorregistrar su propio `InstanceId` sin intervención de un operador? → A: Registro abierto — cualquier agente autenticado (FR-002a) registra su propio InstanceId sin aprobación.
- Q: Para el cifrado de extremo a extremo (FR-021), ¿cómo obtiene el navegador la clave para cifrar hacia el agente correcto antes de que exista sesión? → A: Intercambio de claves efímero (ECDH) por conexión — Cloudflare solo relay de valores públicos, la clave de sesión nunca sale del navegador ni del agente.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Acceso remoto a una instancia familiar (Priority: P1)

Como usuario de Gastos Familiares quiero acceder desde cualquier navegador a la URL correspondiente a mi instalación para utilizar la aplicación aunque los datos permanezcan almacenados en mi propia infraestructura.

Cada instalación dispondrá de un identificador público corto denominado `InstanceId`.

Ejemplo:

```text
https://gastos.example.com/7K4M-P9Q2/login
https://gastos.example.com/7K4M-P9Q2/dashboard
```

El `InstanceId` identifica una instalación y sirve exclusivamente para routing. No constituye una credencial de autenticación.

**Why this priority**: Sin esta capacidad no existe producto — es el flujo de entrada de cualquier usuario final al sistema.

**Independent Test**: En una máquina limpia: (1) instalar el agente, (2) obtener su `InstanceId`, (3) abrir `/<InstanceId>/login`, (4) introducir un usuario local válido, (5) comprobar que la autenticación se realiza contra el agente, (6) acceder al dashboard.

**Acceptance Scenarios**:

1. **Given** el agente `7K4M-P9Q2` está conectado, **When** un navegador abre `/7K4M-P9Q2/login`, **Then** el portal debe encontrar el agente correspondiente.
2. **Given** existe un usuario válido en la base local del cliente, **When** introduce sus credenciales, **Then** la validación debe realizarse en el agente local.
3. **Given** el agente no está conectado, **When** alguien abre su URL, **Then** el portal debe informar de que la instancia no está disponible.

---

### User Story 2 - Agente autónomo multiplataforma (Priority: P1)

Como cliente quiero instalar Gastos Familiares mediante un agente sencillo que no requiera instalar runtimes, bases de datos externas ni otras dependencias.

**Why this priority**: Es la promesa de distribución del producto (Windows/Linux/macOS, cero dependencias) — sin esto no hay instalación viable en casa del cliente.

**Independent Test**: En una máquina limpia: (1) instalar el agente, (2) ejecutarlo, (3) comprobar que genera o recupera su identidad, (4) comprobar que conecta con Cloudflare, (5) comprobar que puede ejecutar una operación de Gastos Familiares.

**Acceptance Scenarios**:

1. **Given** una máquina Windows compatible sin Rust, .NET, Java, Python o Node, **When** se instala el agente, **Then** debe funcionar sin instalar runtimes adicionales.
2. El mismo principio debe cumplirse en Linux y macOS.

---

### User Story 3 - Conexión saliente sin abrir puertos (Priority: P1)

Como cliente quiero utilizar el servicio detrás de NAT o firewall sin configurar puertos entrantes.

**Why this priority**: La mayoría de instalaciones domésticas están detrás de NAT/firewall sin acceso administrativo al router — exigir puertos entrantes haría el producto inviable para el público objetivo.

**Independent Test**: Levantar el agente en una red doméstica típica (NAT, sin port forwarding) y comprobar que la conexión con Cloudflare se establece y sobrevive a un corte de red simulado.

**Acceptance Scenarios**:

1. **Given** el agente tiene acceso HTTPS saliente, **When** se inicia, **Then** debe establecer automáticamente una conexión segura con Cloudflare.
2. **Given** se pierde temporalmente Internet, **When** vuelve la conectividad, **Then** el agente debe reconectarse automáticamente.

---

### User Story 4 - Consultar datos locales desde el frontend (Priority: P1)

Como usuario quiero utilizar el frontend web centralizado mientras todos mis datos permanecen en la máquina donde está instalado el agente.

**Why this priority**: Es el ciclo de uso normal de la aplicación una vez autenticado — sin esto el acceso remoto (User Story 1) no tiene ninguna utilidad práctica.

**Independent Test**: Con sesión iniciada, solicitar un dato conocido (p. ej. gastos del mes) desde el frontend y comprobar que la respuesta corresponde exactamente a los datos locales del agente correcto.

**Acceptance Scenarios**:

1. **Given** el usuario solicita sus gastos mensuales, **When** el frontend envía la operación, **Then** Cloudflare debe enrutarla al agente correcto, el agente debe consultar su almacenamiento local, y la respuesta debe regresar exclusivamente a la petición que la originó.

---

### User Story 5 - Portal administrativo mínimo (Priority: P2)

Como operador del servicio quiero disponer de una página administrativa mínima que permita conocer qué agentes están conectados actualmente.

El portal administrativo NO gestiona usuarios finales de Gastos Familiares. Debe mostrar exclusivamente información técnica de las conexiones: `InstanceId`, estado online, versión del agente, plataforma y, opcionalmente, fecha/hora de conexión actual.

**Why this priority**: Es una herramienta operativa de soporte, no bloquea el uso del producto por parte de los usuarios finales — de ahí P2 frente a P1.

**Independent Test**: Con varios agentes conectados simultáneamente, abrir el panel administrativo y verificar que el recuento y los datos mostrados coinciden con la realidad.

**Acceptance Scenarios**:

1. **Given** existen 5 agentes conectados, **When** el operador abre el panel administrativo, **Then** debe ver "5 agentes conectados" y debe poder ver sus respectivos `InstanceId`.

---

### Edge Cases

- ¿Qué ocurre cuando dos peticiones llegan casi simultáneamente para el mismo `InstanceId`? El sistema debe correlacionar cada respuesta únicamente con la petición que la originó (ver FR-011), sin cruzar resultados entre peticiones concurrentes del mismo agente.
- ¿Qué ocurre si una petición dirigida a un `InstanceId` intenta ejecutarse en la conexión de otro agente? Debe ser imposible por diseño, no solo por configuración (ver FR-013).
- ¿Qué ocurre si el agente tarda más que el timeout configurado en responder? La respuesta tardía debe descartarse; el llamador ya debe haber recibido un error de timeout (ver FR-012).
- ¿Qué ocurre si el agente se reinicia o actualiza? Debe conservar su identidad y, por tanto, su `InstanceId` (ver FR-002); si su conexión anterior seguía registrada como activa, la nueva conexión (ya reautenticada vía FR-002a) la sustituye de inmediato en el registro (ver FR-009).
- ¿Qué ocurre si Cloudflare reinicia el proceso que mantiene el registro de conexiones activas? Todos los agentes deben detectarlo y reconectarse automáticamente (ver FR-018), y mientras tanto sus instancias deben considerarse no disponibles (User Story 1, escenario 3).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** (InstanceId): Cada instalación MUST disponer de un `InstanceId` único, corto, apto para URLs, fácil de copiar, sin información personal, no secuencial y con entropía suficiente para evitar colisiones prácticas. Formato orientativo: `7K4M-P9Q2`. La implementación MAY usar Base32 Crockford u otro formato equivalente.
- **FR-002** (Identidad del agente): El agente MUST generar o disponer de una identidad criptográfica propia, que MUST persistir entre reinicios y actualizaciones. El `InstanceId` MAY derivarse de dicha identidad.
- **FR-002a** (Autenticación de conexión): Cada vez que el agente establece o restablece la conexión con el registro, MUST demostrar la posesión de la clave privada de su identidad (FR-002) mediante un reto-respuesta firmado; el registro MUST rechazar cualquier conexión que reclame un `InstanceId` sin superar esa verificación. *(Clarificación de la sesión 2026-08-25.)*
- **FR-003** (Datos locales): Usuarios, contraseñas/hashes, roles, gastos, tickets, imágenes, categorías, establecimientos, productos, configuración familiar, histórico y lógica de negocio específica MUST permanecer en infraestructura del cliente. Cloudflare MUST NOT ser el almacenamiento principal de estos datos.
- **FR-004** (Gestión de usuarios): Cada instalación MUST gestionar sus propios usuarios. Cloudflare MUST NOT crear usuarios familiares, almacenar sus contraseñas o roles, ni autenticarlos directamente. El login en `/<InstanceId>/login` debe enviar las credenciales al agente correspondiente para su validación.
- **FR-005** (Frontend): El frontend MUST ser centralizado y desplegado en Cloudflare, servible como contenido estático.
- **FR-006** (Control Plane): La infraestructura Cloudflare deberá limitarse a: servir el frontend, recibir conexiones de agentes, resolver `InstanceId → conexión`, enrutar peticiones y respuestas como payload opaco cifrado (ver FR-021, sin descifrarlo ni inspeccionarlo), correlacionar respuestas, y mostrar conexiones activas en el portal administrativo.
- **FR-007** (Sin base de datos central): La Fase 1 MUST NOT requerir una base de datos central (D1, PostgreSQL, MySQL, SQL Server, Redis u otra). No se requiere histórico de instalaciones.
- **FR-008** (Agentes conectados): La infraestructura MUST poder determinar qué agentes están conectados actualmente. El estado online es efímero: al desconectarse, el agente deja de considerarse activo.
- **FR-009** (Registro de conexiones): El sistema MAY utilizar un registro global de conexiones activas en memoria (p. ej. un Durable Object), mapeando cada `InstanceId` a su conexión WebSocket. No debe utilizarse persistencia de aplicación para mantener esta lista. El registro MUST soportar del orden de cientos (100–999) de agentes conectados simultáneamente en esta Fase 1 sin degradación perceptible. Si llega una nueva conexión autenticada (FR-002a) para un `InstanceId` que ya tiene una conexión activa, el registro MUST sustituir la conexión antigua por la nueva de inmediato y cerrar la antigua si seguía abierta. *(Escala y comportamiento de sustitución clarificados en la sesión 2026-08-25.)*
- **FR-010** (Comunicación saliente): El agente MUST iniciar una conexión saliente segura. No se deben requerir puertos entrantes, NAT manual, port forwarding, IP fija, ni un servidor HTTP accesible públicamente en casa del cliente.
- **FR-011** (RPC): La comunicación deberá soportar operaciones petición/respuesta; cada petición MUST disponer de un identificador de correlación (`request_id`, `instance_id`, `operation`, `payload`).
- **FR-012** (Timeout): Toda llamada remota MUST disponer de timeout; una respuesta recibida después del timeout MUST descartarse.
- **FR-013** (Aislamiento): Una petición dirigida a un `InstanceId` concreto MUST NOT poder ser ejecutada accidentalmente por la conexión de otro `InstanceId`. Esta garantía se apoya en la verificación de identidad de FR-002a — sin ella, el aislamiento dependería solo de que nadie más adivine el `InstanceId`, lo cual no es suficiente.
- **FR-014** (Agente en Rust): El agente MUST implementarse en Rust.
- **FR-015** (Binario autónomo): La distribución MUST proporcionar un único ejecutable principal sin runtimes externos. Se permiten archivos generados durante la ejecución (base de datos, configuración, logs, credenciales, tickets, imágenes).
- **FR-016** (Plataformas): Se deberán generar versiones para Windows, Linux y macOS (targets mínimos a evaluar en planificación: Windows x86_64, Linux x86_64, macOS x86_64, macOS ARM64).
- **FR-017** (Instalación): Cada plataforma deberá disponer de un procedimiento sencillo de instalación; el agente deberá poder iniciarse automáticamente con el sistema.
- **FR-018** (Reconexión): El agente MUST reconectarse automáticamente tras pérdida de Internet, reinicio de Cloudflare, interrupción temporal o reinicio de la máquina local, en un plazo máximo de 30 segundos desde que la conectividad se restablece. *(Objetivo numérico añadido en la sesión de clarificación 2026-08-25.)*
- **FR-019** (Portal administrativo): Debe existir una página administrativa mínima; su autenticación puede usar inicialmente una credencial administrativa configurada mediante secreto de despliegue. No forma parte del sistema de usuarios familiares.
- **FR-020** (Información del portal administrativo): La Fase 1 debe mostrar únicamente información en tiempo real (InstanceId, plataforma, versión, estado online); no se requiere histórico.
- **FR-021** (Cifrado de extremo a extremo): El contenido de cada petición/respuesta (incluyendo credenciales de login y cualquier dato de negocio) MUST cifrarse a nivel de aplicación entre el navegador y el agente, de forma que Cloudflare (Worker y Durable Object) solo retransmite bytes opacos y MUST NOT poder leer el contenido en claro en ningún punto del tránsito, ni siquiera transitoriamente en memoria. Aplica a FR-003 y FR-006. *(Clarificación de la sesión 2026-08-25.)*
- **FR-021a** (Establecimiento de la clave de cifrado): Al iniciar cada conexión, el navegador y el agente MUST establecer la clave de sesión de FR-021 mediante un intercambio de claves efímero (p. ej. ECDH); Cloudflare MAY retransmitir los valores públicos del intercambio (no secretos) pero MUST NOT tener acceso a la clave de sesión resultante. La clave MUST renovarse en cada nueva conexión, no reutilizarse entre sesiones. *(Clarificación de la sesión 2026-08-25.)*
- **FR-022** (Sustitución del despliegue actual): Este modo de acceso remoto MUST convertirse en la única vía de despliegue soportada de Gastos Familiares; el despliegue self-hosted actual (instalador Windows, servicio local, acceso directo por LAN — ver `specs/001-016`) MUST considerarse deprecado a efectos de roadmap. Esto implica que el agente Rust MUST exponer, tras el contrato de conectividad definido en esta spec, las capacidades de negocio ya documentadas en `specs/001-016` — su port no es una fase opcional futura, sino condición necesaria para poder retirar el despliegue actual. *(Clarificación de la sesión 2026-08-25 — este requisito es una decisión de roadmap, no de arquitectura de conectividad; su planificación detallada excede esta spec y debería descomponerse en specs de implementación propias por capacidad, reutilizando specs/001-016 como base según el patrón ya establecido en esta sesión de trabajo.)*

- **FR-023** (Capacidades de negocio incorporadas por referencia): El agente MUST implementar, tras el contrato de conectividad de FR-001 a FR-022, las 16 capacidades de negocio ya especificadas y auditadas en `specs/001-016`, cada una regida por los requisitos funcionales, reglas de negocio, casos límite y criterios de aceptación ya documentados en su spec de origen — incorporados aquí por referencia como parte del alcance obligatorio de esta feature, no reescritos íntegramente para evitar duplicación y divergencia con esas 16 specs ya existentes:

  | Spec origen | Capacidad |
  |---|---|
  | `specs/001-ticket-capture-vision` | Captura y extracción de tickets por IA de visión |
  | `specs/002-ticket-review-lifecycle` | Revisión, edición y ciclo de vida de tickets |
  | `specs/003-expense-splits` | Repartos de gasto y aportación |
  | `specs/004-product-catalog` | Catálogo de clasificación de productos |
  | `specs/005-providers-and-locations` | Proveedores y locales |
  | `specs/006-rest-api-and-auth` | Contrato de API y autenticación de usuarios familiares (dentro del agente) |
  | `specs/007-bank-statement-import` | Importación de extractos bancarios |
  | `specs/008-backups` | Copias de seguridad |
  | `specs/009-periodic-expenses` | Gastos periódicos (recurrentes) |
  | `specs/010-dashboard` | Dashboard analítico |
  | `specs/011-reports-and-export` | Informes y exportación CSV |
  | `specs/012-member-management` | Gestión de miembros familiares |
  | `specs/013-settings-and-ai-provider-catalog` | Ajustes generales y catálogo de proveedores de IA |
  | `specs/014-telegram-bot` | Bot de Telegram |
  | `specs/015-ai-vision-and-text-services` | Servicios de IA (visión e interpretación de texto) |
  | `specs/016-seed-data-bootstrap` | Arranque y datos semilla |

  Cuando un requisito de una spec origen entra en conflicto con un requisito de conectividad de esta spec (p. ej. un modelo de autorización distinto), prevalece esta spec 017 para todo lo relativo a transporte/identidad/aislamiento remoto.

- **FR-024** (Corrección del hueco de autorización heredado): `specs/006-rest-api-and-auth` (FR-006 de esa spec) documenta que, en el sistema actual, solo el endpoint de copias de seguridad exige JWT — el resto de la API responde sin token pese a tener la infraestructura de autenticación montada. El agente MUST NOT reproducir ese comportamiento: MUST exigir un JWT válido de forma consistente en todos los endpoints de negocio expuestos a través del canal remoto, sin excepciones por controller. Esta corrección se considera parte del port, no una feature aparte. *(Clarificación de la sesión 2026-08-25 — corrige explícitamente el hallazgo crítico documentado en `Docs/AuditoriaEspecificacionesFuncionales.md` §1.1.)*

*Todos los requisitos anteriores proceden literalmente de la entrada del usuario para esta feature, salvo FR-002a, FR-021, FR-022 y FR-023, añadidos durante la sesión de clarificación del 2026-08-25 — no hay requisitos inventados sin trazabilidad ni [NEEDS CLARIFICATION] pendientes; los huecos de alcance no cubiertos se documentan como Assumptions más abajo, no como requisitos.*

### Key Entities

- **Instance**: instalación autónoma de Gastos Familiares. Conceptualmente `{ InstanceId, AgentIdentity }`. No existe necesariamente como registro persistente en la nube.
- **AgentConnection**: representa una conexión activa. Conceptualmente `{ instance_id, websocket, platform, version, connected_at }`. Su vida está ligada a la conexión actual — es efímera, no persistida.
- **RemoteRequest**: conceptualmente `{ request_id, instance_id, operation, timeout }`. Es efímera, vive solo durante el ciclo petición/respuesta.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un cliente puede instalar el agente en una máquina limpia sin instalar runtimes adicionales.
- **SC-002**: El agente establece automáticamente una conexión saliente con Cloudflare.
- **SC-003**: El portal puede localizar el agente utilizando únicamente su `InstanceId`.
- **SC-004**: Un usuario puede autenticarse contra su instalación local desde `/<InstanceId>/login`.
- **SC-005**: Los datos de Gastos Familiares no necesitan almacenarse centralmente.
- **SC-006**: El portal administrativo muestra correctamente el número de agentes conectados actualmente.
- **SC-007**: El portal administrativo permite identificar cada conexión mediante `InstanceId`, plataforma y versión.
- **SC-008**: La aplicación recupera automáticamente la conexión en 30 segundos o menos después de una interrupción temporal.
- **SC-009**: Windows, Linux y macOS pueden ejecutar el agente sin runtimes adicionales.
- **SC-010**: La infraestructura cloud funciona sin base de datos central.
- **SC-011**: El sistema soporta al menos varios cientos de agentes conectados simultáneamente sin degradación perceptible del enrutamiento o del panel administrativo. *(Añadido en la sesión de clarificación 2026-08-25.)*

## Assumptions

*Estas asunciones cubren huecos de alcance que el texto original del usuario no resolvía explícitamente. Se documentan aquí (en vez de bloquear con `[NEEDS CLARIFICATION]`) como supuestos razonables y reversibles — deben confirmarse o corregirse antes de `/speckit-plan`, ya que cambian sustancialmente el trabajo de implementación:*

- ~~**Relación con el despliegue actual**: se asume que este modo de acceso remoto es adicional...~~ **RESUELTO (sesión de clarificación 2026-08-25): este modo de acceso remoto SUSTITUYE al despliegue self-hosted actual como única vía soportada** — `specs/001-016` (instalador Windows, servicio local, acceso directo por LAN) quedan marcadas como deprecadas de cara al roadmap. Esto implica que, más allá del contrato de conectividad que fija esta spec, el trabajo de "portar" las 16 capacidades de negocio ya documentadas al interior del agente Rust (ver siguiente asunción) no es opcional ni una fase futura desacoplada — es un prerrequisito para poder retirar el despliegue actual. Ver FR-022.
- ~~**Alcance funcional del agente**: se asume que esta especificación fija solo el contrato de conectividad...~~ **RESUELTO (sesión de clarificación 2026-08-25): las 16 capacidades de negocio pasan a ser requisitos propios de esta spec**, incorporados por referencia a `specs/001-016` en FR-023 (no reescritos palabra por palabra, para no duplicar ~90 requisitos ya auditados). Esta spec 017 ahora cubre tanto el contrato de conectividad (FR-001 a FR-022) como el alcance funcional completo del agente (FR-023).
- ~~**Aprobación de agentes nuevos**: se asume que...~~ **CONFIRMADO (sesión de clarificación 2026-08-25): Fase 1 usa registro abierto** — cualquier agente que supere la autenticación por reto-respuesta (FR-002a) puede autorregistrar su `InstanceId` sin aprobación administrativa previa. Coherente con que "Out of Scope" excluye licencias/pagos/registro comercial para esta fase.
- **Formato de sesión tras el login**: la clave de cifrado por conexión ya queda fijada (FR-021a, ECDH efímero), pero el mecanismo de sesión de aplicación tras un login exitoso (p. ej. cómo se representa "sigo autenticado" en peticiones sucesivas dentro de la misma conexión cifrada — token de sesión, expiración, renovación) no se especifica — se deja como decisión técnica para `/speckit-plan`, siempre que preserve la garantía de FR-013 (aislamiento entre instancias) y no reintroduzca el hueco de autorización que FR-024 corrige explícitamente.
- **Relación con la constitución del proyecto**: esta arquitectura introduce una dependencia de infraestructura externa obligatoria (Cloudflare) para el modo de acceso remoto, lo cual es una desviación consciente del Principio V de `.specify/memory/constitution.md` ("un solo proceso, self-contained, sin dependencias externas de runtime obligatorias") tal como está redactado hoy para el despliegue local. Se asume que esto se resolverá como una modificación explícita de la constitución (o una excepción documentada equivalente a D041) en una fase posterior, no como parte de esta spec.

## Architecture Constraints

*(Sección adicional, no estándar del template — se conserva porque el usuario la definió como restricción arquitectónica no negociable, no como una elección de implementación libre a decidir en `/speckit-plan`.)*

```text
                    CLOUDFLARE

            ┌──────────────────┐
            │ Static Frontend  │
            └────────┬─────────┘
                     │
                  Worker
                     │
                     ▼
            ┌──────────────────┐
            │ Durable Object   │
            │ Agent Registry   │
            └────────┬─────────┘
                     │ WebSocket
       ┌─────────────┼─────────────┐
       ▼             ▼             ▼

    Rust Agent    Rust Agent    Rust Agent
       │             │             │
       ▼             ▼             ▼
   Local Data     Local Data     Local Data
```

## Out of Scope

La Fase 1 NO incluye: licencias, pagos, suscripciones, Stripe, trials, registro comercial de clientes, histórico de conexiones, contador histórico de instalaciones, gestión cloud de usuarios finales, recuperación de contraseñas desde cloud, almacenamiento cloud de gastos, almacenamiento cloud de tickets, base de datos central, sincronización cloud, actualizaciones automáticas avanzadas.

## Fundamental Principle

> **Cloudflare proporciona frontend y transporte. La aplicación y sus datos viven en la infraestructura del cliente.**
