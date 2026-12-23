# Feature Specification: Informes y exportación CSV a través del agente remoto

**Feature Branch**: `026-agent-reports`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Novena ronda de port de capacidades de negocio al agente remoto. Porta
`specs/011-reports-and-export` completo: 5 tipos de informe (aportación vs. gasto, evolución
temporal, top productos, top categorías, consumo por artículo) y su exportación a CSV.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Consultar un informe (Priority: P1)

Un miembro consulta uno de los 5 tipos de informe para un rango de fechas desde el portal remoto.

**Why this priority**: sin poder consultar el informe no hay nada que exportar.

**Independent Test**: con datos ya creados en rondas anteriores, consultar cada uno de los 5 tipos
y verificar que `chartData`/`tableData` son coherentes entre sí.

**Acceptance Scenarios**:

1. **Given** ningún rango especificado, **When** se consulta un informe, **Then** el rango por
   defecto es del día 1 del mes actual a hoy (FR-002).
2. **Given** tickets validados con repartos, **When** se consulta "aportación vs. gasto", **Then**
   cada miembro activo aparece con su aportación, gasto y balance.
3. **Given** un `articleId` concreto, **When** se consulta "consumo por artículo" con ese filtro,
   **Then** solo se agrega el consumo de ese artículo genérico.

---

### User Story 2 - Exportar a CSV (Priority: P2)

Un miembro exporta el informe actual a un CSV compatible con Excel.

**Why this priority**: complementa la consulta interactiva; menos frecuente que mirar el informe en
pantalla.

**Independent Test**: exportar un informe con datos y verificar que el CSV tiene marcador UTF-8,
cabecera y filas coherentes con `tableData`; exportar uno sin datos y verificar que el CSV es
válido pero vacío (sin fallar).

**Acceptance Scenarios**:

1. **Given** un informe con datos, **When** se exporta, **Then** el CSV incluye el marcador de
   codificación UTF-8 y escapa correctamente comas/comillas/saltos de línea (FR-003).
2. **Given** un informe sin datos en el periodo, **When** se exporta, **Then** se obtiene un CSV
   válido (solo el marcador de codificación), no un error (FR-004).

### Edge Cases

- Mismo edge case ya CONFIRMED de `specs/011`: informe sin datos exporta CSV válido pero vacío.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST ofrecer los 5 tipos de informe (aportación vs. gasto, evolución
  temporal agrupable, top productos, top categorías, consumo por artículo filtrable) — exactamente
  como FR-001 de `specs/011`.
- **FR-002**: El rango de fechas por defecto, si no se especifica, MUST ir del día 1 del mes actual
  a hoy — exactamente como FR-002 de `specs/011`.
- **FR-003**: La exportación CSV MUST incluir el marcador de codificación UTF-8 y escapar
  correctamente campos con comas, comillas o saltos de línea — exactamente como FR-003 de
  `specs/011`.
- **FR-004**: Un informe sin datos MUST exportar un CSV válido pero vacío, nunca fallar —
  exactamente como FR-004 de `specs/011`.
- **FR-005**: Toda operación MUST exigir sesión válida.
- **FR-006**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

Ninguna nueva — agrega sobre las mismas tablas que `specs/025-agent-dashboard`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Cada uno de los 5 tipos de informe produce una respuesta de gráfico/tabla y una
  exportación CSV coherentes entre sí.
- **SC-002**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- El CSV viaja como un campo de texto dentro del JSON cifrado (no como fichero binario descargable
  aparte) — mismo criterio de transporte que la imagen de ticket (`specs/018` R3): el canal del
  agente es JSON de extremo a extremo, no HTTP con cuerpos binarios sueltos.
