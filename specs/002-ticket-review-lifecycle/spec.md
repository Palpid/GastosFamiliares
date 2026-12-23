**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Revisión, edición y ciclo de vida de tickets

**Feature Branch**: `002-ticket-review-lifecycle`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Permite corregir/completar lo que la IA extrajo de un ticket, introducir un gasto 100% manual sin foto, y llevar cada ticket por sus estados de validación (pendiente/válido/inválido/necesita revisión) tanto desde el backoffice como desde Telegram.

## User Scenarios & Testing

1. Un miembro adulto guarda una revisión completa de un ticket desde el backoffice (cabecera, líneas, repartos).
2. Un miembro adulto crea un gasto manual sin foto asociada.
3. Un miembro autorizado valida/rechaza/marca-para-revisar un ticket desde Telegram con un tap.
4. Un miembro adulto borra un ticket junto con todos sus datos asociados.
5. Un miembro adulto navega entre tickets con los botones anterior/siguiente.
6. El sistema normaliza un texto de línea de ticket a un artículo genérico, aprendiendo la equivalencia si no existía.

### Edge Cases

- Filtro combinado fecha+miembro en el listado: el filtro de miembro se ignora si también hay rango de fechas (ver FR-006) — comportamiento no documentado explícitamente en PRD/UX Specs, potencial sorpresa para quien no conozca el código.
- Ticket sin imagen asociada (`ImagePath` nulo): al pedir la imagen se devuelve 404 explícito con mensaje, no un error genérico.

## Functional Requirements

- **FR-001** (CONFIRMED): Guardar una revisión sustituye por completo cabecera, líneas y ambos tipos de reparto del ticket (borra todo lo existente y vuelve a insertar) — no hace un merge parcial.
- **FR-002** (CONFIRMED): El estado de validación tiene 4 valores (`Pending`, `Valid`, `Invalid`, `NeedsReview`); las transiciones válidas desde la API son a `Valid`/`Invalid`/`NeedsReview`; intentar volver a `Pending` se rechaza explícitamente.
- **FR-003** (CONFIRMED): Un gasto manual siempre nace con estado de procesamiento `Completed`, estado de validación `Pending` y método de entrada `Manual`, sin pasar por IA.
- **FR-004** (CONFIRMED): Borrar un ticket borra en cascada sus líneas y ambos tipos de reparto antes de borrar la cabecera, gestionado explícitamente por la aplicación (no delegado a la base de datos).
- **FR-005** (CONFIRMED): La normalización de una línea busca una equivalencia por texto específico; si no existe pero se aporta un nombre de artículo genérico válido, la crea automáticamente (aprendizaje incremental del catálogo, ver `004-product-catalog`).
- **FR-006** (CONFIRMED): El filtrado server-side del listado de tickets solo soporta un criterio a la vez: si se especifica rango de fechas, se usa ese (ignorando el filtro de miembro aunque también venga informado); si no, y hay filtro de miembro, se usa ese; en cualquier otro caso se devuelven todos los tickets.
- **FR-007** (INFERRED): El resto de filtros visibles en el backoffice (proveedor, categoría, estado, búsqueda de texto, paginación) se aplican en el frontend sobre el resultado ya traído del backend, no en el servidor.
- **FR-008** (CONFIRMED): La descarga de la imagen de un ticket resuelve rutas relativas contra el directorio raíz de contenido de la aplicación y devuelve 404 explícito si el fichero no existe.

## Success Criteria

- **SC-001**: Guardar una revisión deja el ticket con exactamente las líneas y repartos enviados en la petición, ni más ni menos.
- **SC-002**: Cualquier operación sobre un ticket inexistente responde con un error "no encontrado" explícito, nunca con un fallo genérico.

## Dependencies

- `001-ticket-capture-vision` (origen de los datos que se revisan).
- `003-expense-splits` (repartos guardados como parte de la revisión).
- `004-product-catalog` (normalización de líneas).
- `005-providers-and-locations` (asociación proveedor/local).

## Evidence

- `src/GastosFamiliares.Application/UseCases/TicketReviewUseCases.cs`, `TicketManualExpenseUseCases.cs`, `TicketUseCases.cs`.
- `src/GastosFamiliares.WebApi/Controllers/TicketsController.cs`.
- Tests: `TicketReviewUseCasesTests.cs`, `TicketUseCasesTests.cs`, `TicketsControllerTests.cs`.
- Documentación de producto: `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §2.2–2.4, §3.3.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F2, RF2.1–RF2.8).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
