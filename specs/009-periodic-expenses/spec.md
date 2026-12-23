**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Gastos periódicos (recurrentes)

**Feature Branch**: `009-periodic-expenses`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Genera automáticamente tickets de gasto recurrente (alquiler, suscripciones, etc.) según una periodicidad configurada, sin intervención manual, con reintento seguro si la generación de un ticket concreto falla.

## User Scenarios & Testing

1. Un miembro adulto define un gasto periódico (importe, periodicidad, repartos) desde el backoffice.
2. El sistema genera automáticamente un ticket cuando el gasto periódico vence.
3. Un miembro adulto desactiva temporalmente un gasto periódico.

### Edge Cases

- Gasto periódico desactivado con vencimientos acumulados: no genera nada hasta reactivarse, y entonces genera solo la instancia actual, no las que se "perdieron" mientras estaba inactivo.
- Fallo al crear el ticket para un gasto concreto: no interrumpe el resto del lote ni el ciclo, y la fecha de vencimiento no avanza — se reintentará en el siguiente ciclo.
- Gasto periódico sin repartos definidos: genera el ticket igualmente, sin repartos asociados.

## Functional Requirements

- **FR-001** (CONFIRMED): El ciclo de generación se ejecuta cada hora mientras la aplicación está en marcha, como proceso en segundo plano independiente del programador de backups.
- **FR-002** (CONFIRMED): Un gasto periódico está "vencido" si está activo y su próxima fecha es hoy o anterior (límite inclusivo).
- **FR-003** (CONFIRMED): Por cada gasto vencido se crea un ticket (entrada manual, sin IVA, completado, pendiente de validación), se copian los repartos predefinidos del gasto periódico, y se avanza la próxima fecha según la periodicidad configurada (semanal, mensual, trimestral, anual).
- **FR-004** (CONFIRMED): El miembro registrador de los tickets generados automáticamente es siempre un valor fijo (el miembro administrador sembrado inicialmente), no configurable por gasto periódico.
- **FR-005** (CONFIRMED): El fallo al procesar un gasto periódico concreto se registra y no interrumpe el resto del lote ni el ciclo.
- **FR-006** (CONFIRMED): Si la creación del ticket falla, la próxima fecha de vencimiento no avanza — el siguiente ciclo reintentará el mismo gasto como vencido, en vez de perderlo silenciosamente.
- **FR-007** (CONFIRMED): Un gasto periódico sin repartos definidos genera igualmente el ticket, simplemente sin repartos asociados.

## Success Criteria

- **SC-001**: Ningún fallo puntual en la generación de un gasto periódico bloquea la generación del resto de gastos vencidos en el mismo ciclo.
- **SC-002**: Un gasto periódico nunca pierde un vencimiento por un fallo transitorio — siempre se reintenta en el siguiente ciclo.

## Dependencies

- `002-ticket-review-lifecycle` (los tickets generados usan la misma infraestructura).
- `003-expense-splits` (repartos predefinidos copiados al ticket generado).

## Evidence

- `src/GastosFamiliares.Infrastructure/Services/PeriodicExpenseGeneratorService.cs`.
- `src/GastosFamiliares.Application/UseCases/PeriodicExpenseUseCases.cs`.
- Test: `tests/GastosFamiliares.Application.Tests/UseCases/PeriodicExpenseGeneratorTests.cs` (8 casos, confirmado en auditoría que ejerce directamente la clase de Infrastructure).
- Documentación de producto: `Docs/PRD_GestionGastosFamiliares_v1.0.md` §5.6; `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §3.9.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F9, RF9.1–RF9.8); auditoría en `Docs/AuditoriaEspecificacionesFuncionales.md` §1.2, que confirmó la cobertura de test real de esta feature.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
