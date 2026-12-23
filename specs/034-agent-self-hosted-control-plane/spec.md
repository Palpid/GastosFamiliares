# Feature Specification: Control plane autoalojado en VPS propio

**Feature Branch**: `034-agent-self-hosted-control-plane`

**Created**: 2026-08-27

**Status**: Draft

**Input**: User description: "Sustituir el control plane actual (Cloudflare Worker + Durable Object, specs/017) por un servicio autoalojado en un VPS propio del usuario (OVH), empaquetado en Docker... Motivo: en el primer uso real en producción (specs/033), el volumen reportado por Cloudflare contra la Durable Object llegó a millones de peticiones/día sin causa identificable... El usuario decidió no depender de esa cuota y autoalojar el control plane. Cloudflare se mantiene únicamente como capa de exposición: el VPS corre un contenedor `cloudflared` (Cloudflare Tunnel)... sin usar Workers ni Durable Objects en absoluto."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Conectar el agente sin depender de la cuota de un tercero (Priority: P1)

Como responsable del proyecto, quiero que el control plane corra en mi propio VPS en vez de depender de la cuota de Durable Objects de Cloudflare, para no volver a sufrir cortes de servicio inexplicables por límites ajenos a mi propio uso real.

**Why this priority**: Es el motivo que dispara toda la spec — el incidente real de specs/033 (millones de peticiones reportadas sin causa identificable, agotando una cuota gratuita) es lo que hace inviable seguir con el control plane actual tal cual.

**Independent Test**: Levantar el nuevo control plane en el VPS y conectar el agente Rust existente (sin ningún cambio de protocolo) apuntando a la nueva URL — la conexión se autentica y queda persistente igual que hoy contra el Worker.

**Acceptance Scenarios**:

1. **Given** el agente Rust ya compilado (sin cambios de código de negocio), **When** se le indica la URL del nuevo control plane, **Then** completa el mismo protocolo de autenticación por reto-respuesta ya existente y queda conectado de forma persistente.
2. **Given** el control plane autoalojado en marcha, **When** pasan varios días de uso normal, **Then** ninguna desconexión es atribuible a un límite de cuota de un proveedor externo.

---

### User Story 2 - El acceso desde el navegador sigue funcionando igual (Priority: P1)

Como usuario del backoffice, quiero seguir accediendo a mis datos desde el navegador exactamente igual que antes (misma URL, mismo dominio, misma landing), para que la migración de infraestructura sea invisible para mí.

**Why this priority**: Sin esto, la migración rompe la experiencia ya construida en specs/017/018 y specs/033 (login, dashboard, landing pública, descarga del agente) — inaceptable para una migración de infraestructura que no debería notarse.

**Independent Test**: Visitar una URL de instancia existente (`/<InstanceId>/login`) y la landing pública (`/`) tras la migración y comprobar que ambas funcionan exactamente igual que antes.

**Acceptance Scenarios**:

1. **Given** una instancia con `InstanceId` ya conocido, **When** se visita `/<InstanceId>/login` tras la migración, **Then** el login funciona y da acceso al dashboard igual que antes, sin ningún cambio visible.
2. **Given** ningún `InstanceId` en la URL, **When** se visita la raíz del dominio, **Then** se sigue viendo la landing pública de specs/033 (descarga del agente, versión, instrucciones), sin cambios.
3. **Given** una petición del navegador al backoffice (listar tickets, editar un gasto, etc.), **When** se envía tras la migración, **Then** se traduce y responde igual que hoy, sin cambios de comportamiento.

---

### User Story 3 - Publicar una nueva versión sigue costando una sola acción (Priority: P2)

Como responsable del proyecto, quiero seguir publicando una nueva versión del control plane con una sola acción (igual que ya se consiguió en specs/033 con Cloudflare), para no perder la automatización ya lograda ni volver a procesos manuales.

