**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Dashboard analítico

**Feature Branch**: `010-dashboard`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Da una vista resumen del estado financiero familiar en un periodo determinado, agregando gasto total, tendencia, desglose por categoría y por miembro, y rankings de productos/proveedores en una sola respuesta.

## User Scenarios & Testing

1. Un miembro con acceso al backoffice consulta el resumen del dashboard para un rango de fechas.
2. El dashboard muestra un estado vacío (sin error) cuando no hay datos en el periodo seleccionado.

### Edge Cases

- Sin total del periodo anterior disponible o igual a cero: el porcentaje de variación queda vacío en vez de forzarse a 0% o a infinito.

## Functional Requirements

- **FR-001** (CONFIRMED): El resumen del dashboard agrega en una sola respuesta: gasto total, pendientes, comparación frente al periodo anterior, desglose por categoría, desglose por miembro (aportación/gasto/balance), top 10 productos, top 10 proveedores y evolución temporal.
- **FR-002** (CONFIRMED): El porcentaje de cambio frente al periodo anterior solo se calcula si existe un total anterior distinto de cero.
- **FR-003** (CONFIRMED): El balance por miembro se calcula como aportación menos gasto (positivo = puso más de lo que gastó).
- **FR-004** (INFERRED): La composición y disposición de widgets del dashboard es responsabilidad del frontend; el backend sirve todos los datos agregados en una única respuesta.

## Success Criteria

- **SC-001**: Un periodo sin ningún dato se representa como un estado vacío válido, nunca como un error.

## Dependencies

- `002-ticket-review-lifecycle` (tickets como fuente de datos).
- `003-expense-splits` (repartos para el desglose por miembro).

## Evidence

- `src/GastosFamiliares.Application/UseCases/DashboardUseCases.cs`.
- `src/GastosFamiliares.WebApi/Controllers/DashboardController.cs`.
- Tests: `DashboardControllerTests.cs`, `DashboardRepositoryTests.cs`.
- Documentación de producto: `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §3.1.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F10, RF10.1–RF10.4).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
