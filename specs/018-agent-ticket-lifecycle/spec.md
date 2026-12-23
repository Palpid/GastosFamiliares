# Feature Specification: Ciclo de vida completo de tickets a través del agente remoto

**Feature Branch**: `018-agent-ticket-lifecycle`

**Created**: 2026-08-25

**Status**: Draft

**Input**: User description: "Portar la capacidad completa de gestión de tickets (specs/002-ticket-review-lifecycle) al agente local Rust de specs/017-remote-local-agent, como primera de las 15 capacidades de negocio restantes incorporadas por referencia (FR-023 de specs/017-remote-local-agent/spec.md). Alcance: no solo el listado de solo lectura ya portado en agent/src/domain/tickets.rs (T040 de specs/017), sino el ciclo de vida completo del ticket tal como lo describe specs/002-ticket-review-lifecycle — líneas de ticket, repartos de gasto (expense splits, ver specs/003-expense-splits en la medida en que tickets dependa de ello), asociación con proveedor, cambios de estado de revisión, edición y borrado — expuesto a través del despacho RPC genérico ya existente (agent/src/rpc/dispatch.rs) y protegido por el mismo middleware de sesión (agent/src/auth/middleware.rs). El frontend ya existente debe poder consumir esta capacidad a través del canal remoto (secureChannel.ts / client.ts) igual que ya lo hace en el modo self-hosted actual contra el backend .NET, sin regresiones en ese modo self-hosted (Principio VII de la constitución: cambios aditivos). Reutilizar el patrón establecido por T039–T042 de specs/017 (puerto de dominio en agent/src/domain/, despacho genérico, validación de sesión sin excepciones)."

## Contexto y alcance

`specs/017-remote-local-agent` (FR-023) incorpora por referencia las 16 capacidades de negocio de
`specs/001-016` como requisitos propios del agente remoto. Su Fase 6 (US4) portó como **capacidad
de referencia** un subconjunto de solo lectura de tickets (`agent/src/domain/tickets.rs`) para
demostrar el patrón de extremo a extremo, dejando explícitamente el port completo para una ronda
futura (T044 de `specs/017-remote-local-agent/tasks.md`).

Esta spec es esa ronda futura: el port **completo** del ciclo de vida de tickets ya descrito y
comprobado en producción por `specs/002-ticket-review-lifecycle` (revisión completa, gasto manual,
cambios de estado, borrado en cascada, navegación, normalización de líneas) y su dependencia
`specs/003-expense-splits` (repartos), ahora accesible también a través del portal remoto sin abrir
el backend .NET al exterior.

No es una feature de negocio nueva: es la misma capacidad, ya especificada como CONFIRMED en
`specs/002-ticket-review-lifecycle`, disponible por un segundo canal (remoto, vía agente) además del
autoalojado (self-hosted, vía backend .NET) que ya la sirve hoy.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Guardar una revisión completa de ticket de forma remota (Priority: P1)

Un miembro adulto de la familia, conectado a `/<InstanceId>/` desde cualquier navegador (no solo en
la red local de casa), abre un ticket capturado por la IA, corrige/completa su cabecera, sus líneas
y el reparto del gasto entre miembros, y guarda la revisión. El ticket queda con exactamente lo que
envió, ni más ni menos.

**Why this priority**: es el flujo central de la aplicación (revisar lo que la IA extrajo de la
foto de un ticket) y la razón de ser original del portal remoto — sin esto, el acceso remoto solo
sirve para mirar, no para trabajar.

**Independent Test**: con el agente conectado, guardar una revisión completa de un ticket existente
desde el portal remoto y verificar que las líneas y repartos persistidos coinciden exactamente con
los enviados (mismo criterio que SC-001 de `specs/002-ticket-review-lifecycle`).

**Acceptance Scenarios**:

1. **Given** un ticket pendiente de revisión con líneas extraídas por IA, **When** un miembro adulto
   edita cabecera, líneas y repartos desde el portal remoto y guarda, **Then** el ticket queda
   persistido con exactamente esas líneas y repartos (sustitución completa, no fusión parcial).
2. **Given** un ticket inexistente, **When** se intenta guardar una revisión sobre su id, **Then** el
   sistema responde con un error "no encontrado" explícito.

---

### User Story 2 - Crear un gasto manual sin foto de forma remota (Priority: P1)

Un miembro adulto registra un gasto que no tiene ticket físico (p. ej. una transferencia) directamente
desde el portal remoto, sin pasar por la captura por IA.

**Why this priority**: junto con la US1, es una de las dos formas principales de dar de alta un
gasto; sin ella el portal remoto no cubre un uso diario habitual.

**Independent Test**: crear un gasto manual desde el portal remoto y verificar que nace con estado de
procesamiento "completado", estado de validación "pendiente" y método de entrada "manual", sin haber
invocado ningún proveedor de IA.

**Acceptance Scenarios**:

1. **Given** un miembro adulto autenticado remotamente, **When** crea un gasto manual con importe,
   fecha y reparto, **Then** el gasto se guarda sin imagen asociada y sin pasar por revisión de IA.

