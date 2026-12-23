**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Importación de extractos bancarios

**Feature Branch**: `007-bank-statement-import`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Permite subir un extracto bancario (CSV), reconocer su formato mediante IA la primera vez que se ve un banco, parsear los movimientos, detectar duplicados frente a importaciones anteriores, y convertir los movimientos confirmados en tickets con reparto automático entre los miembros de la cuenta.

## User Scenarios & Testing

1. Un miembro adulto sube un CSV de muestra de un banco nuevo para que la IA aprenda su formato.
2. Un miembro adulto importa un extracto de un banco ya conocido (sin volver a llamar a la IA).
3. Un miembro adulto revisa los duplicados detectados antes de confirmar la importación.
4. Un miembro adulto confirma la importación, generando tickets automáticamente.
5. Un miembro adulto consulta el saldo calculado de una cuenta bancaria.

### Edge Cases

- Cuenta con un solo miembro: el reparto igualitario asigna el 100% a ese único miembro.
- Registro sin hash de importación: no participa en la detección de duplicados.

## Functional Requirements

- **FR-001** (CONFIRMED): El aprendizaje de formato analiza un fichero de muestra vía IA y persiste el resultado (delimitador, columnas, líneas a saltar) en el banco; una vez aprendido, las importaciones futuras de ese banco no vuelven a llamar a la IA.
- **FR-002** (CONFIRMED): Importar exige que el banco ya tenga el formato aprendido; las transiciones de estado del lote de importación son: pendiente → parseando → parseado (éxito) o → fallido (error de parseo).
- **FR-003** (CONFIRMED): Un registro se considera duplicado en la revisión si existe otro con el mismo hash de importación y estado "importado" en un lote de importación distinto — no se compara dentro del mismo lote.
- **FR-004** (CONFIRMED): Confirmar una importación crea un ticket por cada registro confirmado, vinculado 1:1 al registro bancario origen, con una única línea.
- **FR-005** (CONFIRMED): El signo del importe determina el tipo de movimiento: positivo o cero → ingreso; negativo → gasto.
- **FR-006** (CONFIRMED): Los ingresos no generan reparto de gasto (no son un gasto compartido); generan un reparto de aportación al 100% para un único miembro receptor, resuelto por prioridad: receptor explícito indicado en la revisión, luego quien subió el extracto (si sigue siendo miembro de la cuenta), luego reparto igualitario entre todos los miembros como último recurso.
- **FR-007** (CONFIRMED): Los gastos generan tanto reparto de gasto como de aportación, igualitarios entre todos los miembros de la cuenta (ver `003-expense-splits`).
- **FR-008** (CONFIRMED): Los registros ni confirmados ni rechazados explícitamente, que sigan pendientes, se marcan como duplicados al confirmar — limpieza automática del resto del lote.
- **FR-009** (CONFIRMED): Confirmar una importación exige que la cuenta bancaria tenga al menos un miembro asociado; si no, se rechaza explícitamente.
- **FR-010** (CONFIRMED): El saldo de una cuenta se calcula como el saldo inicial más la suma con signo de todos los movimientos posteriores a la fecha de saldo inicial — es un valor derivado en cada consulta, no un campo persistido.

## Success Criteria

- **SC-001**: Tras confirmar una importación, cada registro queda en exactamente uno de los tres estados terminales (importado, rechazado, duplicado).
- **SC-002**: El número de tickets creados tras confirmar es igual al número de registros confirmados explícitamente.

## Dependencies

- `003-expense-splits` (repartos generados al confirmar).
- `015-ai-vision-and-text-services` (IA de interpretación para aprender el formato).
- `001-ticket-capture-vision` / `002-ticket-review-lifecycle` (los tickets generados reutilizan la misma infraestructura de gasto).

## Evidence

- `src/GastosFamiliares.Application/UseCases/StatementImportUseCases.cs`, `BankStatementImportReviewUseCases.cs`, `StatementFormatUseCases.cs`, `BankAccountUseCases.cs`.
- Migraciones: `V4__Bank_statement_tables.sql`, `V10__Ticket_type_and_bank_account_balance.sql`, `V11__Bank_statement_import_uploader.sql`.
- Tests: `StatementImportUseCasesTests.cs`, `BankStatementImportReviewUseCasesTests.cs`, `StatementFormatUseCasesTests.cs`, `BankStatementParserServiceTests.cs`.
- Decisiones: `Docs/DecisionesArquitectura.md` D034–D040.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F7, RF7.1–RF7.11) — el flujo con más cobertura de test dedicada de todo el repositorio.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
