**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Gestión de miembros familiares

**Feature Branch**: `012-member-management`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Administra quién forma parte de la unidad familiar: su tipo, su acceso opcional al backoffice (usuario/contraseña) y su identidad de Telegram, que es también el mecanismo de control de acceso al bot.

## User Scenarios & Testing

1. Un administrador crea un miembro sin credenciales de acceso (solo participa en repartos/Telegram).
2. Un administrador crea un miembro con usuario y contraseña de acceso al backoffice.
3. Un administrador cambia la contraseña de un miembro existente.
4. El bot de Telegram identifica a un usuario por su identificador de Telegram para decidir si está autorizado.

### Edge Cases

- Cambiar la contraseña de un miembro sin usuario asignado: se rechaza explícitamente.

## Functional Requirements

- **FR-001** (CONFIRMED): Un miembro puede existir sin credenciales de acceso; solo obtiene rol de usuario y contraseña si se informan usuario y contraseña juntos al crearlo.
- **FR-002** (CONFIRMED): Cambiar la contraseña de un miembro exige que ya tenga usuario asignado; si no, se rechaza.
- **FR-003** (CONFIRMED): La búsqueda de miembro por identificador de Telegram es el mecanismo de control de acceso al bot (ver `014-telegram-bot`).
- **FR-004** (CONTRADICTED respecto a la expectativa de producto): el tipo de miembro (adulto/niño) y el campo de permisos se almacenan y se exponen por la API, pero no tienen ningún efecto funcional verificable en el código actual — ningún caso de uso, controller o middleware los lee para restringir una operación, pese a que la documentación de producto (perfil de "miembro menor") sugiere que deberían hacerlo.

## Success Criteria

- **SC-001**: Un miembro sin usuario/contraseña puede participar en repartos y en Telegram sin poder autenticarse en el backoffice.

## Dependencies

- `003-expense-splits` (los repartos referencian miembros).
- `014-telegram-bot` (identidad Telegram).
- `006-rest-api-and-auth` (login).

## Evidence

- `src/GastosFamiliares.Application/UseCases/MemberUseCases.cs`.
- `src/GastosFamiliares.WebApi/Controllers/MembersController.cs`.
- Migración: `V2__Unify_members_users.sql`.
- Tests: `MemberRepositoryTests.cs`, `MembersControllerTests.cs`.
- Documentación de producto: `Docs/PRD_GestionGastosFamiliares_v1.0.md` §3.2 (Persona C), §5.8.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F12, RF12.1–RF12.4, corregido en auditoría); auditoría en `Docs/AuditoriaEspecificacionesFuncionales.md` §1.3 — origen de la clasificación CONTRADICTED de FR-004, confirmada por búsqueda exhaustiva sin resultados de enforcement en `src/`.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
