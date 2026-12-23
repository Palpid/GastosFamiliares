# Feature Specification: Arranque y datos semilla del agente remoto

**Feature Branch**: `027-agent-seed-data`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Décima ronda de port de capacidades de negocio al agente remoto. Porta
`specs/016-seed-data-bootstrap`. El usuario administrador ya se siembra desde
`specs/017-remote-local-agent` (T008/T016, `storage::seed_admin_if_empty`) — esta ronda completa
sus campos (nombre, Telegram, permisos, ingreso) y añade el resto de la semilla: miembros de
ejemplo, categorías, proveedores, locales, artículos genéricos (con enriquecimiento idempotente) y
equivalencias.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Primer arranque queda listo para usarse (Priority: P1)

El agente arranca por primera vez sobre una base de datos vacía y queda con usuario administrador,
categorías y catálogo base sin ningún paso manual.

**Why this priority**: es la condición de partida de todo lo demás — sin ella, cada instalación
nueva del agente exigiría configuración manual antes de ser usable.

**Independent Test**: arrancar el agente sobre una base de datos vacía y verificar que quedan
sembrados el admin y las 10 categorías base.

**Acceptance Scenarios**:

1. **Given** una base de datos vacía, **When** el agente arranca, **Then** existe un usuario
   administrador funcional (FR-001/SC-001) y el resto de tablas de semilla (categorías,
   proveedores, locales, artículos genéricos, equivalencias) quedan pobladas si estaban vacías
   (FR-002).
2. **Given** un arranque posterior sobre una base de datos ya sembrada, **When** el agente arranca
   de nuevo, **Then** ningún dato de la semilla se duplica (SC-002).

---

### User Story 2 - Enriquecimiento idempotente del catálogo (Priority: P2)

Una base de datos con artículos genéricos ya creados por nombre, pero sin ciertos campos fiscales,
los completa sin duplicar el artículo.

**Why this priority**: cubre la migración de instalaciones existentes cuando se añaden campos
nuevos al catálogo — menos frecuente que el primer arranque.

**Independent Test**: crear un artículo genérico con el nombre de uno de la semilla pero sin
código/IVA/palabras clave, arrancar el proceso de semilla, y verificar que se completan esos campos
sin crear un artículo duplicado ni tocar el resto de sus datos.

**Acceptance Scenarios**:

1. **Given** un artículo genérico existente por nombre sin código/IVA/palabras clave, **When** se
   ejecuta la semilla, **Then** esos campos se completan con los valores de la semilla, sin
   duplicar el artículo (FR-003).
2. **Given** un artículo genérico existente con esos campos ya informados, **When** se ejecuta la
   semilla, **Then** no se modifica nada.

### Edge Cases

- Reinicio repetido: idempotente en todas las tablas, ningún reinicio posterior al primero crea
  duplicados (edge case ya CONFIRMED de `specs/016`).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El usuario administrador MUST sembrarse siempre que no exista, con la contraseña
  inicial configurada o un valor por defecto — ya implementado desde
  `specs/017-remote-local-agent`; esta ronda completa sus campos (nombre, Telegram, permisos,
  ingreso mensual) para que coincidan con FR-001 de `specs/016`.
- **FR-002**: El resto de la semilla (miembros de ejemplo, categorías, proveedores, locales,
  artículos genéricos, equivalencias) MUST insertarse solo si la tabla correspondiente está vacía
  — exactamente como FR-002 de `specs/016`.
- **FR-003**: El catálogo de artículos genéricos MUST enriquecerse de forma idempotente: si ya
  existen artículos por nombre pero les faltan campos fiscales, se completan esos campos sin
  duplicar el artículo ni tocar el resto de sus datos — exactamente como FR-003 de `specs/016`.

### Key Entities

Ninguna nueva — puebla `members`, `categories`, `providers`, `locations`, `generic_articles`,
`article_equivalences`, todas ya existentes.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Tras el primer arranque, el agente tiene un usuario administrador funcional sin
  ninguna acción manual previa.
- **SC-002**: Ningún reinicio posterior del agente duplica datos de la semilla inicial.

## Assumptions

- **Hallazgo, no corregido aquí**: en el sistema .NET, `SeedMembersAsync` (miembros de ejemplo:
  Pareja, Hijo1, Hijo2) comprueba si la tabla `Members` está vacía, pero se ejecuta **después** de
  `SeedAdminMemberAsync` en el mismo arranque — por lo que, en una base de datos realmente vacía, la
  tabla ya tiene una fila (el admin) en el momento en que `SeedMembersAsync` se ejecuta, y su
  comprobación de "vacío" nunca es cierta. En la práctica, los miembros de ejemplo nunca se siembran
  en el sistema .NET en producción (confirmado: la prueba unitaria que lo ejerce mockea
  `GetAllAsync()` para devolver una lista vacía de forma incondicional, sin reflejar que el
  repositorio real ya tendría el admin insertado). Esta ronda replica la misma comprobación
  ("vacío") en el mismo orden, preservando el mismo comportamiento observado — no se "arregla" el
  hueco aquí, igual que el hueco de autorización de `specs/006` no se agravó ni se ocultó en rondas
  anteriores.
