//! Bucle en segundo plano de long-polling (`specs/032-agent-telegram-bot`) — mismo patrón que
//! `domain::periodic_expenses::run_hourly_loop`/`domain::backups::run_daily_loop`: `tokio::spawn`
//! desde `main.rs` con su propia conexión SQLite (WAL-safe, no comparte la del bucle de red con
//! el control plane). Equivalente a `TelegramBackgroundService` + `TelegramMessageHandler`.

use super::api::{TelegramApi, Update};
use crate::domain;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DB_FILE_NAME: &str = "gastos-agent.sqlite";
/// Espera entre iteraciones sin token configurado o tras un error de red — mismo valor que
/// `TelegramBackgroundService` (2s sin token, 5s tras error; aquí unificado a 2s, con backoff
/// solo en el propio error de `getUpdates`, ver más abajo).
const IDLE_DELAY: Duration = Duration::from_secs(2);
const ERROR_DELAY: Duration = Duration::from_secs(5);

pub async fn run_polling_loop(data_dir: PathBuf) {
    let db_path = data_dir.join(DB_FILE_NAME);
    let content_root = std::env::current_dir().unwrap_or_default();
    let mut offset: Option<i64> = None;

    loop {
        let conn = match rusqlite::Connection::open(&db_path) {
            Ok(c) => c,
            Err(e) => {
                tracing::error!(error = %e, "Telegram: no se pudo abrir la conexión SQLite");
                tokio::time::sleep(ERROR_DELAY).await;
                continue;
            }
        };

        let token = match domain::settings::get_one(&conn, "Telegram:BotToken") {
            Ok(Some(t)) if !t.trim().is_empty() => t,
            Ok(_) => {
                tracing::debug!("Telegram: BotToken no configurado, bot en pausa");
                tokio::time::sleep(IDLE_DELAY).await;
                continue;
            }
            Err(e) => {
                tracing::error!(error = ?e, "Telegram: no se pudieron leer los ajustes");
                tokio::time::sleep(ERROR_DELAY).await;
                continue;
            }
        };

        // Se descarta `conn` aquí a propósito: su único uso en esta iteración era leer el
        // token, ya terminado — no queda viva a través del `.await` de `get_updates` (necesario
        // para que el futuro completo de este bucle sea `Send`, ver la nota en `handle_update`).
        drop(conn);

        let api = TelegramApi::new(&token);
        match api.get_updates(offset).await {
            Ok(updates) => {
                for update in updates {
                    offset = Some(update.update_id + 1);
                    // Una conexión nueva por update (no una compartida entre todos los de este
                    // lote): `handle_update` la necesita **por valor**, mismo motivo que
                    // `domain::vision_processing::process_ticket` — ver su comentario.
                    let update_conn = match rusqlite::Connection::open(&db_path) {
                        Ok(c) => c,
                        Err(e) => {
                            tracing::error!(error = %e, "Telegram: no se pudo abrir la conexión SQLite para el update");
                            continue;
                        }
                    };
                    handle_update(update_conn, &content_root, &data_dir, &api, update).await;
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "Telegram: error consultando actualizaciones");
                tokio::time::sleep(ERROR_DELAY).await;
            }
        }
    }
}

