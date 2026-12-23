**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Copias de seguridad

**Feature Branch**: `008-backups`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Protege los datos (base de datos + imágenes de tickets) con snapshots consistentes, programables, con retención automática y una copia externa opcional a través de un canal de Telegram.

## User Scenarios & Testing

1. Un administrador dispara manualmente una copia de seguridad desde el backoffice.
2. El sistema genera automáticamente una copia según la programación configurada.
3. Un administrador restaura una copia de seguridad existente.
4. Un backup se sube automáticamente al canal de Telegram configurado.
5. Un miembro autorizado reenvía al bot un fichero de backup para recuperarlo, y luego lo restaura explícitamente desde el backoffice.

### Edge Cases

- Canal de Telegram mal configurado (ID no numérico): la subida se salta con aviso, sin romper el backup en sí.
- Fichero de backup recibido por Telegram: solo se almacena, restaurarlo siempre requiere una acción explícita y separada.

## Functional Requirements

- **FR-001** (CONFIRMED): El snapshot de base de datos se genera con una copia consistente sobre un fichero temporal, sin bloquear la base de datos en uso durante el proceso.
- **FR-002** (CONFIRMED): Cada backup creado, manual o programado, se sube automáticamente al canal de Telegram configurado si existe uno.
- **FR-003** (CONFIRMED): La subida a Telegram es best-effort — si falla, se registra como aviso y no hace fallar el backup, que ya existe en disco en ese punto.
- **FR-004** (CONFIRMED): Si el identificador del canal de Telegram configurado no es válido, se salta la subida con un aviso explícito, sin lanzar excepción.
- **FR-005** (CONFIRMED): Existe retención automática de copias antiguas basada en un número de días configurable (30 por defecto).
- **FR-006** (CONFIRMED): La programación por defecto de la copia automática es diaria a las 3:00 AM si no hay ajuste explícito.
- **FR-007** (CONFIRMED): La recepción de backups vía Telegram solo acepta documentos con el patrón de nombre esperado; cualquier otro documento se rechaza. El fichero recibido solo se almacena — restaurarlo es siempre una acción explícita y separada desde el backoffice.
- **FR-008** (CONFIRMED): Actualizar el identificador del canal de Telegram de backups valida que sea un entero, rechazando el valor con un mensaje claro si no lo es.

## Success Criteria

- **SC-001**: Un backup creado manualmente o por programación queda siempre en disco de forma consistente, con o sin éxito de la subida a Telegram.
- **SC-002**: Ningún fichero recibido por Telegram sobrescribe datos existentes sin una acción de restauración explícita posterior.

## Dependencies

- `014-telegram-bot` (canal de subida/recepción de copias).
- `013-settings-and-ai-provider-catalog` (mecanismo compartido de ajustes en base de datos).

## Evidence

- `src/GastosFamiliares.Infrastructure/Services/BackupService.cs`, `BackupJob.cs`, `BackupScheduleManager.cs`.
- `src/GastosFamiliares.WebApi/Controllers/BackupsController.cs`.
- `src/GastosFamiliares.Infrastructure/Services/TelegramMessageHandler.cs` (`HandleDocumentAsync`).
- Tests: `BackupServiceTests.cs`, `BackupJobTests.cs`.
- Documentación: `Docs/ManualUsuario.html` (sección de backups).
- Decisiones: `Docs/DecisionesArquitectura.md` D033.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F8, RF8.1–RF8.9).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
