# Feature Specification: Ajustes generales a través del agente remoto

**Feature Branch**: `022-agent-settings`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Quinta ronda de port de capacidades de negocio al agente remoto. Porta el mecanismo
genérico de ajustes clave/valor de `specs/013-settings-and-ai-provider-catalog` (FR-001). El
catálogo de proveedores de IA y su test de conexión (FR-002–FR-005 de esa spec) dependen de
`specs/015-ai-vision-and-text-services` (llamadas HTTP/CLI reales a proveedores de IA), no portada
aún, y quedan explícitamente para esa ronda — ver Assumptions.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Consultar y editar ajustes generales (Priority: P1)

Un administrador consulta todos los ajustes clave/valor de la instancia y edita uno o varios desde
el portal remoto.

**Why this priority**: es el mecanismo base de configuración operativa en caliente del sistema
(Principio VI de la constitución) — capacidades futuras (backups, IA) lo reutilizarán tal cual.

**Independent Test**: leer el listado completo de ajustes, editar uno, y verificar que la lectura
posterior refleja el cambio.

**Acceptance Scenarios**:

1. **Given** ajustes existentes, **When** se consultan desde el portal remoto, **Then** se
   devuelven todos como pares clave/valor.
2. **Given** un ajuste existente o nuevo, **When** se actualiza (una o varias claves a la vez),
   **Then** el valor persiste y una lectura posterior lo refleja inmediatamente.

### Edge Cases

- Actualizar una clave que no existía todavía: se crea (upsert), igual que `specs/013` FR-001.
- Actualizar con una lista vacía de ajustes: no falla, no cambia nada.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST exponer los ajustes como pares clave/valor genéricos sobre
  almacenamiento persistente, con upsert (crear si no existe, actualizar si existe) — exactamente
  como FR-001 de `specs/013`.
- **FR-002**: Toda operación MUST exigir sesión válida (FR-024 de `specs/017-remote-local-agent`).
- **FR-003**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

- **Setting**: clave (string), valor (string), fecha de última actualización.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un cambio de ajuste es visible en la siguiente lectura, sin reiniciar el agente
  (coherente con SC-001 de `specs/013`, aunque aquí no hay servicios que recargar en caliente
  todavía — ver Assumptions).
- **SC-002**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- FR-002–FR-005 de `specs/013` (catálogo de proveedores de IA, test de conexión HTTP/CLI) dependen
  de `specs/015-ai-vision-and-text-services`, no portada aún — quedan fuera de esta ronda.
- No hay ningún servicio en el agente hoy que necesite recargarse en caliente al cambiar un ajuste
  (a diferencia del backend .NET, que reconfigura Telegram/proveedor de IA activo) — el mecanismo
  de notificación de cambio (`OnSettingsChanged` en .NET) se añadirá cuando exista al menos un
  consumidor real en el agente (Telegram, IA), no especulativamente aquí.