/// Nunca hace panic ni deja escapar un error al bucle — SC-002: "ninguna acción del bot produce
/// una excepción no controlada visible al usuario".
///
/// Recibe `conn` **por valor**: la ruta de la foto usa `conn` antes y después de dos `.await`
/// (descarga de la imagen) — `rusqlite::Connection` es `Send` pero no `Sync`, así que una
/// referencia `&Connection` viva a los dos lados de un `.await` rompería `Send` en este futuro,
/// que sí necesita serlo porque el bucle que lo llama corre dentro de un `tokio::spawn` (ver
/// `run_polling_loop` en `main.rs`). Mismo razonamiento que
/// `domain::vision_processing::process_ticket`.
async fn handle_update(
    conn: rusqlite::Connection,
    content_root: &Path,
    data_dir: &Path,
    api: &TelegramApi,
    update: Update,
) {
    if let Some(callback) = update.callback_query {
        // Resuelto en una función síncrona (`resolve_callback_response`) — ver su comentario:
        // `Connection` nunca aparece en la firma de una función `async` en esta ruta spawneada.
        let response_text = resolve_callback_response(&conn, callback.data.as_deref());
        let _ = api
            .answer_callback_query(&callback.id, &response_text)
            .await;
        return;
    }

    let Some(message) = update.message else {
        return;
    };
    let chat_id = message.chat.id;

    if let Some(document) = &message.document {
        handle_document(
            conn,
            data_dir,
            api,
            chat_id,
            message.from.as_ref(),
            document,
        )
        .await;
        return;
    }

    let Some(photos) = message.photo.filter(|p| !p.is_empty()) else {
        let _ = api
            .send_message(chat_id, "📸 Envía una foto de tu ticket para registrarla.")
            .await;
        return;
    };

    let Some(telegram_user) = &message.from else {
        let _ = api
            .send_message(chat_id, "⛔ No se pudo identificar tu usuario de Telegram.")
            .await;
        return;
    };

    let member = match domain::members::get_by_telegram_id(&conn, telegram_user.id) {
        Ok(Some(m)) => m,
        Ok(None) => {
            tracing::warn!(
                telegram_user_id = telegram_user.id,
                "Usuario de Telegram no autorizado rechazado"
            );
            let _ = api
                .send_message(
                    chat_id,
                    "⛔ No estás autorizado para usar este bot. Contacta con el administrador.",
                )
                .await;
            return;
        }
        Err(e) => {
            tracing::error!(error = ?e, "Telegram: fallo consultando miembro por telegram_id");
            let _ = api
                .send_message(chat_id, "❌ Error interno. Intenta de nuevo.")
                .await;
            return;
        }
    };

    // FR-003: la foto de mayor resolución es siempre la última del array (orden ascendente de
    // Telegram).
    let largest = photos.last().expect("non-empty por el filter anterior");
    let file_path = match api.get_file_path(&largest.file_id).await {
        Ok(Some(p)) => p,
        _ => {
            let _ = api
                .send_message(
                    chat_id,
                    "❌ No se pudo descargar la imagen. Intenta de nuevo.",
                )
                .await;
            return;
        }
    };
    let bytes = match api.download_file(&file_path).await {
        Ok(b) => b,
        Err(_) => {
            let _ = api
                .send_message(
                    chat_id,
                    "❌ No se pudo descargar la imagen. Intenta de nuevo.",
                )
                .await;
            return;
        }
    };

    let uploads_dir = content_root.join("uploads").join("tickets");
    if std::fs::create_dir_all(&uploads_dir).is_err() {
        let _ = api
            .send_message(
                chat_id,
                "❌ No se pudo guardar la imagen. Intenta de nuevo.",
            )
            .await;
        return;
    }
    let filename = format!("{}.jpg", uuid::Uuid::new_v4());
    if std::fs::write(uploads_dir.join(&filename), &bytes).is_err() {
        let _ = api
            .send_message(
                chat_id,
                "❌ No se pudo guardar la imagen. Intenta de nuevo.",
            )
            .await;
        return;
    }
    let image_path = format!("uploads/tickets/{filename}");

    let today = {
        let now = time::OffsetDateTime::now_utc();
        format!(
            "{:04}-{:02}-{:02}",
            now.year(),
            now.month() as u8,
            now.day()
        )
    };

    let ticket_id = match domain::tickets::create_pending(&conn, &image_path, member.id, &today) {
        Ok(id) => id,
        Err(e) => {
            tracing::error!(error = ?e, "Telegram: fallo creando ticket Pending");
            let _ = api
                .send_message(
                    chat_id,
                    "❌ No se pudo registrar el ticket. Intenta de nuevo.",
                )
                .await;
            return;
        }
    };

    tracing::info!(ticket_id, telegram_user_id = telegram_user.id, member = %member.name, "Ticket creado desde Telegram");

    let _ = api
        .send_message(
            chat_id,
            &format!(
                "✅ Ticket recibido y registrado, {}. Procesando...",
                domain::telegram::escape_markdown(&member.name)
            ),
        )
        .await;

    // FR-004: el procesado de IA nunca bloquea el bucle de actualizaciones — se dispara en
    // segundo plano, con su propia conexión SQLite (esta tarea sobrevive a la iteración actual
    // del bucle).
    let base64_image = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
    let api_clone = api.clone();
    let db_path = data_dir.join(DB_FILE_NAME);
    tokio::spawn(async move {
        process_and_send_summary(&db_path, &api_clone, chat_id, ticket_id, &base64_image).await;
    });
}

