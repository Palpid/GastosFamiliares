# Spec: Bot de Telegram en el agente remoto

Puerto de `specs/014-telegram-bot` — última de las 14 capacidades de negocio de FR-023
(`specs/017-remote-local-agent`). Cierra el círculo: es el disparador real que
`specs/031-agent-ticket-capture-vision` esperaba (esa ronda solo tenía un trigger interino,
`POST /api/tickets/process-image`, sin equivalente en el baseline .NET).

## Diseño: sin librería de terceros

El baseline .NET usa el paquete NuGet `Telegram.Bot`. El agente no tiene equivalente (FR-015: un
binario único, sin runtimes externos) — en vez de añadir una dependencia grande, `crate::telegram`
implementa un cliente HTTP crudo de las 5 llamadas REST que la Bot API de Telegram necesita
(`getUpdates`, `getFile`, descarga de fichero, `sendMessage`, `answerCallbackQuery`) sobre
`reqwest`, ya presente desde `specs/030-agent-ai-vision-text-services`.

## `rusqlite::Connection` no es `Sync` — diseño obligado por `Send`

`FR-004` ("el procesado de IA nunca bloquea el bucle de actualizaciones") exige que el bucle de
polling dispare el procesado en segundo plano sin esperarlo — en Rust, eso es `tokio::spawn`, que
exige que el futuro entero sea `Send`. `rusqlite::Connection` es `Send` pero **no** `Sync`, así
que cualquier `&Connection` viva a los dos lados de un `.await` rompe ese requisito. Esto obligó a
un patrón consistente en todo el módulo:

- **Las funciones que necesitan la conexión antes y después de un `.await`** (`handle_update`,
  `handle_document`, y `domain::vision_processing::process_ticket` de la ronda anterior) reciben
  `Connection` **por valor**, no `&Connection` — el estado que cruza el punto de suspensión es la
  conexión propia (`Send`), no una referencia (que exigiría `Sync`). Cada disparador abre su
  propia conexión (mismo patrón que `domain::backups::run_daily_loop`).
- **Las funciones cuyo único trabajo con `conn` es síncrono y termina antes del único `.await`**
  (resolver la respuesta de un callback) se separaron en una función `fn` normal (no `async`) que
  nunca toca `Connection` en la firma de nada que se vaya a `.await` — `resolve_callback_response`.

## Functional Requirements

Mismos FR-001 a FR-009 que `specs/014` (ver ese spec.md), portados en `domain::telegram`
(lógica pura) + `crate::telegram` (transporte):

- **FR-001**: solo miembros con `telegram_id` registrado pueden usar el bot —
  `domain::members::get_by_telegram_id`; cualquier otro recibe rechazo explícito, nunca se crea
  nada.
- **FR-002**: mensaje sin foto ni documento → respuesta de ayuda.
- **FR-003**: se descarga la foto de mayor resolución — la última del array (Telegram las ordena
  ascendente).
- **FR-004**: el procesado de IA se dispara en segundo plano (`tokio::spawn`) tras confirmar
  recepción — ver la nota de diseño arriba.
- **FR-005**: 4 acciones vía callback (`validate`/`reject`/`review`/`createprovider`) — callback
  malformado o acción desconocida producen una respuesta específica, nunca un panic
  (`domain::telegram::parse_callback_data` devuelve `Option`, nunca entra en pánico).
- **FR-006**: resumen con tabla de ancho fijo en bloque de código — `domain::telegram::build_summary`.
- **FR-007**: texto derivado de OCR/IA se escapa contra Markdown antes de insertarse —
  `domain::telegram::escape_markdown`.
- **FR-008**: establecimiento no reconocido → aviso al principio + botón "Dar de alta
  establecimiento" (`createprovider:{ticketId}`, reutiliza
  `domain::providers::create_from_ticket`, nuevo en esta ronda).
- **FR-009**: solo documentos `backup_*.zip` se aceptan como copia de seguridad — cualquier otro
  se rechaza; el bot nunca restaura por sí mismo, solo guarda el fichero
  (`domain::backups::resolve_backup_dir`, promovido a `pub(crate)`).

## Success Criteria

- **SC-001**: ningún usuario no registrado puede crear un ticket ni disparar procesado alguno.
- **SC-002**: ninguna acción del bot produce una excepción no controlada — todo camino de error
  tiene una respuesta explícita (verificado con tests exhaustivos de
  `domain::telegram`/`resolve_callback_response`, que cubren callback ausente, malformado, ticket
  inexistente y acción desconocida).

## Dependencies

- `specs/031-agent-ticket-capture-vision` (disparador de `process_ticket`, ahora real).
- `specs/019-agent-member-management` (`get_by_telegram_id`, nuevo en esta ronda).
- `specs/020-agent-providers-locations` (`create_from_ticket`, nuevo en esta ronda).
- `specs/028-agent-backups` (`resolve_backup_dir`, promovido a `pub(crate)`).
- `specs/022-agent-settings` (`Telegram:BotToken`, releído cada iteración del bucle — hot-reload
  sin reiniciar el proceso, mismo criterio que `TelegramBotManager`).

## Evidence

- `agent/src/telegram/api.rs` (cliente HTTP crudo), `agent/src/telegram/poller.rs` (bucle +
  handlers).
- `agent/src/domain/telegram.rs` (lógica pura: escapado, resumen, parseo de callback, validación
  de nombre de fichero — 12 tests).
- `agent/src/domain/providers.rs::create_from_ticket` (6 tests nuevos),
  `agent/src/domain/members.rs::get_by_telegram_id` (2 tests nuevos).
- `src/GastosFamiliares.Infrastructure/Services/TelegramMessageHandler.cs`,
  `TelegramBotManager.cs`, `TelegramBackgroundService.cs`, `TelegramBotClientWrapper.cs`
  (baseline .NET).
