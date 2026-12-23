# Feature Specification: Gestión de miembros a través del agente remoto

**Feature Branch**: `019-agent-member-management`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Segunda ronda de port de capacidades de negocio al agente remoto (`specs/017-remote-local-agent`
FR-023), tras `specs/018-agent-ticket-lifecycle`. Porta `specs/012-member-management` completo:
alta/edición/borrado de miembros, cambio de contraseña con la regla FR-002, y la consulta por
`TelegramId` que hoy solo usa el login interno del agente.

## Contexto y alcance

El agente ya tiene una tabla `members` mínima (`V1__initial_schema.sql`, spec 017 T008:
`id`/`username`/`password_hash`/`role`/`is_active`) usada solo por el login. Esta spec la extiende
con los campos que `specs/012-member-management` expone (`name`, `type`, `telegram_id`,
`permissions`, `monthly_income`) y añade el CRUD completo por el canal remoto, reutilizando el
mismo patrón de `specs/018-agent-ticket-lifecycle` (puerto de dominio + despacho por ruta +
`require_session`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Dar de alta un miembro de forma remota (Priority: P1)

Un administrador crea un miembro nuevo desde el portal remoto, con o sin credenciales de acceso.

**Why this priority**: sin poder dar de alta miembros, ninguna otra capacidad que dependa de un
`memberId` real (repartos de tickets, futuras capacidades) es utilizable de forma autosuficiente
desde el portal remoto.

**Independent Test**: crear un miembro sin usuario/contraseña (participa en repartos, sin acceso al
backoffice) y otro con usuario/contraseña, y verificar que solo el segundo puede autenticarse.

**Acceptance Scenarios**:

1. **Given** un administrador autenticado, **When** crea un miembro sin `username`/`password`,
   **Then** el miembro se guarda sin credenciales y no puede iniciar sesión.
2. **Given** un administrador autenticado, **When** crea un miembro con `username` y `password`
   juntos, **Then** el miembro queda con rol `User` y puede autenticarse con esas credenciales.

---

### User Story 2 - Editar y cambiar la contraseña de un miembro (Priority: P1)

Un administrador actualiza los datos de un miembro existente y, por separado, le cambia la
contraseña.

**Why this priority**: mantenimiento habitual (corregir el ingreso mensual, activar/desactivar,
resetear una contraseña olvidada).

**Independent Test**: editar un miembro existente y verificar los campos actualizados; cambiar la
contraseña de un miembro sin `username` y verificar que se rechaza explícitamente (FR-002).

**Acceptance Scenarios**:

1. **Given** un miembro existente, **When** un administrador actualiza su nombre/ingreso
   mensual/estado, **Then** los cambios persisten.
2. **Given** un miembro sin `username`, **When** se intenta cambiarle la contraseña, **Then** la
   operación se rechaza explícitamente.
3. **Given** un miembro con `username`, **When** se le cambia la contraseña, **Then** puede
   autenticarse con la nueva contraseña inmediatamente.

---

### User Story 3 - Listar y borrar miembros de forma remota (Priority: P2)

Un administrador consulta el listado completo de miembros y borra uno que ya no participa en la
familia.

**Why this priority**: operación de mantenimiento menos frecuente que alta/edición.

**Independent Test**: listar miembros y verificar que incluye los recién creados; borrar uno y
verificar que ya no aparece en el listado ni puede autenticarse.

**Acceptance Scenarios**:

1. **Given** varios miembros existentes, **When** se listan desde el portal remoto, **Then** se
   devuelven todos con sus campos completos.
2. **Given** un miembro existente, **When** se borra, **Then** deja de aparecer en el listado y sus
   credenciales (si tenía) dejan de servir para autenticarse.

---

### Edge Cases

- Crear un miembro con solo `username` o solo `password` (no ambos): igual que FR-001 de
  `specs/012`, no obtiene credenciales de acceso (se ignora el campo suelto), consistente con el
  comportamiento ya vigente en self-hosted.
- Borrar el miembro cuyo `id` usa una sesión activa: fuera de alcance de esta spec (mismo
  comportamiento — o ausencia de comprobación — que el sistema actual; no se introduce aquí).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST permitir crear un miembro sin credenciales de acceso, que solo
  obtiene `username`/`password_hash`/rol si se informan usuario y contraseña juntos — exactamente
  como FR-001 de `specs/012`.
- **FR-002**: El portal remoto MUST rechazar explícitamente el cambio de contraseña de un miembro
  sin `username` asignado — exactamente como FR-002 de `specs/012`.
- **FR-003**: El portal remoto MUST permitir listar, consultar por id, actualizar y borrar
  miembros, con los mismos campos que expone `specs/012` (`name`, `type`, `telegramId`, `isActive`,
  `permissions`, `monthlyIncome`, `username`, `role`).
- **FR-004**: Toda operación de esta capacidad MUST exigir una sesión válida (FR-024 de
  `specs/017-remote-local-agent`), sin excepciones.
- **FR-005**: Cualquier operación sobre un miembro inexistente MUST responder con un error "no
  encontrado" explícito.
- **FR-006**: El canal self-hosted existente MUST seguir funcionando sin cambios de comportamiento
  (cambio puramente aditivo, Principio VII).
- **FR-007**: El login local del agente (`agent/src/auth/login.rs`, ya implementado) MUST seguir
  funcionando sin cambios tras extender el esquema de `members` — solo se le añaden columnas, no se
  modifican las existentes.

### Key Entities

- **Member**: nombre, tipo (`Adult`/`Child`, sin efecto funcional — FR-004 de `specs/012`,
  CONTRADICTED, se preserva tal cual, no se corrige aquí), identificador de Telegram opcional,
  estado activo, permisos (texto libre sin efecto funcional, mismo hueco ya documentado), ingreso
  mensual, credenciales de acceso opcionales (usuario/hash de contraseña/rol).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un miembro sin usuario/contraseña puede crearse y usarse en operaciones que
  referencian `memberId` (p. ej. repartos de tickets) sin poder autenticarse en el backoffice
  remoto — mismo criterio que SC-001 de `specs/012`.
- **SC-002**: El 100% de los intentos de cambiar la contraseña de un miembro sin `username` se
  rechazan explícitamente.
- **SC-003**: El canal self-hosted pasa sus pruebas existentes sin modificación tras esta
  incorporación.

## Assumptions

- FR-004 de `specs/012` (tipo/permisos sin efecto funcional) es un hueco ya conocido y documentado;
  esta spec lo preserva tal cual, no lo corrige ni lo agrava.
- No se introduce aquí ninguna comprobación de integridad referencial al borrar un miembro con
  repartos/tickets asociados — mismo comportamiento que el sistema actual.