**Why this priority**: Es continuidad directa de specs/033 — sin esto, la migración sería un paso atrás operativo aunque resuelva el problema de cuota.

**Independent Test**: Publicar un cambio de prueba en el control plane siguiendo el mismo mecanismo de publicación ya existente y comprobar que queda desplegado en el VPS sin ningún paso manual adicional.

**Acceptance Scenarios**:

1. **Given** un cambio listo para publicar, **When** el responsable del proyecto dispara la publicación (una sola acción), **Then** el control plane queda actualizado y funcionando en el VPS sin pasos manuales adicionales.
2. **Given** una publicación en curso, **When** se completa, **Then** no queda ninguna versión antigua y nueva compitiendo a la vez por atender conexiones.

---

### User Story 4 - Operar el control plane con confianza (Priority: P2)

Como responsable del proyecto, quiero que el control plane se recupere solo ante un fallo o un reinicio del VPS, y poder consultar sus logs cuando algo vaya mal, para poder operarlo sin depender de un panel de monitorización externo.

**Why this priority**: El control plane deja de tener la resiliencia gestionada por Cloudflare (edge global, reinicio automático) — sin esto, un fallo del VPS se traduciría en una caída de servicio sin que nadie se entere ni pueda diagnosticarla.

**Independent Test**: Forzar la caída del proceso del control plane (o reiniciar el VPS) y comprobar que se recupera solo, y que sus logs son consultables después del incidente.

**Acceptance Scenarios**:

1. **Given** el control plane en marcha, **When** su proceso falla o se detiene inesperadamente, **Then** se reinicia automáticamente sin intervención manual.
2. **Given** el VPS se reinicia (mantenimiento, caída), **When** vuelve a arrancar, **Then** el control plane arranca solo, sin que alguien tenga que conectarse a iniciarlo a mano.
3. **Given** un problema que hay que diagnosticar, **When** se consultan los logs del control plane, **Then** están disponibles con suficiente detalle para investigar (equivalente a lo que hoy ofrece el dashboard de Cloudflare).

---

### Edge Cases

- ¿Qué pasa con las conexiones de agentes activas durante el despliegue de una nueva versión? Se interrumpen brevemente y los agentes reconectan solos (ya existe ese comportamiento de reconexión automática) — una breve interrupción es aceptable, una pérdida de conexión permanente no.
- ¿Qué pasa si `cloudflared` pierde la conexión con Cloudflare? Debe reintentar solo, sin intervención manual, igual que ya hace el agente Rust ante un corte de red.
- ¿Qué pasa si el VPS se queda sin espacio en disco o recursos por acumulación de versiones antiguas de la imagen Docker? Debe existir un mecanismo para no acumular versiones indefinidamente (fuera del alcance detallado de esta spec, pero no debe ignorarse en el plan).
- ¿Qué pasa si dos agentes con el mismo `InstanceId` intentan conectar a la vez (reinstalación, migración de máquina)? Mismo comportamiento ya existente hoy (la conexión nueva sustituye a la anterior) — esta spec no lo cambia.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST proveer un control plane autoalojado que sustituya funcionalmente al Worker de Cloudflare actual, sin depender de Workers ni Durable Objects de Cloudflare.
- **FR-002**: El control plane MUST aceptar conexiones WebSocket salientes de agentes con el mismo protocolo de autenticación por reto-respuesta ya existente, sin ningún cambio de protocolo respecto al agente Rust actual.
- **FR-003**: El control plane MUST relayar el intercambio de claves por sesión de navegador (ECDH) igual que hoy, sin ver ni necesitar las claves privadas de ningún lado.
- **FR-004**: El control plane MUST traducir peticiones HTTP del navegador en mensajes RPC hacia el agente conectado correspondiente y devolver la respuesta, con el mismo contrato ya existente.
- **FR-005**: El control plane MUST servir el frontend estático compilado (landing pública, login, backoffice) bajo el mismo esquema de rutas ya existente (raíz sin `InstanceId` = landing pública; `/<InstanceId>/...` = instancia concreta).
- **FR-006**: El sistema MUST exponerse a través del dominio público existente sin abrir puertos entrantes en el VPS, mediante un túnel saliente hacia Cloudflare.
- **FR-007**: El control plane MUST empaquetarse como imagen Docker, desplegable de forma reproducible en el VPS.
- **FR-008**: El proceso del control plane MUST reiniciarse automáticamente ante un fallo o ante un reinicio del VPS, sin intervención manual.
- **FR-009**: El sistema MUST permitir consultar los logs del control plane para diagnosticar problemas después de que ocurran.
- **FR-010**: Publicar una nueva versión del control plane MUST requerir una sola acción por parte del responsable del proyecto, que dispare la construcción de la imagen y su despliegue en el VPS automáticamente.
- **FR-011**: El despliegue de una nueva versión MUST sustituir a la anterior de forma limpia — nunca dos versiones compitiendo a la vez por las mismas conexiones.
- **FR-012**: El agente Rust local MUST seguir funcionando sin ningún cambio de lógica de negocio — el único cambio permitido es la URL del control plane al que se conecta.
- **FR-013**: La landing pública y el flujo de descarga del agente (specs/033) MUST seguir funcionando igual, ajustando únicamente lo estrictamente necesario para el nuevo mecanismo de publicación.
- **FR-014**: Ninguna instancia ya conectada MUST tener que cambiar su `InstanceId` ni reconfigurarse manualmente más allá de, como mucho, actualizar la URL del control plane.

