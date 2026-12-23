**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Informes y exportación CSV

**Feature Branch**: `011-reports-and-export`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Ofrece cinco tipos de informe analítico, cada uno con gráfico y tabla, exportables a CSV compatible con Excel.

## User Scenarios & Testing

1. Un miembro consulta un informe (aportación vs. gasto, evolución temporal, top productos, top categorías, consumo por artículo) para un rango de fechas.
2. Un miembro exporta el informe actual a CSV.

### Edge Cases

- Informe sin datos en el periodo: la exportación CSV devuelve un fichero válido (solo con el marcador de codificación) en vez de un error o cabeceras vacías.

## Functional Requirements

- **FR-001** (CONFIRMED): Existen 5 tipos de informe: aportación vs. gasto, evolución temporal (agrupable), top productos, top categorías, y consumo por artículo (filtrable por artículo concreto).
- **FR-002** (CONFIRMED): El rango de fechas por defecto, si no se especifica, va desde el día 1 del mes actual hasta hoy.
- **FR-003** (CONFIRMED): La exportación CSV incluye el marcador de codificación UTF-8 para compatibilidad con Excel, y escapa correctamente campos con comas, comillas o saltos de línea.
- **FR-004** (CONFIRMED): Un informe sin datos exporta un CSV válido pero vacío, en vez de fallar.

## Success Criteria

- **SC-001**: Cada uno de los 5 tipos de informe produce tanto una respuesta para gráfico/tabla como una exportación CSV coherente entre sí.

## Dependencies

- `002-ticket-review-lifecycle` / `003-expense-splits` (fuente de datos de los informes).

## Evidence

- `src/GastosFamiliares.Application/UseCases/ReportUseCases.cs`.
- `src/GastosFamiliares.WebApi/Controllers/ReportsController.cs`.
- Test: `ReportsControllerTests.cs`.
- Documentación de producto: `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §3.7.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F11, RF11.1–RF11.4).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
