**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Catálogo de clasificación de productos

**Feature Branch**: `004-product-catalog`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Mantiene un catálogo de "artículos genéricos" (con código, IVA, categoría, palabras clave) y las equivalencias texto-específico → artículo-genérico que permiten a la IA y al usuario clasificar cada línea de ticket de forma consistente a lo largo del tiempo.

## User Scenarios & Testing

1. Un miembro adulto crea/edita un artículo genérico en el catálogo desde el backoffice.
2. La IA de visión consume el catálogo activo para clasificar líneas de ticket (`001-ticket-capture-vision`).
3. El sistema aprende automáticamente una nueva equivalencia texto-específico → artículo-genérico cuando el usuario normaliza una línea manualmente.

### Edge Cases

- Equivalencia "huérfana": si el artículo genérico referenciado se borra tras crear la equivalencia, la normalización devuelve "sin match" en vez de fallar, y se registra un aviso.

## Functional Requirements

- **FR-001** (CONFIRMED): El nombre de un artículo genérico es único; crear uno duplicado se rechaza con un mensaje explícito.
- **FR-002** (CONFIRMED): El origen de un artículo genérico por defecto es "Manual" si no se especifica o no es reconocido; el origen "Predefinido" se reserva para el catálogo semilla (`016-seed-data-bootstrap`).
- **FR-003** (CONFIRMED): Solo los artículos activos se envían a la IA como catálogo de clasificación.
- **FR-004** (CONFIRMED): Cada equivalencia mapea un texto específico exacto a un único artículo genérico.
- **FR-005** (CONFIRMED): Las categorías son una lista plana con nombre y estado activo, sin jerarquía.

## Success Criteria

- **SC-001**: El catálogo enviado a la IA excluye siempre artículos inactivos y sin código.
- **SC-002**: Ninguna operación de normalización sobre una equivalencia huérfana produce un error — degrada a "sin match".

## Dependencies

- `001-ticket-capture-vision` (consumidor del catálogo para clasificación automática).
- `002-ticket-review-lifecycle` (normalización manual).
- `016-seed-data-bootstrap` (semilla inicial del catálogo).

## Evidence

- `src/GastosFamiliares.Application/UseCases/GenericArticleUseCases.cs`, `ArticleEquivalenceUseCases.cs`, `CategoryUseCases.cs`.
- Migración: `V3__Fiscal_classification.sql`.
- Tests: `GenericArticleTests.cs`, `ArticleEquivalenceTests.cs`, `CategoryTests.cs` y sus repositorios.
- Documentación de producto: `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §3.4–3.5.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F4, RF4.1–RF4.5); mapeo de errores confirmado en la auditoría: nombre duplicado → HTTP 409.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
