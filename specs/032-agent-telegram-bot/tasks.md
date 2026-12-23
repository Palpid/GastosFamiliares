# Tasks: Bot de Telegram en el agente remoto

- [x] T001 `crate::telegram::api`: cliente HTTP crudo de la Bot API (`getUpdates`, `getFile`,
  descarga, `sendMessage` [con y sin teclado inline], `answerCallbackQuery`) — sin librería de
  terceros, sobre `reqwest`.
- [x] T002 `domain::telegram`: `escape_markdown`, `parse_callback_data`,
  `is_valid_backup_filename`, `build_summary` (tabla de ancho fijo, aviso de duplicado,
  establecimiento no reconocido) — 12 tests.
- [x] T003 `domain::members::get_by_telegram_id` (control de acceso, FR-001) — 2 tests.
- [x] T004 `domain::providers::create_from_ticket` (alta en un tap desde los campos `Detected*`,
  FR-008) — 6 tests.
- [x] T005 `domain::backups::resolve_backup_dir` promovido a `pub(crate)` para la recepción de
  backups (FR-009).
- [x] T006 `domain::vision_processing::process_ticket`: cambiado a recibir `Connection` por valor
  (no `&Connection`) para poder ejecutarse dentro de un `tokio::spawn` — ver spec.md "diseño
  obligado por Send". Actualizados los dos llamadores (`rpc::dispatch`, `crate::telegram::poller`).
- [x] T007 `crate::telegram::poller`: `run_polling_loop` (releee `Telegram:BotToken` cada
  iteración, hot-reload), `handle_update`/`handle_document` (conexión por valor),
  `resolve_callback_response` (función síncrona, nunca expone `Connection` en una firma `async`)
  — 5 tests.
- [x] T008 `tokio::spawn(telegram::poller::run_polling_loop(...))` en `main.rs`.
- [x] T009 `cargo test`/`clippy`/`fmt` limpios (217 tests, 25 nuevos desde `specs/031`).
- [x] T010 `dotnet test` — no regresión (spec agent-only).
- [ ] T011 Validación en vivo — diferida junto con `specs/029`, `specs/030` y `specs/031`
  (decisión explícita del usuario, "finaliza, luego las probamos todas"). Necesitará un
  `Telegram:BotToken` real de un bot de prueba y un chat autorizado (miembro con `telegram_id`
  configurado) para el camino feliz de extremo a extremo.
