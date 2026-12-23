# Feature Specification: Dashboard analítico a través del agente remoto

**Feature Branch**: `025-agent-dashboard`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Octava ronda de port de capacidades de negocio al agente remoto. Porta
`specs/010-dashboard` completo: resumen agregado de gasto total, tendencia, desglose por categoría
y por miembro, y rankings de productos/proveedores, todo en una sola respuesta de solo lectura
sobre datos ya existentes (tickets, líneas, repartos, catálogo, proveedores — todos portados en
rondas anteriores).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Consultar el resumen del periodo (Priority: P1)

Un miembro con acceso consulta el resumen agregado del dashboard para un rango de fechas desde el
portal remoto.

**Why this priority**: única historia de esta capacidad — es una consulta agregada, no hay CRUD.

**Independent Test**: con tickets, líneas y repartos ya creados en rondas anteriores, consultar el
resumen para el rango que los cubre y verificar que los totales agregados son correctos.

**Acceptance Scenarios**:

1. **Given** tickets validados en el rango de fechas, **When** se consulta el resumen, **Then** se
   devuelve en una sola respuesta: gasto total, pendientes, comparación con el periodo anterior,
   desglose por categoría, desglose por miembro, top 10 productos, top 10 proveedores y evolución
   temporal (FR-001).
2. **Given** un rango de fechas sin ningún dato, **When** se consulta, **Then** se devuelve un
   resumen vacío válido (todo en cero/listas vacías), nunca un error (SC-001).
3. **Given** un periodo anterior con total cero o sin datos, **When** se consulta el resumen,
   **Then** el porcentaje de cambio queda vacío (`null`), no forzado a 0% ni a infinito (FR-002).

### Edge Cases

- Mismos edge cases ya CONFIRMED de `specs/010`: sin total del periodo anterior disponible o igual
  a cero, el porcentaje de variación queda vacío.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST agregar en una sola respuesta: gasto total, nº de pendientes,
  comparación frente al periodo anterior, desglose por categoría, desglose por miembro (aportación/
  gasto/balance), top 10 productos, top 10 proveedores y evolución temporal — exactamente como
  FR-001 de `specs/010`.
- **FR-002**: El porcentaje de cambio frente al periodo anterior MUST calcularse solo si existe un
  total anterior distinto de cero — exactamente como FR-002 de `specs/010`.
- **FR-003**: El balance por miembro MUST calcularse como aportación menos gasto — exactamente
  como FR-003 de `specs/010`.
- **FR-004**: La operación MUST exigir sesión válida (FR-024 de `specs/017-remote-local-agent`).
- **FR-005**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

- Ninguna nueva — agrega sobre `tickets`, `ticket_lines`, `expense_splits`, `contribution_splits`,
  `generic_articles`, `categories`, `providers`, `members`, todos ya existentes.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un periodo sin ningún dato se representa como un estado vacío válido, nunca como un
  error.
- **SC-002**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- Ninguna — capacidad de solo lectura sin dependencias externas pendientes.
