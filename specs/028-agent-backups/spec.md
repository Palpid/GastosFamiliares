# Feature Specification: Copias de seguridad en el agente remoto

**Feature Branch**: `028-agent-backups`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Undécima ronda de port de capacidades de negocio al agente remoto. Porta
`specs/008-backups`: snapshot consistente de la base de datos, disparo manual, listado,
restauración, retención automática configurable, y programación diaria por defecto. La subida y
recepción de copias vía Telegram (FR-002/FR-003/FR-004/FR-007 de `specs/008`) dependen de
`specs/014-telegram-bot`, no portada aún, y quedan explícitamente fuera de esta ronda — ver
Assumptions.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Disparar y listar copias manualmente (Priority: P1)

Un administrador dispara una copia de seguridad manual desde el portal remoto y consulta el
listado de copias existentes.

**Why this priority**: es el flujo mínimo indispensable — sin poder crear ni listar copias, el
resto de la capacidad (restaurar, programar) no tiene nada sobre lo que operar.

**Independent Test**: disparar una copia y verificar que aparece en el listado con su tamaño y
fecha.

**Acceptance Scenarios**:

1. **Given** un administrador autenticado, **When** dispara una copia manual, **Then** se genera un
   snapshot consistente de la base de datos sin bloquear la base en uso (FR-001).
2. **Given** copias ya creadas, **When** se consulta el listado, **Then** se devuelven ordenadas
   por fecha descendente con su tamaño.

---

### User Story 2 - Restaurar una copia existente (Priority: P1)

Un administrador restaura una copia de seguridad existente desde el portal remoto.

**Why this priority**: es la razón de ser de tener copias — sin restauración, una copia es solo un
fichero inerte.

**Independent Test**: crear datos, disparar una copia, borrar los datos, restaurar la copia y
verificar que los datos vuelven a estar presentes.

**Acceptance Scenarios**:

1. **Given** una copia existente, **When** se restaura, **Then** la base de datos queda en el
   estado del snapshot.
2. **Given** un nombre de fichero de copia inexistente o con intento de recorrido de rutas (`../`),
   **When** se intenta restaurar, **Then** se rechaza explícitamente.

---

### User Story 3 - Retención automática y programación por defecto (Priority: P2)

El sistema conserva solo las copias dentro del periodo de retención configurado y genera copias
automáticas según una programación por defecto si no hay una configurada explícitamente.

**Why this priority**: automatización de mantenimiento; menos urgente que poder crear/restaurar
manualmente.

**Independent Test**: con copias más antiguas que el periodo de retención configurado, disparar una
copia nueva y verificar que las copias vencidas se han borrado; consultar los ajustes sin haberlos
configurado nunca y verificar los valores por defecto (30 días de retención, diaria a las 3:00).

**Acceptance Scenarios**:

1. **Given** copias más antiguas que `RetentionDays`, **When** se crea una copia nueva, **Then**
   las copias vencidas se eliminan automáticamente (FR-005).
2. **Given** ningún ajuste de backup configurado nunca, **When** se consultan los ajustes,
   **Then** `retentionDays` es 30 y la programación por defecto es diaria a las 3:00 (FR-006).
3. **Given** un identificador de canal de Telegram no numérico al actualizar los ajustes, **When**
   se guarda, **Then** se rechaza explícitamente con un mensaje claro (FR-008) — sin necesitar que
   el bot de Telegram esté portado, es solo validación de formato.

### Edge Cases

- Nombre de fichero de restauración con intento de recorrido de rutas (`../../algo`): se rechaza
  igual que el `Path.GetFileName` del backend .NET.
- Retención con `RetentionDays` ≤ 0 o no numérico: no borra nada (mismo comportamiento que
  `ApplyRetentionAsync` en .NET, que sale sin actuar en ese caso).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El snapshot MUST generarse de forma consistente sin bloquear la base de datos en uso
  durante el proceso — exactamente como FR-001 de `specs/008`.
- **FR-005**: MUST existir retención automática de copias antiguas basada en un número de días
  configurable (30 por defecto) — exactamente como FR-005 de `specs/008`.
- **FR-006**: La programación por defecto de la copia automática MUST ser diaria a las 3:00 si no
  hay ajuste explícito — exactamente como FR-006 de `specs/008`.
- **FR-008**: Actualizar el identificador de canal de Telegram de backups MUST validar que sea un
  entero, rechazando el valor con un mensaje claro si no lo es — exactamente como FR-008 de
  `specs/008` (validación de formato, independiente de si el canal llega a usarse).
- **FR-009**: El portal remoto MUST permitir listar, disparar manualmente, restaurar y consultar
  ajustes/estado de las copias.
- **FR-010**: Restaurar MUST rechazar un nombre de fichero con intento de recorrido de rutas o que
  no exista.
- **FR-011**: Toda operación MUST exigir sesión válida.
- **FR-012**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

- **BackupFile**: nombre, fecha, tamaño en bytes (fichero en disco, no una fila de BD).
- Ajustes de backup: reutilizan la tabla `settings` ya existente (`specs/022`), con las claves
  `Backup:Enabled`, `Backup:CronExpression`, `Backup:Directory`, `Backup:RetentionDays`,
  `Backup:TelegramChannelId`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Una copia creada manual o automáticamente queda siempre en disco de forma
  consistente.
- **SC-002**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- FR-002/FR-003/FR-004/FR-007 de `specs/008` (subida automática a Telegram y recepción de ficheros
  vía Telegram) dependen de `specs/014-telegram-bot`, no portada aún — quedan fuera de esta ronda;
  FR-008 (validación del identificador) sí se porta, por ser pura validación de formato sin
  necesitar el bot real.
- El formato de fichero de copia se simplifica: el snapshot vacunado de SQLite se guarda
  directamente como `.sqlite` (sin empaquetar en `.zip` con `metadata.json` e imágenes) — el
  agente aún no tiene imágenes de ticket que empaquetar (`specs/001-ticket-capture-vision` no
  portada) y añadir un formato `.zip` sin contenido real que justifique el empaquetado sería
  especulativo. Cuando existan imágenes reales, esta decisión se revisita.
- La programación automática corre como una tarea en segundo plano del propio proceso del agente
  (mismo patrón que la generación de gastos periódicos, `specs/023` R1), no como un cron externo.
