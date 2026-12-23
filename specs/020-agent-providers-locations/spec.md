# Feature Specification: Proveedores y ubicaciones a través del agente remoto

**Feature Branch**: `020-agent-providers-locations`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Tercera ronda de port de capacidades de negocio al agente remoto, tras
`specs/018-agent-ticket-lifecycle` y `specs/019-agent-member-management`. Porta el CRUD de
`specs/005-providers-and-locations` (proveedores, ubicaciones, catálogo abierto de tipos) — el
alta automática de proveedor desde un ticket (FR-003/FR-004 de `specs/005`) depende de campos
detectados por IA (`specs/001-ticket-capture-vision`, no portado aún) y queda fuera de esta ronda,
ver Assumptions.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mantener el catálogo de proveedores y ubicaciones (Priority: P1)

Un miembro adulto crea, edita y consulta proveedores y sus ubicaciones desde el portal remoto, con
el tipo de establecimiento como catálogo abierto (texto libre que se resuelve o se añade solo).

**Why this priority**: proveedor/ubicación ya son campos que `specs/018` deja como
`providerId`/`locationId` opcionales en un ticket — sin poder gestionarlos, esos campos nunca
tienen un valor real disponible desde el portal remoto.

**Independent Test**: crear un proveedor con un tipo nuevo (no existente en el catálogo) y verificar
que se añade; crear otro con el mismo tipo en distinta capitalización y verificar que reutiliza la
entrada existente (misma grafía canónica).

**Acceptance Scenarios**:

1. **Given** un tipo de establecimiento que no existe en el catálogo, **When** se crea un proveedor
   con ese tipo, **Then** el tipo se añade al catálogo y el proveedor queda con él.
2. **Given** un tipo ya existente ("Supermercado"), **When** se crea un proveedor con una grafía
   distinta ("supermercado"), **Then** se reutiliza la entrada existente, sin duplicar el catálogo.
3. **Given** un proveedor existente, **When** se crea una ubicación asociada, **Then** la ubicación
   queda vinculada a ese proveedor con sus datos de contacto/fiscales.

---

### User Story 2 - Impedir borrar un proveedor con dependientes (Priority: P2)

Un miembro adulto intenta borrar un proveedor que tiene ubicaciones o tickets asociados y recibe un
rechazo explícito, en vez de un error genérico.

**Why this priority**: protege la integridad de datos ya creados por US1; menos frecuente que
crear/editar.

**Independent Test**: crear un proveedor con una ubicación asociada, intentar borrarlo y verificar
el rechazo explícito con el conteo de dependientes; borrar la ubicación y confirmar que entonces sí
se puede borrar el proveedor.

**Acceptance Scenarios**:

1. **Given** un proveedor con al menos una ubicación o ticket asociado, **When** se intenta borrar,
   **Then** se rechaza explícitamente indicando cuántas ubicaciones/tickets tiene.
2. **Given** un proveedor sin ubicaciones ni tickets asociados, **When** se borra, **Then** se
   elimina correctamente.

### Edge Cases

- Tipo de establecimiento vacío/nulo al crear o editar un proveedor: se guarda sin tipo, sin
  bloquear la operación (mismo comportamiento que `specs/005`).
- Borrar una ubicación no comprueba dependientes (mismo comportamiento — o ausencia de
  comprobación — que el sistema self-hosted hoy; no se introduce aquí).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST resolver el tipo de establecimiento como catálogo abierto:
  coincidencia insensible a mayúsculas contra el catálogo existente, o alta automática de una
  entrada nueva si no hay coincidencia — exactamente como FR-001 de `specs/005`.
- **FR-002**: El portal remoto MUST rechazar el borrado de un proveedor con ubicaciones o tickets
  asociados, con un mensaje que indique cuántos tiene — exactamente como FR-002 de `specs/005`.
- **FR-003**: El portal remoto MUST permitir listar, consultar, crear y editar proveedores y
  ubicaciones, con los mismos campos que `specs/005` (proveedor: nombre, tipo, alias, activo;
  ubicación: proveedor, nombre, dirección, ciudad, código postal, NIF, teléfono, email, web, tipo,
  activo).
- **FR-004**: Toda operación MUST exigir sesión válida (FR-024 de `specs/017-remote-local-agent`).
- **FR-005**: Cualquier operación sobre un proveedor/ubicación inexistente MUST responder "no
  encontrado" explícito.
- **FR-006**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

- **Provider**: nombre, tipo (catálogo abierto), alias, estado activo.
- **Location**: proveedor al que pertenece, nombre, dirección/ciudad/código postal, NIF, contacto
  (teléfono/email/web), tipo, estado activo.
- **ProviderType**: entrada del catálogo abierto de tipos (nombre único, insensible a mayúsculas).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Ninguna creación de proveedor duplica una entrada del catálogo de tipos por
  coincidencia insensible a mayúsculas.
- **SC-002**: El 100% de los intentos de borrar un proveedor con dependientes se rechazan con un
  mensaje explícito, nunca con un error genérico.
- **SC-003**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- FR-003/FR-004 de `specs/005` (alta automática de proveedor+ubicación desde un ticket con datos
  detectados por IA, disparada desde Telegram) dependen de `specs/001-ticket-capture-vision`
  (campos `DetectedProviderType`/`DetectedAddress`/etc. en el ticket) y de
  `specs/014-telegram-bot`, ninguna portada aún — quedan fuera de esta ronda, para cuando esas
  capacidades estén disponibles en el agente.
- El borrado de `Location` no comprueba dependientes en el sistema actual; esta ronda no introduce
  esa comprobación (no es una regresión, es preservar el comportamiento existente).
