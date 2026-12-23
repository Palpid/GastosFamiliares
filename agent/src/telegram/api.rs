//! Cliente HTTP crudo de la API de Bots de Telegram (`specs/032-agent-telegram-bot`) — sin
//! ninguna librería de terceros (research.md): son 5 llamadas REST simples, y ya tenemos
//! `reqwest` desde `specs/030-agent-ai-vision-text-services`. Equivalente a
//! `TelegramBotClientWrapper` (que envuelve la librería `Telegram.Bot` en .NET), pero sin esa
//! dependencia — FR-015, un binario único sin runtimes externos.

use serde::{Deserialize, Serialize};
use std::time::Duration;

const LONG_POLL_TIMEOUT_SECS: u64 = 30;
/// Margen sobre el timeout de long-polling de Telegram para el propio cliente HTTP — si Telegram
/// tarda justo los 30s en responder "sin novedades", el cliente no debe cortar la petición antes.
const HTTP_TIMEOUT: Duration = Duration::from_secs(LONG_POLL_TIMEOUT_SECS + 10);

#[derive(Debug, Deserialize)]
pub struct Update {
    pub update_id: i64,
    pub message: Option<Message>,
    pub callback_query: Option<CallbackQuery>,
}

#[derive(Debug, Deserialize)]
pub struct Message {
    pub chat: Chat,
    pub from: Option<User>,
    pub photo: Option<Vec<PhotoSize>>,
    pub document: Option<Document>,
}

#[derive(Debug, Deserialize)]
pub struct Chat {
    pub id: i64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct User {
    pub id: i64,
}

#[derive(Debug, Deserialize)]
pub struct PhotoSize {
    pub file_id: String,
}

#[derive(Debug, Deserialize)]
pub struct Document {
    pub file_id: String,
    #[serde(default)]
    pub file_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    pub id: String,
    #[serde(default)]
    pub data: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TelegramResponse<T> {
    ok: bool,
    // Sin `#[serde(default)]`: en un struct no genérico bastaría (`Option<T>` ya acepta un campo
    // ausente sin la anotación), pero con `T` genérico añadirla fuerza a `serde_derive` a exigir
    // `T: Default` en el `impl Deserialize`, que no todos los `T` de esta API cumplen.
    result: Option<T>,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FileInfo {
    #[serde(default)]
    file_path: Option<String>,
}

#[derive(Clone)]
pub struct TelegramApi {
    token: String,
    http: reqwest::Client,
}

impl TelegramApi {
    pub fn new(token: &str) -> Self {
        Self {
            token: token.to_string(),
            http: reqwest::Client::builder()
                .timeout(HTTP_TIMEOUT)
                .build()
                .expect("cliente HTTP de Telegram"),
        }
    }

    fn api_url(&self, method: &str) -> String {
        format!("https://api.telegram.org/bot{}/{method}", self.token)
    }

    async fn call<T: for<'de> Deserialize<'de>>(
        &self,
        method: &str,
        body: &impl Serialize,
    ) -> Result<T, String> {
        let response = self
            .http
            .post(self.api_url(method))
            .json(body)
            .send()
            .await
            .map_err(|e| format!("Telegram API ({method}) request failed: {e}"))?;

        let parsed: TelegramResponse<T> = response
            .json()
            .await
            .map_err(|e| format!("Telegram API ({method}) invalid response: {e}"))?;

        if !parsed.ok {
            return Err(format!(
                "Telegram API ({method}) error: {}",
                parsed.description.unwrap_or_default()
            ));
        }
        parsed
            .result
            .ok_or_else(|| format!("Telegram API ({method}) empty result"))
    }

    /// Long-polling — `offset` es el `update_id` del siguiente update a consumir (FR-004, mismo
    /// protocolo que `TelegramBackgroundService`: `offset = update.Id + 1` tras cada lote).
    pub async fn get_updates(&self, offset: Option<i64>) -> Result<Vec<Update>, String> {
        self.call(
            "getUpdates",
            &serde_json::json!({ "offset": offset, "timeout": LONG_POLL_TIMEOUT_SECS }),
        )
        .await
    }

    pub async fn get_file_path(&self, file_id: &str) -> Result<Option<String>, String> {
        let info: FileInfo = self
            .call("getFile", &serde_json::json!({ "file_id": file_id }))
            .await?;
        Ok(info.file_path)
    }

    pub async fn download_file(&self, file_path: &str) -> Result<Vec<u8>, String> {
        let url = format!(
            "https://api.telegram.org/file/bot{}/{file_path}",
            self.token
        );
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Telegram file download failed: {e}"))?;
        response
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("Telegram file download failed: {e}"))
    }

    pub async fn send_message(&self, chat_id: i64, text: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .call(
                "sendMessage",
                &serde_json::json!({ "chat_id": chat_id, "text": text, "parse_mode": "Markdown" }),
            )
            .await?;
        Ok(())
    }

    /// FR-005: un único teclado inline en una fila, un botón por acción — mismo layout que
    /// `new InlineKeyboardMarkup(buttons)` en .NET.
    pub async fn send_message_with_keyboard(
        &self,
        chat_id: i64,
        text: &str,
        buttons: &[(String, String)],
    ) -> Result<(), String> {
        let row: Vec<serde_json::Value> = buttons
            .iter()
            .map(|(label, data)| serde_json::json!({ "text": label, "callback_data": data }))
            .collect();
        let _: serde_json::Value = self
            .call(
                "sendMessage",
                &serde_json::json!({
                    "chat_id": chat_id,
                    "text": text,
                    "parse_mode": "Markdown",
                    "reply_markup": { "inline_keyboard": [row] },
                }),
            )
            .await?;
        Ok(())
    }

    /// specs/035-agent-telegram-backup-upload: sube `bytes` como documento al chat/canal
    /// `chat_id` — a diferencia del resto de esta API (JSON puro vía `call`), `sendDocument`
    /// exige `multipart/form-data` (research.md, Decisión 1), así que construye la petición
    /// directamente en vez de reutilizar `call`.
    pub async fn send_document(
        &self,
        chat_id: i64,
        filename: &str,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        let part = reqwest::multipart::Part::bytes(bytes).file_name(filename.to_string());
        let form = reqwest::multipart::Form::new()
            .text("chat_id", chat_id.to_string())
            .part("document", part);

        let response = self
            .http
            .post(self.api_url("sendDocument"))
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("Telegram API (sendDocument) request failed: {e}"))?;

        let parsed: TelegramResponse<serde_json::Value> = response
            .json()
            .await
            .map_err(|e| format!("Telegram API (sendDocument) invalid response: {e}"))?;

        if !parsed.ok {
            return Err(format!(
                "Telegram API (sendDocument) error: {}",
                parsed.description.unwrap_or_default()
            ));
        }
        Ok(())
    }

    pub async fn answer_callback_query(
        &self,
        callback_query_id: &str,
        text: &str,
    ) -> Result<(), String> {
        let _: serde_json::Value = self
            .call(
                "answerCallbackQuery",
                &serde_json::json!({ "callback_query_id": callback_query_id, "text": text }),
            )
            .await?;
        Ok(())
    }
}
