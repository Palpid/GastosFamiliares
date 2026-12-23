# Data Model: Subida automática de la copia de seguridad diaria a Telegram

Sin entidades de datos nuevas ni migraciones — reutiliza `Backup:TelegramChannelId` (ya existente,
`specs/028`) y `Telegram:BotToken` (ya existente, `specs/032`) de `domain::settings`.

## `TelegramApi::send_document` (nuevo método, `agent/src/telegram/api.rs`)

```rust
/// Sube `bytes` como documento al chat/canal `chat_id` (Bot API `sendDocument`,
/// multipart/form-data — a diferencia del resto de la API, JSON puro).
pub async fn send_document(
    &self,
    chat_id: i64,
    filename: &str,
    bytes: Vec<u8>,
) -> Result<(), String>
```

## `resolve_telegram_upload_target` / `upload_backup_to_telegram` (nuevas, `backups.rs`)

**Actualizado tras la implementación** (ver research.md, Decisión 2 revisada): NO existe una
única función `try_upload_to_telegram` — se divide en dos, precisamente para que `&Connection`
nunca cruce un `.await` (`rusqlite::Connection` es `Send` pero no `Sync`):

```rust
/// Síncrona — resuelve a qué canal (si alguno) y con qué token subir, sin cruzar ningún `.await`.
pub(crate) fn resolve_telegram_upload_target(
    conn: &Connection,
    filename: &str,
) -> Option<(i64, String)>

/// Asíncrona — SIN `&Connection` en su firma a propósito. Best-effort: nunca propaga error.
pub(crate) async fn upload_backup_to_telegram(
    channel_id: i64,
    bot_token: String,
    filename: String,
    path: PathBuf,
)
```

## `create_backup` (existente, SIN cambio de firma)

```rust
// Sin cambios respecto a antes de esta spec — se queda síncrona (research.md, Decisión 2):
pub fn create_backup(conn: &Connection, data_dir: &Path) -> Result<BackupInfo, DomainError>
```

Cada llamador, tras un `Ok(info)`, encadena él mismo `resolve_telegram_upload_target` +
`upload_backup_to_telegram(...).await` — ver `run_daily_loop` y
`rpc::dispatch::handle_backup_route` (`BackupRoute::Trigger`).
