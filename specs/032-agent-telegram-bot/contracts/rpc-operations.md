# Contrato: `specs/032-agent-telegram-bot`

No expone operaciones RPC — es un bucle en segundo plano (`crate::telegram::poller::run_polling_loop`,
lanzado con `tokio::spawn` desde `main.rs`) que consume la Bot API de Telegram directamente, igual
que `TelegramBackgroundService` en .NET.

## Configuración (vía `domain::settings`, ya genérico desde `specs/022`)

- `Telegram:BotToken` — si está vacío/ausente, el bot queda en pausa (reintenta cada 2s) sin
  fallar el arranque del agente, igual que `specs/015` FR-005.

## Flujo (equivalente a `TelegramMessageHandler`)

1. **Foto recibida** de un miembro autorizado → `domain::tickets::create_pending` + ack inmediato
   + `domain::vision_processing::process_ticket` en segundo plano → resumen con botones.
2. **Callback** (`validate:{id}` / `reject:{id}` / `review:{id}` / `createprovider:{id}`) →
   `answerCallbackQuery` con el resultado.
3. **Documento** `backup_*.zip` de un miembro autorizado → se guarda en el directorio de backups
   configurado; cualquier otro documento se rechaza.
4. **Usuario no autorizado** (sin `telegram_id` registrado) → rechazo explícito, nada se crea.
