**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Bot de Telegram

**Feature Branch**: `014-telegram-bot`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Es el canal principal de captura de tickets y de validación rápida "sobre la marcha", con control de acceso por lista blanca de identificadores de Telegram registrados como miembros.

## User Scenarios & Testing

1. Un miembro autorizado envía una foto de ticket al bot.
2. Un usuario no autorizado intenta usar el bot y es rechazado.
3. Un miembro pulsa un botón del resumen para validar/rechazar/marcar-para-revisar un ticket.
4. Un miembro pulsa el botón de "dar de alta establecimiento" cuando el ticket no coincide con ningún proveedor conocido.
5. Un miembro reenvía al bot un fichero de copia de seguridad.

### Edge Cases

- Callback sobre un ticket ya borrado: respuesta de error específica, no un fallo silencioso.
- Mensaje sin foto ni documento: respuesta de ayuda, no un error.

## Functional Requirements

- **FR-001** (CONFIRMED): Solo usuarios cuyo identificador de Telegram esté registrado como miembro pueden usar el bot; cualquier otro recibe un mensaje de rechazo explícito y queda registrado como intento no autorizado — nunca se crea ni procesa nada para un usuario desconocido.
- **FR-002** (CONFIRMED): Un mensaje sin foto ni documento adjunto recibe una respuesta de ayuda pidiendo una foto del ticket.
- **FR-003** (CONFIRMED): Se descarga siempre la foto de mayor resolución disponible entre las que Telegram ofrece.
- **FR-004** (CONFIRMED): El procesado de IA se dispara en segundo plano tras confirmar la recepción — el bot nunca bloquea su bucle de actualizaciones esperando a la IA.
- **FR-005** (CONFIRMED): Se soportan cuatro acciones vía botones: validar, rechazar, marcar-para-revisar y dar de alta establecimiento. Un callback malformado o una acción desconocida producen una respuesta de error específica, nunca una excepción sin capturar.
- **FR-006** (CONFIRMED): El resumen de ticket enviado usa una tabla de ancho fijo dentro de un bloque de código, con las líneas que requieren revisión marcadas explícitamente.
- **FR-007** (CONFIRMED): Todo texto derivado de OCR/IA se escapa contra los caracteres especiales del formato de mensaje de Telegram antes de insertarse, para que contenido impredecible nunca rompa el formato del mensaje.
- **FR-008** (CONFIRMED): Cuando el establecimiento del ticket no coincide con ningún proveedor conocido, el resumen antepone un aviso y añade un botón adicional para darlo de alta en un tap.
- **FR-009** (CONFIRMED): La recepción de documentos solo procesa ficheros de copia de seguridad con el patrón de nombre esperado; cualquier otro documento se rechaza pidiendo una foto en su lugar. El bot nunca ejecuta una restauración por sí mismo — solo almacena el fichero recibido.

## Success Criteria

- **SC-001**: Ningún usuario no registrado como miembro puede provocar la creación de un ticket ni el procesado de ningún dato a través del bot.
- **SC-002**: Ninguna acción del bot (mensaje, callback, documento) produce una excepción no controlada visible al usuario — siempre hay una respuesta de éxito o de error explícito.

## Dependencies

- `001-ticket-capture-vision` (dispara el procesado de la foto recibida).
- `005-providers-and-locations` (alta de establecimiento vía callback).
- `008-backups` (recepción de ficheros de backup).
- `012-member-management` (control de acceso por identidad de Telegram).

## Evidence

- `src/GastosFamiliares.Infrastructure/Services/TelegramMessageHandler.cs`, `TelegramBotManager.cs`, `TelegramBackgroundService.cs`.
- Tests: `TelegramMessageHandlerTests.cs`, `TelegramBackgroundServiceTests.cs`, `TelegramBotManagerTests.cs`.
- Decisiones: `Docs/DecisionesArquitectura.md` D003, D023, D025.
- Documentación de producto: `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §5.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F14, RF14.1–RF14.10).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