async fn process_and_send_summary(
    db_path: &Path,
    api: &TelegramApi,
    chat_id: i64,
    ticket_id: i64,
    base64_image: &str,
) {
    let conn = match rusqlite::Connection::open(db_path) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(error = %e, ticket_id, "Telegram: fallo abriendo conexión para procesado en segundo plano");
            return;
        }
    };

    let config = match domain::vision_processing::resolve_config(&conn) {
        Ok(c) => c,
        Err(e) => {
            let _ = api
                .send_message(
                    chat_id,
                    &format!(
                        "❌ Error al procesar el ticket: {}",
                        describe_domain_error(&e)
                    ),
                )
                .await;
            return;
        }
    };

    let result =
        match domain::vision_processing::process_ticket(conn, ticket_id, base64_image, &config)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                tracing::error!(error = ?e, ticket_id, "Telegram: fallo en process_ticket");
                let _ = api
                    .send_message(chat_id, "❌ No se pudo procesar el ticket.")
                    .await;
                return;
            }
        };

    if let Some(error_message) = &result.error_message {
        let _ = api
            .send_message(
                chat_id,
                &format!("❌ Error al procesar el ticket: {error_message}"),
            )
            .await;
        return;
    }

    let Some(extraction) = &result.extraction else {
        let _ = api
            .send_message(chat_id, "❌ No se pudo extraer información del ticket.")
            .await;
        return;
    };

    let (text, buttons) = domain::telegram::build_summary(&domain::telegram::SummaryInput {
        ticket_id,
        extraction,
        is_duplicate: result.is_duplicate,
        provider_linked: result.provider_linked,
    });

    tracing::info!(
        ticket_id,
        lines = extraction.lines.len(),
        total = extraction.total,
        "Resumen de ticket enviado por Telegram"
    );

    let _ = api
        .send_message_with_keyboard(chat_id, &text, &buttons)
        .await;
}

fn describe_domain_error(e: &domain::tickets::DomainError) -> String {
    match e {
        domain::tickets::DomainError::NotFound => "recurso no encontrado".to_string(),
        domain::tickets::DomainError::Validation(msg) => msg.clone(),
        domain::tickets::DomainError::Conflict(msg) => msg.clone(),
        domain::tickets::DomainError::Internal(_) => "error interno".to_string(),
    }
}

/// Todo el trabajo con `conn` vive en esta función **síncrona** (sin `.await`), a propósito: si
/// `&Connection` apareciera en la firma de una función `async` en esta ruta, el propio parámetro
/// pasaría a formar parte del tipo del futuro generado — y ese tipo debe ser `Send` porque esta
/// ruta cuelga de `tokio::spawn` (`run_polling_loop`). Devolviendo un `String` ya resuelto, la
/// función `async` que lo envuelve (`handle_callback_query`) nunca menciona `Connection`.
fn resolve_callback_response(conn: &rusqlite::Connection, data: Option<&str>) -> String {
    let Some(data) = data else {
        return "❌ Datos de callback inválidos.".to_string();
    };

    let Some((action, ticket_id)) = domain::telegram::parse_callback_data(data) else {
        tracing::warn!(data, "Callback de Telegram malformado");
        return "❌ Datos de callback inválidos.".to_string();
    };

    let outcome: Result<String, domain::tickets::DomainError> = match action.as_str() {
        "validate" => domain::tickets::update_validation_status(conn, ticket_id, "Valid")
            .map(|_| "✅ Ticket validado.".to_string()),
        "reject" => domain::tickets::update_validation_status(conn, ticket_id, "Invalid")
            .map(|_| "❌ Ticket rechazado.".to_string()),
        "review" => domain::tickets::update_validation_status(conn, ticket_id, "NeedsReview")
            .map(|_| "🔄 Ticket marcado para revisión.".to_string()),
        "createprovider" => domain::providers::create_from_ticket(conn, ticket_id)
            .map(|p| format!("🏪 «{}» dado de alta y vinculado al ticket.", p.name)),
        other => {
            tracing::warn!(action = other, ticket_id, "Acción de callback desconocida");
            Ok(format!("❓ Acción desconocida: {other}"))
        }
    };

    match outcome {
        Ok(text) => text,
        Err(domain::tickets::DomainError::NotFound) => {
            tracing::warn!(ticket_id, "Callback sobre ticket inexistente");
            "❌ Ticket no encontrado.".to_string()
        }
        Err(e) => {
            tracing::error!(error = ?e, ticket_id, action, "Error procesando callback");
            "❌ Error al procesar la acción.".to_string()
        }
    }
}

