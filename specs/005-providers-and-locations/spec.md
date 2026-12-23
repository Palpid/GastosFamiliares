**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Proveedores y locales (establecimientos)

**Feature Branch**: `005-providers-and-locations`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Mantiene el catálogo de establecimientos donde se generan los gastos: `Provider` (cadena/marca) y `Location` (sucursal física), junto con su tipo de actividad en un catálogo abierto. Incluye alta automática de un establecimiento no reconocido a partir de un ticket, disparada desde Telegram.

## User Scenarios & Testing

1. Un miembro adulto crea/edita/desactiva un proveedor o un local desde el backoffice.
2. Un miembro, desde Telegram, da de alta con un tap un establecimiento que la IA detectó pero no coincidía con ningún proveedor existente.
3. Un miembro adulto intenta borrar un proveedor con locales o tickets asociados y recibe un rechazo explícito indicando que debe desactivarlo en su lugar.

### Edge Cases

- Dos tickets del mismo comercio nuevo llegan casi simultáneamente: el alta automática es idempotente y reutiliza el proveedor creado por el primero en vez de duplicarlo.
- Un proveedor con solo locales asociados, o solo tickets, o ambos: el borrado se bloquea igualmente en cualquiera de los tres casos.

## Functional Requirements

- **FR-001** (CONFIRMED): El tipo de establecimiento es un catálogo abierto: el texto libre introducido se resuelve contra el catálogo existente por coincidencia insensible a mayúsculas; si no hay coincidencia, se añade como nueva entrada. El usuario o la IA nunca quedan bloqueados por una lista cerrada.
- **FR-002** (CONFIRMED): Borrar un proveedor con locales o tickets asociados se rechaza con un mensaje que indica cuántos hay — la vía soportada es desactivarlo.
- **FR-003** (CONFIRMED): El alta de proveedor desde un ticket no reconocido es idempotente (no-op si el ticket ya está vinculado), reutiliza un proveedor existente por nombre exacto si apareció entre medias, crea también el local correspondiente con los datos detectados, y limpia esos datos detectados del ticket tras vincularlo.
- **FR-004** (CONFIRMED): Si el ticket no tiene proveedor detectado y no está ya vinculado, el alta automática se rechaza explícitamente.

## Success Criteria

- **SC-001**: Ningún alta automática desde ticket produce nunca un proveedor duplicado por coincidencia exacta de nombre.
- **SC-002**: El borrado de un proveedor con dependientes nunca produce un error genérico de base de datos — siempre un mensaje de negocio explícito.

## Dependencies

- `001-ticket-capture-vision` (origen de los datos detectados cuando no hay coincidencia).
- `014-telegram-bot` (disparador del alta automática vía callback).

## Evidence

- `src/GastosFamiliares.Application/UseCases/ProviderUseCases.cs`, `LocationUseCases.cs`.
- `src/GastosFamiliares.WebApi/Controllers/ProvidersController.cs`.
- Migraciones: `V8__Add_provider_types_table.sql`, `V9__Add_contact_and_fiscal_fields_to_locations_and_tickets.sql`.
- Tests: `ProviderRepositoryTests.cs`, `ProviderTypeRepositoryTests.cs`, `ProvidersControllerTests.cs`.
- Documentación de producto: `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §3.6.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F5, RF5.1–RF5.4); mapeo de errores confirmado en la auditoría: borrado con dependientes → HTTP 409.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
