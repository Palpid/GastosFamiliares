**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Arranque y datos semilla

**Feature Branch**: `016-seed-data-bootstrap`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Deja el sistema usable desde el primer arranque sin pasos manuales previos: usuario administrador, categorías base, catálogo de artículos base, y enriquecimiento idempotente de instalaciones ya existentes cuando se añaden campos nuevos.

## User Scenarios & Testing

1. El sistema arranca por primera vez sobre una base de datos vacía y queda listo para usarse (usuario admin, catálogo base).
2. El sistema arranca sobre una base de datos ya existente y no duplica ni sobrescribe datos ya presentes.
3. El sistema arranca sobre una base de datos migrada desde una versión anterior sin ciertos campos fiscales, y los completa sin duplicar artículos.

### Edge Cases

- Reinicio repetido de la aplicación: el proceso de semilla es idempotente, no crea duplicados en ningún reinicio posterior al primero.

## Functional Requirements

- **FR-001** (CONFIRMED): El usuario administrador se crea siempre si no existe, con la contraseña inicial configurada o un valor por defecto si no se ha configurado ninguna.
- **FR-002** (CONFIRMED): El resto de la semilla (miembros de ejemplo, categorías, proveedores, locales, artículos genéricos, equivalencias) solo se inserta si la tabla correspondiente está vacía — no se re-siembra sobre datos ya existentes.
- **FR-003** (CONFIRMED): El catálogo de artículos genéricos tiene un modo de enriquecimiento idempotente: si ya existen artículos por nombre pero les faltan campos fiscales, se completan esos campos sin duplicar el artículo ni tocar el resto de sus datos.

## Success Criteria

- **SC-001**: Tras el primer arranque, el sistema tiene un usuario administrador funcional sin ninguna acción manual previa.
- **SC-002**: Ningún reinicio posterior de la aplicación duplica datos de la semilla inicial.

## Dependencies

- `004-product-catalog` (catálogo sembrado).
- `005-providers-and-locations` (proveedores/locales sembrados).
- `012-member-management` (miembro administrador sembrado).

## Evidence

- `src/GastosFamiliares.Application/UseCases/SeedDataService.cs`.
- Tests: `SeedDataServiceTests.cs`, `SeedDataTests.cs`.
- Decisiones: `Docs/DecisionesArquitectura.md` D013, D032.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F16, RF16.1–RF16.3).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