/// FR-009: solo descarga/almacena ficheros de copia de seguridad con el patrón esperado —
/// nunca ejecuta una restauración por sí mismo.
/// Recibe `conn` por valor por el mismo motivo que `handle_update` — usa la conexión antes y
/// después de los `.await` de descarga del fichero.
async fn handle_document(
    conn: rusqlite::Connection,
    data_dir: &Path,
    api: &TelegramApi,
    chat_id: i64,
    telegram_user: Option<&super::api::User>,
    document: &super::api::Document,
) {
    let Some(telegram_user) = telegram_user else {
        let _ = api
            .send_message(chat_id, "⛔ No se pudo identificar tu usuario de Telegram.")
            .await;
        return;
    };

    let member = match domain::members::get_by_telegram_id(&conn, telegram_user.id) {
        Ok(Some(m)) => m,
        _ => {
            tracing::warn!(
                telegram_user_id = telegram_user.id,
                "Usuario de Telegram no autorizado rechazado (documento)"
            );
            let _ = api
                .send_message(
                    chat_id,
                    "⛔ No estás autorizado para usar este bot. Contacta con el administrador.",
                )
                .await;
            return;
        }
    };

    let filename = document.file_name.as_deref().unwrap_or_default();
    if !domain::telegram::is_valid_backup_filename(filename) {
        let _ = api
            .send_message(
                chat_id,
                "📎 Solo puedo procesar copias de seguridad (backup_*.zip). Para tickets, envía una foto.",
            )
            .await;
        return;
    }

    let file_path = match api.get_file_path(&document.file_id).await {
        Ok(Some(p)) => p,
        _ => {
            let _ = api
                .send_message(
                    chat_id,
                    "❌ No se pudo descargar el archivo. Intenta de nuevo.",
                )
                .await;
            return;
        }
    };
    let bytes = match api.download_file(&file_path).await {
        Ok(b) => b,
        Err(_) => {
            let _ = api
                .send_message(
                    chat_id,
                    "❌ No se pudo descargar el archivo. Intenta de nuevo.",
                )
                .await;
            return;
        }
    };

    let backup_dir = match domain::backups::resolve_backup_dir(&conn, data_dir) {
        Ok(d) => d,
        Err(_) => {
            let _ = api
                .send_message(
                    chat_id,
                    "❌ No se pudo guardar el archivo. Intenta de nuevo.",
                )
                .await;
            return;
        }
    };
    if std::fs::create_dir_all(&backup_dir).is_err()
        || std::fs::write(backup_dir.join(filename), &bytes).is_err()
    {
        let _ = api
            .send_message(
                chat_id,
                "❌ No se pudo guardar el archivo. Intenta de nuevo.",
            )
            .await;
        return;
    }

    tracing::info!(filename, member = %member.name, "Backup recibido por Telegram");

    let _ = api
        .send_message(
            chat_id,
            &format!(
                "✅ Copia de seguridad «{}» recibida. Puedes restaurarla desde el backoffice → Configuración → Copias de seguridad.",
                domain::telegram::escape_markdown(filename)
            ),
        )
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn_with_schema() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn
    }

    #[test]
    fn resolve_callback_response_datos_ausentes_fr005() {
        let conn = conn_with_schema();
        assert_eq!(
            resolve_callback_response(&conn, None),
            "❌ Datos de callback inválidos."
        );
    }

    #[test]
    fn resolve_callback_response_malformado_fr005() {
        let conn = conn_with_schema();
        assert_eq!(
            resolve_callback_response(&conn, Some("sin-dos-puntos")),
            "❌ Datos de callback inválidos."
        );
    }

    #[test]
    fn resolve_callback_response_ticket_inexistente() {
        let conn = conn_with_schema();
        assert_eq!(
            resolve_callback_response(&conn, Some("validate:999")),
            "❌ Ticket no encontrado."
        );
    }

    #[test]
    fn resolve_callback_response_accion_desconocida_fr005() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total) VALUES ('T', '2026-08-25', 10)",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        assert_eq!(
            resolve_callback_response(&conn, Some(&format!("weird:{id}"))),
            "❓ Acción desconocida: weird"
        );
    }

    #[test]
    fn resolve_callback_response_validate_actualiza_estado() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total) VALUES ('T', '2026-08-25', 10)",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();

        let response = resolve_callback_response(&conn, Some(&format!("validate:{id}")));
        assert_eq!(response, "✅ Ticket validado.");

        let status: String = conn
            .query_row(
                "SELECT validation_status FROM tickets WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "Valid");
    }
}
