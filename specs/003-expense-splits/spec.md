**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Repartos de gasto y aportación (splits)

**Feature Branch**: `003-expense-splits`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Cada ticket se puede repartir entre los miembros de la familia de dos formas independientes: quién debe pagar (reparto de gasto) y quién puso el dinero (reparto de aportación). Ambos se validan aritméticamente antes de guardarse.

## User Scenarios & Testing

1. Un miembro adulto define manualmente porcentajes/importes de reparto de gasto y de aportación al revisar un ticket.
2. El sistema genera automáticamente un reparto igualitario al confirmar un movimiento bancario importado (`007-bank-statement-import`).
3. Un usuario redistribuye equitativamente los repartos desde un control de UI dedicado.

### Edge Cases

- Ticket con total 0: la tolerancia de importe se reduce a su valor absoluto mínimo.
- Un solo miembro en el reparto: 100%/total exacto, sin necesidad de redondeo.

## Functional Requirements

- **FR-001** (CONFIRMED): Los porcentajes de un tipo de reparto (gasto o aportación) deben sumar 100% con una tolerancia de ±0.01; si no, se rechaza el guardado con el detalle de la suma real.
- **FR-002** (CONFIRMED): Los importes de un tipo de reparto deben sumar el total del ticket, con una tolerancia relativa al total; si no, se rechaza el guardado.
- **FR-003** (CONFIRMED): Ambas validaciones son independientes por tipo (gasto vs. aportación) y solo se ejecutan si la lista correspondiente no está vacía — un ticket puede guardarse sin ningún reparto de un tipo.
- **FR-004** (CONFIRMED): El reparto igualitario automático (usado al confirmar movimientos bancarios) reparte a partes iguales entre los miembros de la cuenta, y el último miembro de la lista absorbe el resto de redondeo para que la suma cuadre exacto.
- **FR-005** (INFERRED): El frontend ofrece redistribución equitativa manual vía un control reutilizable, independiente del flujo de importación bancaria.

## Success Criteria

- **SC-001**: Cualquier combinación de repartos que sume 100%±0.01 y el total del ticket dentro de tolerancia se acepta.
- **SC-002**: Cualquier combinación que no cuadre se rechaza con un mensaje que explica la suma real frente a la esperada.

## Dependencies

- `002-ticket-review-lifecycle` (los repartos se guardan como parte de la revisión del ticket).
- `007-bank-statement-import` (usa el reparto igualitario automático).
- `012-member-management` (los repartos referencian miembros).

## Evidence

- `src/GastosFamiliares.Application/UseCases/TicketReviewUseCases.cs` (`ValidateSplitPercentages`, `ValidateSplitAmounts`).
- `src/GastosFamiliares.Application/UseCases/BankStatementImportReviewUseCases.cs` (`BuildEqualSplits`).
- Test: `tests/GastosFamiliares.Domain.Tests/Entities/SplitTests.cs`.
- Documentación de producto: `Docs/PRD_GestionGastosFamiliares_v1.0.md` §5.5; `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §2.5, §3.3.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F3, RF3.1–RF3.5); mapeo de errores confirmado en la auditoría (`Docs/AuditoriaEspecificacionesFuncionales.md` §1.5): una validación fallida produce HTTP 400.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
