# Feature Specification: Importación de extractos bancarios a través del agente remoto

**Feature Branch**: `024-agent-bank-import`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Séptima ronda de port de capacidades de negocio al agente remoto. Porta
`specs/007-bank-statement-import`: bancos, cuentas bancarias (con saldo calculado), subida y
parseo de extractos, revisión con detección de duplicados, y confirmación que genera tickets con
reparto automático. El aprendizaje de formato vía IA (FR-001 de `specs/007`) depende de
`specs/015-ai-vision-and-text-services`, no portada aún, y queda fuera de esta ronda — ver
Assumptions.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mantener bancos y cuentas bancarias (Priority: P1)

Un miembro adulto da de alta un banco y una cuenta bancaria asociada, con los miembros que la
comparten, desde el portal remoto.

**Why this priority**: sin banco ni cuenta no hay nada sobre lo que importar.

**Independent Test**: crear un banco y una cuenta con dos miembros, y verificar que ambos quedan
asociados.

**Acceptance Scenarios**:

1. **Given** un administrador autenticado, **When** crea un banco y luego una cuenta asociada con
   miembros, **Then** ambos quedan persistidos y consultables.
2. **Given** una cuenta con saldo inicial y movimientos importados posteriores a esa fecha,
   **When** se consulta su saldo, **Then** se calcula como saldo inicial + suma con signo de esos
   movimientos, sin persistir el resultado (FR-010).

---

### User Story 2 - Subir y parsear un extracto (Priority: P1)

Un miembro adulto sube un extracto (CSV) de una cuenta ya conocida y el agente lo parsea en un
lote de importación con sus registros.

**Why this priority**: es el punto de entrada de todo el flujo — sin parseo no hay nada que
revisar ni confirmar.

**Independent Test**: subir un CSV de ejemplo y verificar que el lote queda en estado "parseado"
con el número de registros esperado.

**Acceptance Scenarios**:

1. **Given** un banco y una cuenta existentes, **When** se sube un extracto válido, **Then** el
   lote transiciona pendiente → parseando → parseado, con sus registros persistidos (FR-002).
2. **Given** un fichero que no se puede parsear, **When** se sube, **Then** el lote queda en
   estado "fallido" explícito, no un error genérico (FR-002).

---

### User Story 3 - Revisar duplicados y confirmar la importación (Priority: P1)

Un miembro adulto revisa los registros de un lote (con los duplicados ya marcados), confirma los
que corresponden, rechaza los que no, y al confirmar se generan los tickets correspondientes con
sus repartos.

**Why this priority**: es el resultado de negocio real de toda la capacidad — sin esto, importar
un extracto no produce ningún gasto/ingreso utilizable.

**Independent Test**: confirmar dos registros (uno positivo, uno negativo) de un lote y verificar
que se crean dos tickets con el tipo y los repartos correctos.

**Acceptance Scenarios**:

1. **Given** un registro con el mismo hash de importación que otro ya "importado" en un lote
   distinto, **When** se revisa el lote, **Then** se marca como duplicado, indicando de cuál lo es
   (FR-003).
2. **Given** un registro confirmado con importe negativo, **When** se confirma la importación,
   **Then** se crea un ticket de tipo Gasto con reparto de gasto y de aportación igualitarios entre
   los miembros de la cuenta (FR-005/FR-007).
3. **Given** un registro confirmado con importe positivo (ingreso), **When** se confirma sin
   indicar receptor explícito, **Then** el reparto de aportación al 100% recae en quien subió el
   extracto si sigue siendo miembro de la cuenta, o si no, en reparto igualitario (FR-006).
4. **Given** registros pendientes que no se confirman ni se rechazan explícitamente, **When** se
   confirma la importación, **Then** quedan marcados como duplicados (limpieza automática, FR-008).
5. **Given** una cuenta bancaria sin miembros asociados, **When** se intenta confirmar una
   importación de esa cuenta, **Then** se rechaza explícitamente (FR-009).

### Edge Cases

- Cuenta con un solo miembro: el reparto igualitario asigna el 100% a ese único miembro (edge case
  ya CONFIRMED de `specs/007`).