---

### User Story 3 - Cambiar el estado de validación de un ticket de forma remota (Priority: P2)

Un miembro autorizado marca un ticket como válido, inválido o necesita-revisión desde el portal
remoto.

**Why this priority**: cierra el ciclo de vida de cada ticket; es una operación frecuente pero más
ligera que la revisión completa, por eso va después de US1/US2.

**Independent Test**: cambiar el estado de un ticket existente a cada uno de los tres valores
permitidos desde el portal remoto y verificar que persiste; intentar volver a "pendiente" y verificar
que se rechaza explícitamente.

**Acceptance Scenarios**:

1. **Given** un ticket en estado "pendiente", **When** un miembro autorizado lo marca como "válido"
   desde el portal remoto, **Then** el estado persiste como "válido".
2. **Given** un ticket en cualquier estado, **When** se intenta volver a "pendiente" desde el portal
   remoto, **Then** el sistema rechaza la transición explícitamente.

---

### User Story 4 - Borrar un ticket y sus datos asociados de forma remota (Priority: P2)

Un miembro adulto borra un ticket completo (cabecera, líneas y ambos tipos de reparto) desde el
portal remoto.

**Why this priority**: operación de mantenimiento necesaria pero menos frecuente que crear/revisar;
debe ser segura (borrado en cascada completo, sin dejar huérfanos).

**Independent Test**: borrar un ticket con líneas y repartos desde el portal remoto y verificar que
no queda ningún dato asociado (líneas ni repartos) en el almacenamiento del agente.

**Acceptance Scenarios**:

1. **Given** un ticket con líneas y repartos, **When** un miembro adulto lo borra desde el portal
   remoto, **Then** el ticket, sus líneas y sus repartos desaparecen del almacenamiento del agente.
2. **Given** un ticket inexistente, **When** se intenta borrarlo, **Then** el sistema responde con un
   error "no encontrado" explícito.

---

### User Story 5 - Navegar y normalizar líneas de ticket de forma remota (Priority: P3)

Un miembro adulto navega entre tickets consecutivos con anterior/siguiente y, al revisar una línea,
el sistema la normaliza a un artículo genérico del catálogo (creándolo si no existe una equivalencia
previa), todo desde el portal remoto.

**Why this priority**: mejora de productividad sobre las historias anteriores, no bloquea el uso
básico del ciclo de vida del ticket.

**Independent Test**: desde el portal remoto, pedir el ticket "siguiente"/"anterior" a uno dado y
verificar la navegación; normalizar una línea con un texto sin equivalencia previa y verificar que
se crea la equivalencia (mismo comportamiento que FR-005 de `specs/002-ticket-review-lifecycle`).

**Acceptance Scenarios**:

1. **Given** una lista de tickets, **When** se pide el ticket siguiente al actual desde el portal
   remoto, **Then** se obtiene el ticket cronológicamente adyacente correcto.
2. **Given** una línea de ticket cuyo texto no tiene equivalencia registrada pero se aporta un nombre
   de artículo genérico válido, **When** se normaliza desde el portal remoto, **Then** se crea la
   equivalencia y la línea queda asociada al artículo genérico.

---

### Edge Cases

- Igual que en `specs/002-ticket-review-lifecycle` (FR-006): si el listado remoto de tickets recibe
  tanto un rango de fechas como un filtro de miembro, el rango de fechas gana y el filtro de miembro
  se ignora — mismo comportamiento que el canal self-hosted, para no sorprender a quien use ambos
  canales indistintamente.
- Un ticket sin imagen asociada: pedir su imagen a través del portal remoto responde con un "no
  encontrado" explícito, no con un error genérico (igual que hoy en self-hosted).
- Dos miembros de la misma instancia guardan una revisión del mismo ticket casi simultáneamente por
  canales distintos (uno remoto, otro self-hosted): gana la última escritura, sin bloqueo optimista
  (mismo comportamiento — o ausencia de él — que el sistema actual; no se introduce ninguno nuevo
  aquí).
- Un miembro sin sesión válida (token caducado o ausente) intenta cualquier operación de esta
  capacidad desde el portal remoto: se rechaza igual que cualquier otra operación de negocio ya
  portada (FR-024 de `specs/017-remote-local-agent`), sin excepciones por ser una operación de
  escritura.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST permitir guardar una revisión completa de ticket (cabecera,
  líneas y ambos tipos de reparto) que sustituye por completo lo existente, exactamente como
  `specs/002-ticket-review-lifecycle` FR-001.
- **FR-002**: El portal remoto MUST soportar los 4 estados de validación de un ticket (pendiente,
  válido, inválido, necesita-revisión) y MUST rechazar explícitamente cualquier intento de volver a
  "pendiente" desde una operación remota, exactamente como FR-002 de `specs/002`.
- **FR-003**: El portal remoto MUST permitir crear un gasto manual sin imagen, que nace con estado de
  procesamiento "completado", estado de validación "pendiente" y método de entrada "manual", sin
  invocar ningún proveedor de IA — exactamente como FR-003 de `specs/002`.
