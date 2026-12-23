# Feature Specification: Gastos periódicos a través del agente remoto

**Feature Branch**: `023-agent-periodic-expenses`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Sexta ronda de port de capacidades de negocio al agente remoto. Porta
`specs/009-periodic-expenses` completo: CRUD de gastos periódicos y el ciclo de generación
automática de tickets en segundo plano, cada hora, mientras el agente esté en marcha.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Definir un gasto periódico (Priority: P1)

Un miembro adulto crea un gasto periódico (importe, periodicidad, repartos) desde el portal
remoto.

**Why this priority**: sin poder definir gastos periódicos no hay nada que generar.

**Independent Test**: crear un gasto periódico con `nextDate` de hoy y repartos, y verificar que
queda persistido con exactamente esos repartos.

**Acceptance Scenarios**:

1. **Given** un miembro adulto autenticado, **When** crea un gasto periódico con periodicidad
   mensual y repartos, **Then** se guarda activo con esos repartos.
2. **Given** un gasto periódico existente, **When** se edita (importe, repartos, estado activo),
   **Then** los cambios persisten.

---

### User Story 2 - Generación automática de tickets (Priority: P1)

El agente genera automáticamente un ticket por cada gasto periódico vencido, cada hora, sin
intervención manual, copiando los repartos predefinidos y avanzando la próxima fecha.

**Why this priority**: es la razón de ser de la capacidad — sin generación automática, un gasto
periódico es solo una entrada de catálogo sin efecto.

**Independent Test**: crear un gasto periódico con `nextDate` de hoy, ejecutar un ciclo de
generación, y verificar que se creó un ticket con los repartos copiados y que `nextDate` avanzó
según la periodicidad.

**Acceptance Scenarios**:

1. **Given** un gasto periódico activo con `nextDate` de hoy o anterior, **When** se ejecuta un
   ciclo de generación, **Then** se crea un ticket (entrada manual, sin IVA, completado, pendiente
   de validación) con los repartos copiados, y `nextDate` avanza según la periodicidad (FR-003).
2. **Given** un gasto periódico desactivado con vencimientos acumulados, **When** se ejecuta un
   ciclo de generación, **Then** no genera nada; al reactivarse, el siguiente ciclo genera solo la
   instancia actual, no las perdidas mientras estaba inactivo (edge case de `specs/009`).
3. **Given** un gasto periódico sin repartos definidos, **When** vence, **Then** genera el ticket
   igualmente, sin repartos asociados (FR-007).
4. **Given** dos gastos periódicos vencidos donde la generación del primero falla, **When** se
   ejecuta el ciclo, **Then** el segundo se genera igualmente y la fecha del primero no avanza —
   se reintentará en el siguiente ciclo (FR-005/FR-006).

### Edge Cases

- Igual que los edge cases ya CONFIRMED de `specs/009`: gasto desactivado con vencimientos
  acumulados no "recupera" los perdidos; fallo puntual no bloquea el resto del lote ni avanza la
  fecha del gasto que falló.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El agente MUST ejecutar un ciclo de generación cada hora mientras esté en marcha,
  como tarea en segundo plano independiente de la conexión con el control plane — exactamente como
  FR-001 de `specs/009`.
- **FR-002**: Un gasto periódico MUST considerarse vencido si está activo y su `nextDate` es hoy o
  anterior (límite inclusivo) — exactamente como FR-002 de `specs/009`.
- **FR-003**: Por cada gasto vencido el agente MUST crear un ticket (manual, sin IVA, completado,
  pendiente de validación), copiar sus repartos predefinidos, y avanzar `nextDate` según la
  periodicidad (semanal/mensual/trimestral/anual) — exactamente como FR-003 de `specs/009`.
- **FR-004**: El miembro registrador de los tickets generados automáticamente MUST ser siempre un
  valor fijo (el primer miembro sembrado), no configurable por gasto — exactamente como FR-004 de
  `specs/009`.
- **FR-005**: Un fallo al procesar un gasto periódico concreto MUST registrarse sin interrumpir el
  resto del lote ni el ciclo — exactamente como FR-005 de `specs/009`.
- **FR-006**: Si la creación del ticket falla, `nextDate` MUST NOT avanzar — el siguiente ciclo
  reintenta el mismo gasto — exactamente como FR-006 de `specs/009`.
- **FR-007**: Un gasto periódico sin repartos MUST generar igualmente el ticket, sin repartos
  asociados — exactamente como FR-007 de `specs/009`.
- **FR-008**: El portal remoto MUST permitir listar, consultar, crear, editar y borrar gastos
  periódicos.
- **FR-009**: Toda operación de gestión (no la generación automática, que no es una operación de
  usuario) MUST exigir sesión válida.
- **FR-010**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

- **PeriodicExpense**: nombre, descripción, importe, periodicidad, próxima fecha de vencimiento,
  categoría, estado activo, repartos de gasto y de aportación predefinidos.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Ningún fallo puntual en la generación de un gasto periódico bloquea la generación del
  resto de gastos vencidos en el mismo ciclo.
- **SC-002**: Un gasto periódico nunca pierde un vencimiento por un fallo transitorio.
- **SC-003**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- El "primer miembro sembrado" (FR-004) es el mismo `id=1` que usa `storage::seed_admin_if_empty`
  del agente (`specs/017-remote-local-agent` T008) — coherente con el comportamiento .NET
  (`RegisteredByMemberId = 1` fijo en el código actual).
- No se expone ninguna operación remota para disparar manualmente un ciclo de generación — el
  sistema .NET tampoco la expone; el ciclo es puramente interno, cada hora.