- Registro sin hash de importación: no participa en la detección de duplicados.
- Reparto igualitario con resto no exacto (p. ej. 100€ entre 3 miembros): el último miembro recibe
  el remanente para que porcentajes sumen exactamente 100 e importes sumen exactamente el total.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST permitir gestionar bancos (incluida la configuración de
  formato como texto libre) y cuentas bancarias con sus miembros — el aprendizaje automático de esa
  configuración vía IA queda fuera de esta ronda (ver Assumptions); la configuración sigue siendo
  editable directamente.
- **FR-002**: Subir un extracto MUST transicionar el lote pendiente → parseando → parseado (éxito)
  o → fallido (error), exactamente como FR-002 de `specs/007`.
- **FR-003**: Un registro MUST considerarse duplicado en la revisión si existe otro con el mismo
  hash de importación y estado "importado" en un lote distinto — exactamente como FR-003 de
  `specs/007`.
- **FR-004**: Confirmar una importación MUST crear un ticket por cada registro confirmado,
  vinculado 1:1 al registro origen, con una única línea — exactamente como FR-004 de `specs/007`.
- **FR-005**: El signo del importe MUST determinar el tipo: positivo o cero → ingreso; negativo →
  gasto — exactamente como FR-005 de `specs/007`.
- **FR-006**: Los ingresos MUST generar únicamente un reparto de aportación al 100%, resuelto por
  prioridad (receptor explícito → quien subió el extracto si sigue siendo miembro → reparto
  igualitario) — exactamente como FR-006 de `specs/007`.
- **FR-007**: Los gastos MUST generar reparto de gasto y de aportación igualitarios entre todos los
  miembros de la cuenta — exactamente como FR-007 de `specs/007`.
- **FR-008**: Los registros pendientes no confirmados ni rechazados explícitamente al confirmar
  MUST marcarse como duplicados — exactamente como FR-008 de `specs/007`.
- **FR-009**: Confirmar MUST exigir que la cuenta tenga al menos un miembro asociado, rechazando
  explícitamente si no — exactamente como FR-009 de `specs/007`.
- **FR-010**: El saldo de una cuenta MUST calcularse en cada consulta (no persistido) como saldo
  inicial + suma con signo de los movimientos importados posteriores a la fecha de saldo inicial —
  exactamente como FR-010 de `specs/007`.
- **FR-011**: Toda operación MUST exigir sesión válida (FR-024 de `specs/017-remote-local-agent`).
- **FR-012**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

- **Bank**: nombre, código SWIFT, configuración de formato (texto libre), estado activo.
- **BankAccount**: banco al que pertenece, número de cuenta, alias, divisa, saldo inicial y su
  fecha, estado activo, miembros asociados.
- **BankStatementImport**: lote de importación (cuenta, fichero, fecha, estado, nº de registros,
  quién lo subió).
- **BankStatementRecord**: registro individual (fecha de operación/valor, descripción, importe,
  saldo, estado, hash de importación).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Tras confirmar una importación, cada registro queda en exactamente uno de los tres
  estados terminales (importado, rechazado, duplicado).
- **SC-002**: El número de tickets creados tras confirmar es igual al número de registros
  confirmados explícitamente.
- **SC-003**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- FR-001 de `specs/007` (aprendizaje de formato vía IA a partir de un fichero de muestra) depende
  de `specs/015-ai-vision-and-text-services`, no portada aún — la configuración de formato del
  banco sigue siendo editable directamente (igual que ya permite `UpdateBankRequest` en el sistema
  .NET), simplemente sin la llamada a IA que la rellena automáticamente.
- El parseo de esta ronda usa un formato CSV fijo y simplificado (fecha, descripción, importe,
  saldo opcional, con cabecera) en vez del motor genérico dirigido por configuración
  (`FileHelpers`) del sistema .NET — ese motor solo tiene sentido una vez exista una configuración
  real aprendida por IA (`specs/015`); se documenta como decisión de diseño explícita, no como un
  hueco silencioso (ver research.md R1).
- El hash de importación usado para detectar duplicados (FR-003) es una construcción propia del
  agente (no necesita coincidir con el algoritmo del backend .NET — son bases de datos
  independientes, sin necesidad de deduplicación cruzada entre sistemas).