- **FR-004**: El portal remoto MUST borrar en cascada las líneas y ambos tipos de reparto de un
  ticket antes de borrar su cabecera al recibir una orden de borrado — exactamente como FR-004 de
  `specs/002`.
- **FR-005**: El portal remoto MUST normalizar el texto de una línea de ticket a un artículo genérico
  del catálogo, creando la equivalencia automáticamente si no existe pero se aporta un nombre de
  artículo genérico válido — exactamente como FR-005 de `specs/002`.
- **FR-006**: El listado remoto de tickets MUST aplicar como máximo un criterio de filtrado
  servidor-side a la vez (rango de fechas tiene prioridad sobre filtro de miembro) — exactamente
  como FR-006 de `specs/002`.
- **FR-007**: El portal remoto MUST permitir navegar al ticket anterior/siguiente respecto a uno
  dado, con el mismo criterio de orden que el canal self-hosted.
- **FR-008**: Toda operación de esta capacidad expuesta por el portal remoto MUST exigir una sesión
  válida del miembro (FR-024 de `specs/017-remote-local-agent`), sin excepciones para operaciones de
  lectura ni de escritura.
- **FR-009**: Cualquier operación sobre un ticket inexistente MUST responder con un error "no
  encontrado" explícito, nunca con un fallo genérico — mismo criterio que SC-002 de `specs/002`.
- **FR-010**: El canal self-hosted existente (backend .NET) MUST seguir funcionando sin cambios de
  comportamiento tras esta incorporación — cambio puramente aditivo (Principio VII de la
  constitución del proyecto).
- **FR-011**: El frontend ya existente MUST poder realizar las operaciones de esta capacidad a través
  del canal remoto cifrado (`secureChannel.ts`/`client.ts`) con la misma experiencia de usuario que
  ya ofrece hoy contra el backend .NET, sin necesitar una interfaz de usuario distinta.

### Key Entities *(include if feature involves data)*

- **Ticket**: cabecera de un gasto o ingreso (fecha, descripción, total, proveedor asociado, estado
  de procesamiento, estado de validación, método de entrada, ruta de imagen opcional).
- **Línea de ticket**: un renglón dentro de un ticket (texto original, artículo genérico normalizado,
  cantidad, importe).
- **Reparto de gasto (expense split)**: la porción de un ticket o de una línea asignada a cada
  miembro de la familia (dos variantes ya existentes: reparto por ticket y reparto por línea, ver
  `specs/003-expense-splits`).
- **Artículo genérico / equivalencia**: entrada del catálogo (`specs/004-product-catalog`) a la que
  se normaliza el texto libre de una línea de ticket.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un miembro adulto puede completar el ciclo de vida entero de un ticket (revisar,
  cambiar de estado, o borrar) desde el portal remoto sin recurrir en ningún momento al canal
  self-hosted.
- **SC-002**: Guardar una revisión de ticket desde el portal remoto deja el ticket con exactamente
  las líneas y repartos enviados, verificado en el 100% de los casos de prueba (mismo criterio que
  SC-001 de `specs/002-ticket-review-lifecycle`).
- **SC-003**: Ninguna operación de esta capacidad es alcanzable desde el portal remoto sin una sesión
  de miembro válida — verificado con al menos un intento denegado por operación de escritura.
- **SC-004**: El canal self-hosted pasa sus pruebas existentes sin modificación tras incorporar esta
  capacidad al agente (no regresión).
- **SC-005**: Dos instancias familiares con agentes remotos distintos y conectados simultáneamente no
  pueden ver ni modificar los tickets de la otra en ningún caso probado (mismo criterio de
  aislamiento que FR-013 de `specs/017-remote-local-agent`, ya verificado para el subconjunto de
  lectura en su Fase 6).

## Assumptions

- El almacenamiento (SQLite local del agente) ya contiene, o puede migrar para contener, el esquema
  necesario para líneas, repartos y catálogo de artículos genéricos — no solo la tabla mínima de
  tickets creada en `specs/017-remote-local-agent` T040 (`V2__tickets_minimal.sql`); esta feature
  añade las migraciones que falten siguiendo el patrón de `agent/src/storage/migrations.rs`.
- El modelo de repartos a portar es el ya vigente y CONFIRMED en `specs/003-expense-splits`, sin
  cambios de negocio — solo se hace accesible por el canal remoto.
- La autenticación/autorización por miembro (quién puede crear gasto manual, quién puede cambiar
  estados) sigue las mismas reglas ya vigentes en el canal self-hosted; el hueco de autorización
  conocido y documentado en `specs/006-rest-api-and-auth` (permisos de `Member` sin aplicación
  efectiva) no se agrava ni se corrige aquí — está fuera de alcance de esta spec.
- Telegram (`specs/014-telegram-bot`) como canal adicional para cambiar el estado de un ticket queda
  fuera de esta spec — se porta, si procede, en su propia ronda futura.