### Key Entities

Esta spec no introduce entidades de datos nuevas — reutiliza íntegramente el modelo de protocolo ya documentado en `specs/017-remote-local-agent` (agente, sesión de navegador, mensaje RPC) y el modelo de release ya documentado en `specs/033-agent-release-distribution` (versión publicada, binario). El cambio es de **dónde** corre el control plane, no de qué datos gestiona.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Cero incidentes atribuibles a un límite de cuota de un proveedor externo tras la migración.
- **SC-002**: Publicar una nueva versión del control plane sigue costando una sola acción del responsable del proyecto, con un tiempo total comparable al actual (minutos, no horas).
- **SC-003**: El 100% de las URLs de instancia existentes siguen funcionando sin ningún cambio perceptible para el usuario final tras la migración.
- **SC-004**: El control plane se recupera sin intervención manual en menos de 1 minuto tras un fallo del proceso o un reinicio del VPS.

## Assumptions

- El VPS de OVH del usuario tiene (o puede tener) Docker instalado y acceso administrativo (SSH) para el propio usuario — no para mí, dado que no tengo acceso a esa máquina.
- Cloudflare Tunnel (`cloudflared`) se ejecuta como otro contenedor en el mismo despliegue Docker, apuntando al dominio ya existente (`example.com`) — no se decide aquí un cambio de dominio.
- No hay datos que migrar: el Worker/Durable Object actual no almacena nada persistente (confirmado en `specs/033-agent-release-distribution/research.md` — todo el estado de conexión vive en el propio WebSocket, no en `state.storage`).
- El lenguaje/runtime concreto del nuevo control plane es una decisión técnica que se toma en la fase de plan, no en esta spec — cualquiera que se elija debe cumplir el mismo contrato ya documentado en `specs/017-remote-local-agent/contracts/`.
- `specs/017-remote-local-agent` y `specs/033-agent-release-distribution` quedan como referencia del contrato funcional y de los aprendizajes ya validados (protocolo de autenticación, formato de release, landing pública) — esta spec los sustituye únicamente en la infraestructura de *hosting* del control plane, no en el contrato que ambos ya fijaron.
- El acceso al VPS (credenciales SSH, IP, etc.) para desplegar de verdad es información que el usuario deberá aportar en su momento — no se asume ni se inventa aquí.
