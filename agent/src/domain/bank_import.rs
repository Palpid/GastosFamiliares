//! Importación de extractos bancarios (`specs/024-agent-bank-import`): parseo CSV simplificado
//! (research.md R1), lotes/registros, revisión con detección de duplicados (FR-003) y
//! confirmación que genera tickets con reparto (FR-004–FR-009).

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

#[cfg(test)]
const PERCENTAGE_TOLERANCE: f64 = 0.01;

// --- DTOs ----------------------------------------------------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BankStatementImportResponse {
    pub id: i64,
    pub bank_account_id: i64,
    pub file_name: String,
    pub import_date: String,
    pub status: String,
    pub record_count: i64,
    pub bank_name: Option<String>,
    pub account_number: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BankStatementRecordResponse {
    pub id: i64,
    pub bank_statement_import_id: i64,
    pub transaction_date: String,
    pub value_date: Option<String>,
    pub description: Option<String>,
    pub amount: f64,
    pub balance: Option<f64>,
    pub status: String,
    pub import_hash: Option<String>,
    // specs/039-advanced-bank-reconciliation
    pub movement_type: String,
    pub lifecycle_status: String,
    pub superseded_by_record_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadRequest {
    pub bank_id: i64,
    pub bank_account_id: i64,
    pub file_name: String,
    pub content_base64: String,
    #[serde(default)]
    pub imported_by_member_id: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ImportReviewMember {
    pub member_id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ImportReviewRecord {
    pub id: i64,
    pub transaction_date: String,
    pub description: Option<String>,
    pub amount: f64,
    pub balance: Option<f64>,
    pub status: String,
    pub is_duplicate: bool,
    pub duplicate_of_record_id: Option<i64>,
    pub is_income: bool,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ImportReviewResponse {
    pub import_id: i64,
    pub bank_name: String,
    pub account_number: Option<String>,
    pub records: Vec<ImportReviewRecord>,
    pub account_members: Vec<ImportReviewMember>,
    pub imported_by_member_id: Option<i64>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmImportRequest {
    #[serde(default)]
    pub confirmed_record_ids: Vec<i64>,
    #[serde(default)]
    pub rejected_record_ids: Vec<i64>,
    #[serde(default)]
    pub income_recipient_member_ids: HashMap<String, i64>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmImportResponse {
    pub tickets_created: i64,
    pub duplicates_skipped: i64,
    pub rejected: i64,
}

// --- Aprendizaje de formato de extracto vía IA (specs/052-net-retirement-and-landing-routing T02)
// -------------------------------------------------------------------------------------------------
//
// Puerto de `StatementFormatUseCases`/`IStatementFormatService` (.NET): único gap funcional real
// identificado al mapear paridad .NET → Rust para el retiro del backend legacy. Un banco con un
// layout de extracto propio (no el CSV fijo de 3-4 columnas de `parse_csv`) se "aprende" una vez
// pasando una muestra a un LLM (reutilizando `ai_providers::TEXT_PROVIDERS`, HTTP u adaptador CLI
// `claude-code-cli` según catálogo — mismo patrón que `vision_processing::resolve_config`/
// `analyze_image_cli`, sin repetirlo 1:1); el resultado se persiste en `banks.file_helpers_config`
// (columna ya existente desde V9, sin migración nueva) como JSON. Los siguientes extractos de ESE
// banco se parsean con `parse_with_learned_format` sin volver a invocar al LLM — `upload()` decide
// entre esta función y la fija `parse_csv` según si el banco ya tiene config aprendida.

fn default_statement_delimiter() -> String {
    ";".to_string()
}

fn default_true_value() -> bool {
    true
}

fn default_statement_encoding() -> String {
    "utf-8".to_string()
}

fn default_statement_decimal_separator() -> String {
    ",".to_string()
}

fn default_statement_column_type() -> String {
    "String".to_string()
}

/// Mapeo de una columna del CSV a un campo estándar de extracto (`TransactionDate`, `ValueDate`,
/// `Description`, `Amount`, `Balance`) — puerto de `StatementFormatColumn` (.NET), mismos campos.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatementFormatColumn {
    /// Nombre PascalCase del campo estándar al que mapea (p. ej. "TransactionDate", "Amount").
    pub name: String,
    #[serde(default = "default_statement_column_type")]
    pub r#type: String,
    /// Posición de la columna en el CSV, base-cero.
    pub index: usize,
    /// Patrón de fecha (p. ej. "dd/MM/yyyy") para columnas de tipo DateTime. `None` para el resto.
    #[serde(default)]
    pub format: Option<String>,
}

/// Resultado de analizar el formato de un extracto bancario vía IA — puerto de
/// `StatementFormatResult` (.NET), mismos campos/semántica. Serializado tal cual a
/// `banks.file_helpers_config` (JSON) para reutilizarse sin IA en futuras subidas.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatementFormatResult {
    #[serde(default = "default_statement_delimiter")]
    pub delimiter: String,
    #[serde(default)]
    pub skip_lines: usize,
    #[serde(default = "default_true_value")]
    pub has_headers: bool,
    #[serde(default = "default_statement_encoding")]
    pub encoding: String,
    #[serde(default = "default_statement_decimal_separator")]
    pub decimal_separator: String,
    #[serde(default)]
    pub has_quotes: bool,
    #[serde(default)]
    pub columns: Vec<StatementFormatColumn>,
    #[serde(default)]
    pub account_number_line: Option<i64>,
    #[serde(default)]
    pub account_number_position: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearnFormatRequest {
    /// Muestra del extracto (igual convención que `UploadRequest::content_base64`).
    pub content_base64: String,
}

/// Proveedor de IA de texto resuelto para el aprendizaje de formato — mismo reparto de
/// responsabilidades que `vision_processing::VisionConfig`, pero sobre `TEXT_PROVIDERS` y las
/// claves de ajustes `StatementFormat:*` (equivalente a `StatementFormat:Provider`/`ApiKey`/
/// `Model`/`BaseUrl` del `StatementFormatServiceProxy` .NET — sin la parte de hot-reload: aquí se
/// resuelve de settings en cada llamada, no hay instancia de adaptador cacheada que recrear).
struct StatementFormatProviderConfig {
    api_key: String,
    model: String,
    base_url: String,
    provider_name: String,
    kind: String,
    command: String,
}

fn resolve_statement_format_config(
    conn: &Connection,
) -> Result<StatementFormatProviderConfig, DomainError> {
    let provider_id = crate::domain::settings::get_one(conn, "StatementFormat:Provider")?
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "groq".to_string());

    let catalog_entry = crate::domain::ai_providers::TEXT_PROVIDERS
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(&provider_id));

    let is_cli = catalog_entry.is_some_and(|e| e.kind.eq_ignore_ascii_case("Cli"));
    let api_key = if is_cli {
        crate::domain::settings::get_one(conn, "StatementFormat:ApiKey")?.unwrap_or_default()
    } else {
        crate::domain::settings::get_one(conn, "StatementFormat:ApiKey")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                DomainError::Validation(
                    "El aprendizaje de formato no está configurado — define \
                     StatementFormat:ApiKey en ajustes."
                        .to_string(),
                )
            })?
    };

    let model = crate::domain::settings::get_one(conn, "StatementFormat:Model")?
        .filter(|s| !s.trim().is_empty())
        .or_else(|| catalog_entry.map(|e| e.model.to_string()))
        .ok_or_else(|| {
            DomainError::Validation(format!(
                "El proveedor '{provider_id}' no está en el catálogo y no se definió \
                 StatementFormat:Model."
            ))
        })?;
    let base_url = crate::domain::settings::get_one(conn, "StatementFormat:BaseUrl")?
        .filter(|s| !s.trim().is_empty())
        .or_else(|| catalog_entry.map(|e| e.base_url.to_string()))
        .ok_or_else(|| {
            DomainError::Validation(format!(
                "El proveedor '{provider_id}' no está en el catálogo y no se definió \
                 StatementFormat:BaseUrl."
            ))
        })?;

    Ok(StatementFormatProviderConfig {
        api_key,
        model,
        base_url,
        provider_name: provider_id,
        kind: catalog_entry
            .map(|e| e.kind.to_string())
            .unwrap_or_else(|| "Http".to_string()),
        command: catalog_entry
            .map(|e| e.command.to_string())
            .unwrap_or_default(),
    })
}

/// Puerto verbatim (idioma/esquema) de `StatementFormatPrompts.BuildSystemPrompt` (.NET).
fn build_statement_format_prompt() -> String {
    r#"Eres un asistente especializado en análisis de formatos de extractos bancarios españoles.

IDIOMA OBLIGATORIO: Las instrucciones están en castellano. Los nombres de campos
del resultado JSON deben estar en camelCase según el esquema indicado; los valores del campo
"name" de cada columna deben estar en PascalCase (inglés).

ANALIZA el texto CSV/delimitado proporcionado y determina:
1. El delimitador usado (punto y coma, coma, tabulador, etc.)
2. Si tiene fila de cabeceras y cuántas líneas saltar antes de los datos
3. La codificación del archivo (utf-8, windows-1252, etc.)
4. El separador decimal usado (coma o punto)
5. Si los campos de texto están entrecomillados
6. El mapeo de cada columna a los campos estándar de un extracto bancario
7. Si hay líneas antes de los datos que contienen el número de cuenta

CAMPOS ESTÁNDAR a detectar (mapea las columnas que existan):
- TransactionDate: Fecha de la operación
- ValueDate: Fecha valor (si existe, si no omitirla)
- Description: Concepto/descripción de la operación
- Amount: Importe (positivo=ingreso, negativo=gasto)
- Balance: Saldo resultante tras la operación (si existe)

TIPOS de datos por columna:
- DateTime: para fechas. Incluye "format" con el patrón (ej: "dd/MM/yyyy")
- Decimal: para importes y saldos
- String: para descripciones y otros textos

Devuelve un objeto JSON con esta estructura EXACTA:
{
  "delimiter": ";",
  "skipLines": 0,
  "hasHeaders": true,
  "encoding": "utf-8",
  "decimalSeparator": ",",
  "hasQuotes": false,
  "columns": [
    { "name": "TransactionDate", "type": "DateTime", "index": 0, "format": "dd/MM/yyyy" },
    { "name": "Description", "type": "String", "index": 3, "format": null },
    { "name": "Amount", "type": "Decimal", "index": 4, "format": null }
  ],
  "accountNumberLine": null,
  "accountNumberPosition": null
}

REGLAS:
- "index" es base-cero (primera columna = 0).
- "skipLines": número de líneas a saltar ANTES de la fila de cabeceras/datos.
- "hasHeaders": true si la primera fila después de saltar líneas contiene nombres de columnas.
- "delimiter": el carácter separador real usado (ej: ";", ",", "\t").
- "decimalSeparator": "," para bancos españoles (formato europeo), "." si el extracto usa formato anglosajón.
- Solo incluye columnas que existan realmente en el CSV. No inventes columnas.
- Si el número de cuenta aparece en una línea antes de los datos, indica "accountNumberLine"
  (base-1) y "accountNumberPosition" (posición del carácter donde empieza).
- "format" para DateTime debe ser un patrón válido tipo .NET (ej: "dd/MM/yyyy", "yyyy-MM-dd").
- Devuelve SIEMPRE JSON válido con este esquema exacto."#
        .to_string()
}

const STATEMENT_FORMAT_HTTP_TIMEOUT: Duration = Duration::from_secs(60);
const STATEMENT_FORMAT_CLI_TIMEOUT: Duration = Duration::from_secs(120);
const STATEMENT_FORMAT_MAX_SAMPLE_LINES: usize = 50;

/// Llama al proveedor de IA de texto activo (HTTP u CLI, según `config.kind`) para analizar una
/// muestra de extracto bancario — mismo contrato de error que `vision_processing::analyze_image`:
/// cualquier fallo vuelve como `Err(String)`, nunca un panic.
async fn analyze_statement_format(
    config: &StatementFormatProviderConfig,
    csv_sample: &str,
) -> Result<StatementFormatResult, String> {
    if config.kind.eq_ignore_ascii_case("Cli") {
        analyze_statement_format_cli(&config.command, csv_sample).await
    } else {
        analyze_statement_format_http(config, csv_sample).await
    }
}

/// Puerto de `OpenAiCompatibleStatementFormatAdapter.AnalyzeFormatAsync` (.NET): mismo endpoint
/// `{baseUrl}/chat/completions`, `response_format: json_object`, `temperature: 0`.
async fn analyze_statement_format_http(
    config: &StatementFormatProviderConfig,
    csv_sample: &str,
) -> Result<StatementFormatResult, String> {
    let client = reqwest::Client::builder()
        .timeout(STATEMENT_FORMAT_HTTP_TIMEOUT)
        .build()
        .map_err(|e| format!("No se pudo construir el cliente HTTP: {e}"))?;

    let system_prompt = build_statement_format_prompt();
    let payload = serde_json::json!({
        "model": config.model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": [{ "type": "text", "text": csv_sample }] }
        ],
        "response_format": { "type": "json_object" },
        "temperature": 0.0,
    });

    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    let response = client
        .post(&url)
        .bearer_auth(&config.api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| {
            format!(
                "Statement format API ({}) request failed: {e}",
                config.provider_name
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!(
            "Statement format API ({}) returned status {}: {body}",
            config.provider_name,
            status.as_u16()
        ));
    }

    let raw: serde_json::Value = response.json().await.map_err(|e| {
        format!(
            "Failed to parse statement format response from {}: {e}",
            config.provider_name
        )
    })?;

    let content = raw
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .ok_or_else(|| {
            format!(
                "Unexpected JSON structure in statement format API response from {}",
                config.provider_name
            )
        })?;

    serde_json::from_str(content).map_err(|e| {
        format!(
            "Failed to parse statement format response from {} as valid StatementFormatResult: {e}. Raw response: {content}",
            config.provider_name
        )
    })
}

/// Puerto de `ClaudeCodeCliStatementFormatAdapter` (.NET): `claude -p "<prompt>" --output-format
/// json` con el contenido embebido en el propio prompt (no hay fichero que leer como en visión).
/// `TEXT_PROVIDERS` solo cataloga `claude-code-cli` como CLI de texto — sin rama `codex-cli` aquí.
async fn analyze_statement_format_cli(
    command: &str,
    csv_sample: &str,
) -> Result<StatementFormatResult, String> {
    let system_prompt = build_statement_format_prompt();
    let prompt =
        format!("{system_prompt}\n\nContenido del extracto bancario a analizar:\n{csv_sample}");
    let args = ["-p", prompt.as_str(), "--output-format", "json"];

    let output = match crate::domain::ai_providers::run_cli(
        command,
        &args,
        STATEMENT_FORMAT_CLI_TIMEOUT,
        None,
    )
    .await
    {
        Ok(o) => o,
        Err(crate::domain::ai_providers::CliRunError::NotFound(msg)) => return Err(msg),
        Err(crate::domain::ai_providers::CliRunError::TimedOut) => {
            return Err(format!(
                "CLI '{command}' timed out after {STATEMENT_FORMAT_CLI_TIMEOUT:?}"
            ))
        }
    };

    if !output.status_success {
        return Err(format!(
            "CLI '{command}' exited with code {}: {}",
            output.exit_code,
            truncate_cli_output(&output.stderr)
        ));
    }

    parse_claude_code_envelope(&output.stdout)
}

fn truncate_cli_output(text: &str) -> String {
    const MAX: usize = 2000;
    if text.chars().count() <= MAX {
        text.to_string()
    } else {
        let truncated: String = text.chars().take(MAX).collect();
        format!("{truncated}… (truncated)")
    }
}

/// Puerto de `ClaudeCodeCliStatementFormatAdapter.ParseClaudeCodeEnvelope`/`ExtractJsonBlock`
/// (.NET) — duplicado deliberado del mismo algoritmo en `vision_processing` (no reutilizable sin
/// tocar ese módulo, fuera del alcance de esta tarea): `claude -p ... --output-format json`
/// envuelve la respuesta en `{"type":"result","is_error":bool,"result":"...texto..."}`, con el
/// JSON real dentro del campo string `result`.
fn parse_claude_code_envelope(envelope_output: &str) -> Result<StatementFormatResult, String> {
    let envelope_json = extract_json_block(envelope_output)
        .ok_or_else(|| "Claude Code CLI no devolvió un envoltorio JSON en stdout.".to_string())?;

    let envelope: serde_json::Value = serde_json::from_str(&envelope_json)
        .map_err(|e| format!("No se pudo parsear el envoltorio como JSON: {e}"))?;

    if envelope
        .get("is_error")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        let error_text = envelope
            .get("result")
            .and_then(|v| v.as_str())
            .unwrap_or("(sin detalle)");
        return Err(format!("Claude Code CLI devolvió un error: {error_text}"));
    }

    let inner_text = envelope
        .get("result")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| envelope_json.clone());

    let result_json = extract_json_block(&inner_text).ok_or_else(|| {
        "El campo 'result' de Claude Code CLI no contenía un bloque JSON.".to_string()
    })?;

    serde_json::from_str(&result_json).map_err(|e| {
        format!(
            "Fallo al deserializar: {e}. Salida: {}",
            truncate_cli_output(&result_json)
        )
    })
}

fn extract_json_block(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(fenced) = extract_fenced_json_block(trimmed) {
        return Some(fenced);
    }
    let start = trimmed.find('{')?;
    let end = trimmed.rfind('}')?;
    if end > start {
        Some(trimmed[start..=end].to_string())
    } else {
        None
    }
}

fn extract_fenced_json_block(text: &str) -> Option<String> {
    const FENCE: &str = "```";
    let start_idx = text.find(FENCE)?;
    let after_open = &text[start_idx + FENCE.len()..];
    let after_open = after_open.strip_prefix("json").unwrap_or(after_open);
    let after_open = after_open.trim_start_matches(['\r', '\n', ' ']);
    let end_idx = after_open.find(FENCE)?;
    let candidate = after_open[..end_idx].trim();
    if candidate.starts_with('{') && candidate.ends_with('}') {
        Some(candidate.to_string())
    } else {
        None
    }
}

fn truncate_sample_lines(content: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = content.split('\n').collect();
    if lines.len() <= max_lines {
        content.to_string()
    } else {
        lines[..max_lines].join("\n")
    }
}

/// Aprende el formato de un extracto bancario vía IA y lo persiste en `banks.file_helpers_config`
/// — puerto de `StatementFormatUseCases.LearnFormatAsync` + `BanksController.LearnFormat` (.NET):
/// decodifica la muestra, la trunca a 50 líneas (mismo límite que ambos adaptadores .NET), llama
/// al proveedor de IA de texto activo, valida el resultado (al menos una columna y un delimitador,
/// igual que el .NET) y lo guarda como JSON. Devuelve el banco actualizado (igual que el
/// controlador .NET, que recarga y devuelve el banco tras aprender el formato).
///
/// Toma `conn` por valor (no `&Connection`), igual que `vision_processing::process_ticket`:
/// evita que el futuro no sea `Send` por
/// mantener una `&Connection` viva a través del `.await` de la llamada a IA (ver el comentario de
/// `rpc::dispatch::handle_bank_route` sobre este mismo patrón).
pub async fn learn_format(
    conn: Connection,
    bank_id: i64,
    content_base64: &str,
) -> Result<crate::domain::banks::BankResponse, DomainError> {
    if crate::domain::banks::get_bank(&conn, bank_id).is_err() {
        return Err(DomainError::NotFound);
    }

    let decoded =
        base64::Engine::decode(&base64::engine::general_purpose::STANDARD, content_base64)
            .map_err(|e| DomainError::Validation(format!("Contenido Base64 inválido: {e}")))?;
    let content = String::from_utf8(decoded)
        .map_err(|e| DomainError::Validation(format!("El fichero no es UTF-8 válido: {e}")))?;

    if content.trim().is_empty() {
        return Err(DomainError::Validation(
            "El extracto de muestra está vacío".to_string(),
        ));
    }

    let sample = truncate_sample_lines(&content, STATEMENT_FORMAT_MAX_SAMPLE_LINES);
    let provider_config = resolve_statement_format_config(&conn)?;

    let result = analyze_statement_format(&provider_config, &sample)
        .await
        .map_err(DomainError::Internal)?;

    if result.columns.is_empty() {
        return Err(DomainError::Internal(
            "El análisis de IA no devolvió ninguna columna".to_string(),
        ));
    }
    if result.delimiter.trim().is_empty() {
        return Err(DomainError::Internal(
            "El análisis de IA no devolvió un delimitador".to_string(),
        ));
    }

    let json = serde_json::to_string(&result).map_err(|e| {
        DomainError::Internal(format!("No se pudo serializar el formato aprendido: {e}"))
    })?;

    conn.execute(
        "UPDATE banks SET file_helpers_config = ?1 WHERE id = ?2",
        rusqlite::params![json, bank_id],
    )?;

    crate::domain::banks::get_bank(&conn, bank_id)
}

// --- Parseo con formato aprendido (specs/052 T02) -------------------------------------------------

fn find_statement_column<'a>(
    format: &'a StatementFormatResult,
    field_name: &str,
) -> Option<&'a StatementFormatColumn> {
    format
        .columns
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(field_name))
}

fn split_statement_row(line: &str, delimiter: char, has_quotes: bool) -> Vec<String> {
    if has_quotes {
        line.split(delimiter)
            .map(|f| f.trim().trim_matches('"').to_string())
            .collect()
    } else {
        line.split(delimiter)
            .map(|f| f.trim().to_string())
            .collect()
    }
}

/// Parsea un importe respetando el separador decimal detectado por la IA — soporta formato
/// español ("1.234,56" con "," como separador decimal) e inglés ("1,234.56" con "."), además de
/// paréntesis para negativos (convención contable habitual en algunos extractos).
fn parse_statement_decimal(raw: &str, decimal_separator: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut cleaned = trimmed.replace([' ', '€', '$'], "");
    let negative_paren = cleaned.starts_with('(') && cleaned.ends_with(')');
    if negative_paren {
        cleaned = cleaned[1..cleaned.len() - 1].to_string();
    }
    cleaned = if decimal_separator == "," {
        cleaned.replace('.', "").replace(',', ".")
    } else {
        cleaned.replace(',', "")
    };
    let value: f64 = cleaned.parse().ok()?;
    Some(if negative_paren { -value } else { value })
}

/// Parsea un extracto usando la config aprendida de un banco en vez del `parse_csv` fijo — se
/// invoca desde `upload()` cuando `banks.file_helpers_config` ya tiene un formato aprendido para
/// ese banco. Mismo criterio de error que `parse_csv`: rechaza con mensaje explícito, nunca
/// produce un panic ni un registro parcial.
fn parse_with_learned_format(
    content: &str,
    format: &StatementFormatResult,
) -> Result<Vec<ParsedRecord>, DomainError> {
    let delimiter = format.delimiter.chars().next().unwrap_or(';');

    let date_col = find_statement_column(format, "TransactionDate").ok_or_else(|| {
        DomainError::Validation(
            "El formato aprendido no define una columna TransactionDate".to_string(),
        )
    })?;
    let amount_col = find_statement_column(format, "Amount").ok_or_else(|| {
        DomainError::Validation("El formato aprendido no define una columna Amount".to_string())
    })?;
    let value_date_col = find_statement_column(format, "ValueDate");
    let description_col = find_statement_column(format, "Description");
    let balance_col = find_statement_column(format, "Balance");

    let skip = format.skip_lines + if format.has_headers { 1 } else { 0 };

    let mut records = Vec::new();
    for (i, line) in content.lines().skip(skip).enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let fields = split_statement_row(line, delimiter, format.has_quotes);
        let get_field = |col: &StatementFormatColumn| -> Option<&str> {
            fields.get(col.index).map(|s| s.as_str())
        };

        let transaction_date = get_field(date_col)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                DomainError::Validation(format!("Fila {} sin fecha de transacción válida", i + 1))
            })?
            .to_string();

        let amount_raw = get_field(amount_col).unwrap_or("");
        let amount =
            parse_statement_decimal(amount_raw, &format.decimal_separator).ok_or_else(|| {
                DomainError::Validation(format!("Importe inválido en fila {}: {amount_raw}", i + 1))
            })?;

        let value_date = value_date_col
            .and_then(get_field)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let description = description_col
            .and_then(get_field)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let balance = balance_col
            .and_then(get_field)
            .and_then(|s| parse_statement_decimal(s, &format.decimal_separator));

        records.push(ParsedRecord {
            transaction_date,
            value_date,
            description,
            amount,
            balance,
        });
    }

    Ok(records)
}

// --- Parseo CSV simplificado (research.md R1) -----------------------------------------------------

struct ParsedRecord {
    transaction_date: String,
    // specs/052 T02: solo lo rellena `parse_with_learned_format` (columna "ValueDate" opcional en
    // el formato aprendido) — `parse_csv` fijo siempre produce `None`, igual que antes de esta
    // tarea (el INSERT ya tenía la columna `value_date` en el esquema desde V9, sin usarla aún).
    value_date: Option<String>,
    description: Option<String>,
    amount: f64,
    balance: Option<f64>,
}

/// Formato fijo: cabecera + filas `fecha,descripcion,importe[,saldo]` (research.md R1). Rechaza
/// con un mensaje explícito cualquier fila que no tenga fecha/importe válidos — nunca produce un
/// pánico ni un registro parcial.
fn parse_csv(content: &str) -> Result<Vec<ParsedRecord>, DomainError> {
    let mut lines = content.lines();
    lines.next(); // cabecera, se descarta

    let mut records = Vec::new();
    for (i, line) in lines.enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() < 3 {
            return Err(DomainError::Validation(format!(
                "Fila {} con formato inválido (se esperan al menos 3 columnas): {line}",
                i + 2
            )));
        }
        let amount: f64 = parts[2].parse().map_err(|_| {
            DomainError::Validation(format!("Importe inválido en fila {}: {}", i + 2, parts[2]))
        })?;
        let balance = parts.get(3).and_then(|s| s.parse::<f64>().ok());

        records.push(ParsedRecord {
            transaction_date: parts[0].to_string(),
            value_date: None,
            description: if parts[1].is_empty() {
                None
            } else {
                Some(parts[1].to_string())
            },
            amount,
            balance,
        });
    }
    Ok(records)
}

fn import_hash(transaction_date: &str, description: Option<&str>, amount: f64) -> String {
    format!(
        "{transaction_date}|{}|{amount:.2}",
        description.unwrap_or("")
    )
}

// --- Lotes y registros -----------------------------------------------------------------------------

fn map_import_row(
    row: &rusqlite::Row,
) -> rusqlite::Result<(i64, i64, String, String, String, i64)> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

const IMPORT_COLUMNS: &str = "id, bank_account_id, file_name, import_date, status, record_count";

fn enrich_import(
    conn: &Connection,
    id: i64,
    bank_account_id: i64,
    file_name: String,
    import_date: String,
    status: String,
    record_count: i64,
) -> Result<BankStatementImportResponse, DomainError> {
    let (bank_name, account_number): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT b.name, ba.account_number FROM bank_accounts ba JOIN banks b ON b.id = ba.bank_id WHERE ba.id = ?1",
            [bank_account_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .unwrap_or((None, None));

    Ok(BankStatementImportResponse {
        id,
        bank_account_id,
        file_name,
        import_date,
        status,
        record_count,
        bank_name,
        account_number,
    })
}

pub fn list_imports(conn: &Connection) -> Result<Vec<BankStatementImportResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {IMPORT_COLUMNS} FROM bank_statement_imports ORDER BY id DESC"
    ))?;
    let rows: Vec<_> = stmt
        .query_map([], map_import_row)?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(
            |(id, bank_account_id, file_name, import_date, status, record_count)| {
                enrich_import(
                    conn,
                    id,
                    bank_account_id,
                    file_name,
                    import_date,
                    status,
                    record_count,
                )
            },
        )
        .collect()
}

pub fn get_import(conn: &Connection, id: i64) -> Result<BankStatementImportResponse, DomainError> {
    let row = conn
        .query_row(
            &format!("SELECT {IMPORT_COLUMNS} FROM bank_statement_imports WHERE id = ?1"),
            [id],
            map_import_row,
        )
        .optional()?;
    let Some((id, bank_account_id, file_name, import_date, status, record_count)) = row else {
        return Err(DomainError::NotFound);
    };
    enrich_import(
        conn,
        id,
        bank_account_id,
        file_name,
        import_date,
        status,
        record_count,
    )
}

pub fn list_records(
    conn: &Connection,
    import_id: i64,
) -> Result<Vec<BankStatementRecordResponse>, DomainError> {
    if get_import(conn, import_id).is_err() {
        return Err(DomainError::NotFound);
    }
    let mut stmt = conn.prepare(
        "SELECT id, bank_statement_import_id, transaction_date, value_date, description, amount, balance, status, import_hash, \
                movement_type, lifecycle_status, superseded_by_record_id \
         FROM bank_statement_records WHERE bank_statement_import_id = ?1 ORDER BY id",
    )?;
    let rows = stmt.query_map([import_id], map_record_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

fn map_record_row(row: &rusqlite::Row) -> rusqlite::Result<BankStatementRecordResponse> {
    Ok(BankStatementRecordResponse {
        id: row.get(0)?,
        bank_statement_import_id: row.get(1)?,
        transaction_date: row.get(2)?,
        value_date: row.get(3)?,
        description: row.get(4)?,
        amount: row.get(5)?,
        balance: row.get(6)?,
        status: row.get(7)?,
        import_hash: row.get(8)?,
        movement_type: row.get(9)?,
        lifecycle_status: row.get(10)?,
        superseded_by_record_id: row.get(11)?,
    })
}

/// Sube y parsea un extracto (FR-002): transiciona Pending → Parsing → Parsed/Failed. Un fallo de
/// parseo se refleja en el estado del lote, no como un error de transporte (research.md, ver
/// `contracts/rpc-operations.md`) — la única excepción es que el banco o la cuenta no existan.
pub fn upload(
    conn: &Connection,
    request: UploadRequest,
) -> Result<BankStatementImportResponse, DomainError> {
    // specs/052 T02: se necesita el `BankResponse` completo (no solo comprobar que existe) para
    // leer `file_helpers_config` — si el banco ya tiene un formato aprendido, se usa ese en vez
    // del `parse_csv` fijo, sin volver a invocar a la IA (eso solo lo hace `learn_format`).
    let bank = match crate::domain::banks::get_bank(conn, request.bank_id) {
        Ok(bank) => bank,
        Err(_) => return Err(DomainError::NotFound),
    };
    if crate::domain::banks::get_account(conn, request.bank_account_id).is_err() {
        return Err(DomainError::NotFound);
    }

    conn.execute(
        "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count, imported_by_member_id) \
         VALUES (?1, ?2, CURRENT_TIMESTAMP, 'Pending', 0, ?3)",
        rusqlite::params![request.bank_account_id, request.file_name, request.imported_by_member_id],
    )?;
    let import_id = conn.last_insert_rowid();
    conn.execute(
        "UPDATE bank_statement_imports SET status = 'Parsing' WHERE id = ?1",
        [import_id],
    )?;

    let decoded = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        &request.content_base64,
    )
    .map_err(|e| DomainError::Validation(format!("Contenido Base64 inválido: {e}")))?;
    let content = String::from_utf8(decoded)
        .map_err(|e| DomainError::Validation(format!("El fichero no es UTF-8 válido: {e}")))?;

    // specs/052 T02: config aprendida (si existe) → `parse_with_learned_format`; si no, el
    // `parse_csv` fijo de 3-4 columnas sigue siendo el camino simple/por defecto, sin cambios.
    let learned_format: Option<StatementFormatResult> = bank
        .file_helpers_config
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok());

    let parse_result = match &learned_format {
        Some(format) => parse_with_learned_format(&content, format),
        None => parse_csv(&content),
    };

    match parse_result {
        Ok(records) => {
            for r in &records {
                let hash = import_hash(&r.transaction_date, r.description.as_deref(), r.amount);
                conn.execute(
                    "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, value_date, description, amount, balance, status, import_hash) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'Pending', ?7)",
                    rusqlite::params![import_id, r.transaction_date, r.value_date, r.description, r.amount, r.balance, hash],
                )?;
            }
            conn.execute(
                "UPDATE bank_statement_imports SET status = 'Parsed', record_count = ?1 WHERE id = ?2",
                rusqlite::params![records.len() as i64, import_id],
            )?;
        }
        Err(_) => {
            conn.execute(
                "UPDATE bank_statement_imports SET status = 'Failed' WHERE id = ?1",
                [import_id],
            )?;
        }
    }

    get_import(conn, import_id)
}

pub fn delete_import(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_import(conn, id).is_err() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "DELETE FROM bank_statement_records WHERE bank_statement_import_id = ?1",
        [id],
    )?;
    conn.execute("DELETE FROM bank_statement_imports WHERE id = ?1", [id])?;
    Ok(())
}

// --- Revisión (FR-003) -----------------------------------------------------------------------------

pub fn get_review(conn: &Connection, import_id: i64) -> Result<ImportReviewResponse, DomainError> {
    let import = get_import(conn, import_id)?;
    let account = crate::domain::banks::get_account(conn, import.bank_account_id)?;
    let bank_name = import.bank_name.clone().unwrap_or_default();

    let records = list_records(conn, import_id)?;

    let mut account_members = Vec::new();
    for member_id in &account.member_ids {
        // Corrección: `name` (añadida en specs/019-agent-member-management, V4) es el nombre
        // para mostrar — no `username` (identificador de login, opcional y a menudo nulo para
        // miembros sin acceso al backoffice, ver FR-001 de specs/019).
        let name: Option<String> = conn
            .query_row("SELECT name FROM members WHERE id = ?1", [member_id], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(name) = name {
            account_members.push(ImportReviewMember {
                member_id: *member_id,
                name,
            });
        }
    }

    let mut review_records = Vec::new();
    for record in &records {
        let mut is_duplicate = false;
        let mut duplicate_of_record_id = None;

        if let Some(hash) = &record.import_hash {
            if !hash.is_empty() {
                let existing: Option<(i64, i64)> = conn
                    .query_row(
                        "SELECT id, bank_statement_import_id FROM bank_statement_records \
                         WHERE import_hash = ?1 AND status = 'Imported' AND bank_statement_import_id != ?2 LIMIT 1",
                        rusqlite::params![hash, import_id],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()?;
                if let Some((existing_id, _)) = existing {
                    is_duplicate = true;
                    duplicate_of_record_id = Some(existing_id);
                }
            }
        }

        review_records.push(ImportReviewRecord {
            id: record.id,
            transaction_date: record.transaction_date.clone(),
            description: record.description.clone(),
            amount: record.amount,
            balance: record.balance,
            status: record.status.clone(),
            is_duplicate,
            duplicate_of_record_id,
            is_income: record.amount >= 0.0,
        });
    }

    let imported_by_member_id = conn
        .query_row(
            "SELECT imported_by_member_id FROM bank_statement_imports WHERE id = ?1",
            [import_id],
            |r| r.get::<_, Option<i64>>(0),
        )?
        .filter(|id| account.member_ids.contains(id));

    Ok(ImportReviewResponse {
        import_id,
        bank_name,
        account_number: account.account_number,
        records: review_records,
        account_members,
        imported_by_member_id,
    })
}

// --- Confirmación (FR-004–FR-009) -------------------------------------------------------------------

/// Reparto igualitario con remanente en el último miembro (research.md R3) — mismos porcentajes e
/// importes exactos que `BuildEqualSplits` del backend .NET.
fn build_equal_splits(member_ids: &[i64], total: f64) -> Vec<(i64, f64, f64)> {
    let count = member_ids.len() as f64;
    let base_pct = (100.0 / count * 100.0).round() / 100.0;
    let base_amt = (total / count * 100.0).round() / 100.0;

    let mut splits = Vec::new();
    let mut used_pct: f64 = 0.0;
    let mut used_amt: f64 = 0.0;

    for (i, member_id) in member_ids.iter().enumerate() {
        let (pct, amt) = if i == member_ids.len() - 1 {
            (
                ((100.0 - used_pct) * 100.0).round() / 100.0,
                ((total - used_amt) * 100.0).round() / 100.0,
            )
        } else {
            (base_pct, base_amt)
        };
        splits.push((*member_id, pct, amt));
        used_pct += pct;
        used_amt += amt;
    }
    splits
}

pub fn confirm(
    conn: &Connection,
    import_id: i64,
    request: ConfirmImportRequest,
) -> Result<ConfirmImportResponse, DomainError> {
    let import = get_import(conn, import_id)?;
    let account = crate::domain::banks::get_account(conn, import.bank_account_id)?;
    if account.member_ids.is_empty() {
        return Err(DomainError::Conflict(
            "La cuenta bancaria no tiene miembros asociados — no se pueden crear repartos"
                .to_string(),
        ));
    }

    let imported_by_member_id: Option<i64> = conn.query_row(
        "SELECT imported_by_member_id FROM bank_statement_imports WHERE id = ?1",
        [import_id],
        |r| r.get(0),
    )?;

    let mut tickets_created: i64 = 0;
    for record_id in &request.confirmed_record_ids {
        confirm_one(
            conn,
            import_id,
            *record_id,
            &account.member_ids,
            imported_by_member_id,
            &request,
            import.bank_account_id,
        )?;
        tickets_created += 1;
    }

    let mut rejected: i64 = 0;
    for record_id in &request.rejected_record_ids {
        let updated = conn.execute(
            "UPDATE bank_statement_records SET status = 'Rejected' WHERE id = ?1 AND bank_statement_import_id = ?2",
            rusqlite::params![record_id, import_id],
        )?;
        if updated == 0 {
            return Err(DomainError::NotFound);
        }
        rejected += 1;
    }

    // FR-008: lo que sigue pendiente (ni confirmado ni rechazado) se marca como duplicado.
    let confirmed_and_rejected: Vec<i64> = request
        .confirmed_record_ids
        .iter()
        .chain(request.rejected_record_ids.iter())
        .copied()
        .collect();
    let placeholders = confirmed_and_rejected
        .iter()
        .map(|_| "?")
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!(
        "UPDATE bank_statement_records SET status = 'Duplicate' \
         WHERE bank_statement_import_id = ? AND status = 'Pending' AND id NOT IN ({placeholders})"
    );
    let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(import_id)];
    for id in &confirmed_and_rejected {
        params.push(Box::new(*id));
    }
    let params_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
    let duplicates_skipped = conn.execute(&sql, params_refs.as_slice())? as i64;

    Ok(ConfirmImportResponse {
        tickets_created,
        duplicates_skipped,
        rejected,
    })
}

fn confirm_one(
    conn: &Connection,
    import_id: i64,
    record_id: i64,
    member_ids: &[i64],
    imported_by_member_id: Option<i64>,
    request: &ConfirmImportRequest,
    bank_account_id: i64,
) -> Result<(), DomainError> {
    let record: Option<(String, Option<String>, f64)> = conn
        .query_row(
            "SELECT transaction_date, description, amount FROM bank_statement_records WHERE id = ?1 AND bank_statement_import_id = ?2",
            rusqlite::params![record_id, import_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((transaction_date, description, amount)) = record else {
        return Err(DomainError::NotFound);
    };

    // specs/039-advanced-bank-reconciliation FR-004/FR-008: un movimiento que ya es pata de una
    // transferencia interna, o el cargo de una liquidación de tarjeta, nunca debe confirmarse
    // como ticket normal — los totales de ingresos/gastos se calculan siempre a partir de
    // tickets (dashboard/reports), así que la exclusión real se aplica aquí, en el único punto
    // donde un movimiento se convierte en uno.
    let is_transfer_or_settlement: bool = conn.query_row(
        "SELECT EXISTS( \
           SELECT 1 FROM internal_transfers WHERE outgoing_record_id = ?1 OR incoming_record_id = ?1 \
           UNION \
           SELECT 1 FROM credit_card_settlements WHERE settlement_record_id = ?1 \
         )",
        [record_id],
        |row| row.get(0),
    )?;
    if is_transfer_or_settlement {
        return Err(DomainError::Conflict(
            "Este movimiento ya está marcado como transferencia interna o liquidación de \
             tarjeta — no puede confirmarse como un ticket de gasto/ingreso"
                .to_string(),
        ));
    }

    let total = amount.abs();
    let is_income = amount >= 0.0;
    let ticket_type = if is_income { "Ingreso" } else { "Gasto" };

    conn.execute(
        "INSERT INTO tickets (description, ticket_date, total, received_date, registered_by_member_id, \
         processing_status, validation_status, tax_base, vat_total, type, entry_method, bank_statement_record_id) \
         VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP, ?4, 'Completed', 'Valid', 0, 0, ?5, 'BankStatement', ?6)",
        rusqlite::params![description, transaction_date, total, member_ids[0], ticket_type, record_id],
    )?;
    let ticket_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO ticket_lines (ticket_id, original_text, quantity, unit_price, line_total, vat_rate) \
         VALUES (?1, ?2, 1, ?3, ?3, 0)",
        rusqlite::params![ticket_id, description.unwrap_or_default(), total],
    )?;

    if is_income {
        let explicit_recipient = request
            .income_recipient_member_ids
            .get(&record_id.to_string())
            .copied()
            .filter(|m| member_ids.contains(m));
        let default_recipient = imported_by_member_id.filter(|m| member_ids.contains(m));
        let recipient = explicit_recipient.or(default_recipient);

        if let Some(recipient) = recipient {
            conn.execute(
                "INSERT INTO contribution_splits (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, 100, ?3)",
                rusqlite::params![ticket_id, recipient, total],
            )?;
        } else {
            for (member_id, pct, amt) in build_equal_splits(member_ids, total) {
                conn.execute(
                    "INSERT INTO contribution_splits (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![ticket_id, member_id, pct, amt],
                )?;
            }
        }
    } else {
        for (member_id, pct, amt) in build_equal_splits(member_ids, total) {
            conn.execute(
                "INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![ticket_id, member_id, pct, amt],
            )?;
            conn.execute(
                "INSERT INTO contribution_splits (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![ticket_id, member_id, pct, amt],
            )?;
        }
    }

    conn.execute(
        "UPDATE bank_statement_records SET status = 'Imported' WHERE id = ?1",
        [record_id],
    )?;

    // specs/040-family-contributions FR-008: gasto pagado desde una cuenta personal → propone
    // una aportación (no-op si la cuenta es familiar o compartida, o el ticket es un ingreso).
    crate::domain::family_contributions::propose_direct_payment_for_personal_account(
        conn,
        ticket_id,
        bank_account_id,
    )?;

    // specs/038-bank-reconciliation: el flujo clásico (crear ticket nuevo) es, en el modelo
    // generalizado, una conciliación manual más — auditar aquí evita que quede fuera del
    // histórico de conciliaciones que consulta US3 (edge case de spec.md).
    crate::domain::bank_reconciliation::record_classic_reconciliation(
        conn, record_id, ticket_id, total, amount,
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::banks;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username) VALUES (1, 'ana'), (2, 'bruno')",
            [],
        )
        .unwrap();
        conn
    }

    fn setup_bank_and_account(conn: &Connection, member_ids: Vec<i64>) -> (i64, i64) {
        let bank = banks::create_bank(
            conn,
            banks::BankRequest {
                name: "BBVA".into(),
                swift_code: None,
                file_helpers_config: None,
                is_active: true,
            },
        )
        .unwrap();
        let account = banks::create_account(
            conn,
            banks::CreateBankAccountRequest {
                bank_id: bank.id,
                account_number: Some("ES00".into()),
                alias: None,
                currency: Some("EUR".into()),
                is_active: true,
                initial_balance: 0.0,
                initial_balance_date: Some("2026-01-01".into()),
                member_ids,
                account_type: "Checking".into(),
                is_family_account: false,
            },
        )
        .unwrap();
        (bank.id, account.id)
    }

    fn sample_csv() -> String {
        "fecha,descripcion,importe,saldo\n\
         2026-02-01,Supermercado,-45.30,954.70\n\
         2026-02-02,Nomina,1500.00,2454.70\n"
            .to_string()
    }

    fn b64(s: &str) -> String {
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, s)
    }

    #[test]
    fn parse_csv_produce_los_registros_esperados() {
        let records = parse_csv(&sample_csv()).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].amount, -45.30);
        assert_eq!(records[1].amount, 1500.00);
    }

    #[test]
    fn parse_csv_fila_invalida_devuelve_error() {
        assert!(parse_csv("fecha,descripcion,importe\n2026-02-01,X,no-es-un-numero\n").is_err());
    }

    #[test]
    fn upload_transiciona_a_parsed_con_el_recuento_correcto_fr002() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1, 2]);

        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(1),
            },
        )
        .unwrap();

        assert_eq!(import.status, "Parsed");
        assert_eq!(import.record_count, 2);
    }

    /// specs/039-advanced-bank-reconciliation FR-017/FR-018: un registro recién importado nace
    /// `movement_type = 'Expense'` y `lifecycle_status = 'Confirmed'` por defecto — sin cambio de
    /// comportamiento respecto a antes de esta spec para el CSV simplificado (que no distingue
    /// tipo de movimiento ni estados provisionales).
    #[test]
    fn registro_importado_nace_expense_confirmed_por_defecto_fr017_fr018() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: None,
            },
        )
        .unwrap();

        let records = list_records(&conn, import.id).unwrap();
        assert_eq!(records[0].movement_type, "Expense");
        assert_eq!(records[0].lifecycle_status, "Confirmed");
        assert_eq!(records[0].superseded_by_record_id, None);
    }

    #[test]
    fn upload_contenido_no_parseable_deja_el_lote_en_failed_fr002() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);

        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64("cabecera\nfila,mala\n"),
                imported_by_member_id: None,
            },
        )
        .unwrap();

        assert_eq!(import.status, "Failed");
    }

    #[test]
    fn upload_banco_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        let (_, account_id) = setup_bank_and_account(&conn, vec![1]);
        assert!(matches!(
            upload(
                &conn,
                UploadRequest {
                    bank_id: 999,
                    bank_account_id: account_id,
                    file_name: "x.csv".into(),
                    content_base64: b64(&sample_csv()),
                    imported_by_member_id: None
                }
            ),
            Err(DomainError::NotFound)
        ));
    }

    /// Bug real corregido durante esta ronda: `get_review` leía `username` (identificador de
    /// login, opcional) en vez de `name` (nombre para mostrar, `specs/019` V4) para
    /// `ImportReviewMember.name` — con un miembro sin `username` (habitual, FR-001 de
    /// `specs/019`) el nombre habría salido `NULL` en vez del nombre real.
    #[test]
    fn review_usa_el_nombre_para_mostrar_no_el_username() {
        let conn = conn_with_schema();
        conn.execute("UPDATE members SET name = 'Ana Pérez' WHERE id = 1", [])
            .unwrap();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: None,
            },
        )
        .unwrap();

        let review = get_review(&conn, import.id).unwrap();

        assert_eq!(review.account_members[0].name, "Ana Pérez");
    }

    #[test]
    fn review_marca_duplicado_por_hash_con_estado_importado_en_otro_lote_fr003() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1, 2]);
        let import1 = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "a.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(1),
            },
        )
        .unwrap();
        let records1 = list_records(&conn, import1.id).unwrap();
        confirm(
            &conn,
            import1.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![records1[0].id],
                ..Default::default()
            },
        )
        .unwrap();

        let import2 = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "b.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(1),
            },
        )
        .unwrap();
        let review = get_review(&conn, import2.id).unwrap();

        let first = review
            .records
            .iter()
            .find(|r| r.description.as_deref() == Some("Supermercado"))
            .unwrap();
        assert!(first.is_duplicate);
    }

    #[test]
    fn confirm_gasto_crea_ticket_y_repartos_igualitarios_fr005_fr007() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1, 2]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(1),
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();
        let expense_record = records.iter().find(|r| r.amount < 0.0).unwrap();

        let result = confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![expense_record.id],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.tickets_created, 1);

        let ticket_type: String = conn
            .query_row(
                "SELECT type FROM tickets WHERE bank_statement_record_id = ?1",
                [expense_record.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ticket_type, "Gasto");

        let expense_split_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM expense_splits", [], |r| r.get(0))
            .unwrap();
        assert_eq!(expense_split_count, 2); // igualitario entre los 2 miembros
    }

    /// specs/040-family-contributions FR-008: gasto pagado desde una cuenta personal (un único
    /// miembro, no familiar) propone automáticamente una aportación `DirectPayment` pendiente.
    #[test]
    fn confirm_gasto_desde_cuenta_personal_propone_aportacion_fr008() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(1),
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();
        let expense_record = records.iter().find(|r| r.amount < 0.0).unwrap();

        confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![expense_record.id],
                ..Default::default()
            },
        )
        .unwrap();

        let proposed = crate::domain::family_contributions::list_proposed(&conn).unwrap();
        assert_eq!(proposed.len(), 1);
        assert_eq!(proposed[0].member_id, 1);
        assert_eq!(proposed[0].source_type, "DirectPayment");
        assert_eq!(proposed[0].status, "Proposed");
    }

    /// Cuenta compartida por varios miembros: no hay un único aportante identificable, no se
    /// propone ninguna aportación (ya cubierto implícitamente por el reparto igualitario del
    /// test anterior, pero se deja explícito).
    #[test]
    fn confirm_gasto_desde_cuenta_compartida_no_propone_aportacion_fr008() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1, 2]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(1),
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();
        let expense_record = records.iter().find(|r| r.amount < 0.0).unwrap();

        confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![expense_record.id],
                ..Default::default()
            },
        )
        .unwrap();

        assert!(crate::domain::family_contributions::list_proposed(&conn)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn confirm_ingreso_sin_receptor_explicito_usa_al_subidor_fr006() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1, 2]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(2),
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();
        let income_record = records.iter().find(|r| r.amount >= 0.0).unwrap();

        confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![income_record.id],
                ..Default::default()
            },
        )
        .unwrap();

        let ticket_id: i64 = conn
            .query_row(
                "SELECT id FROM tickets WHERE bank_statement_record_id = ?1",
                [income_record.id],
                |r| r.get(0),
            )
            .unwrap();
        let (member_id, pct): (i64, f64) = conn
            .query_row(
                "SELECT member_id, percentage FROM contribution_splits WHERE ticket_id = ?1",
                [ticket_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(member_id, 2);
        assert_eq!(pct, 100.0);

        let expense_split_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM expense_splits WHERE ticket_id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(expense_split_count, 0); // los ingresos no generan reparto de gasto
    }

    #[test]
    fn confirm_ingreso_con_receptor_explicito_lo_respeta_fr006() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1, 2]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(2),
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();
        let income_record = records.iter().find(|r| r.amount >= 0.0).unwrap();

        let mut recipients = HashMap::new();
        recipients.insert(income_record.id.to_string(), 1i64);
        confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![income_record.id],
                income_recipient_member_ids: recipients,
                ..Default::default()
            },
        )
        .unwrap();

        let ticket_id: i64 = conn
            .query_row(
                "SELECT id FROM tickets WHERE bank_statement_record_id = ?1",
                [income_record.id],
                |r| r.get(0),
            )
            .unwrap();
        let member_id: i64 = conn
            .query_row(
                "SELECT member_id FROM contribution_splits WHERE ticket_id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(member_id, 1); // el receptor explícito gana al subidor (miembro 2)
    }

    #[test]
    fn confirm_marca_pendientes_no_procesados_como_duplicado_fr008() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: Some(1),
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();

        // Solo se confirma uno de los dos — el otro queda "pendiente" sin decisión explícita.
        let result = confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![records[0].id],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.duplicates_skipped, 1);

        let status: String = conn
            .query_row(
                "SELECT status FROM bank_statement_records WHERE id = ?1",
                [records[1].id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "Duplicate");
    }

    /// specs/039-advanced-bank-reconciliation FR-004/FR-008: un movimiento ya marcado como
    /// transferencia interna no puede confirmarse como ticket — evita que cuente como gasto/
    /// ingreso, ya que los totales del dashboard se calculan siempre a partir de tickets.
    #[test]
    fn confirm_movimiento_ya_marcado_como_transferencia_interna_se_rechaza() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: None,
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();
        let record_id = records[0].id;

        // simula que ya se marcó como pata de una transferencia interna (specs/039) — el otro
        // extremo debe existir primero para no violar la FK de internal_transfers.
        conn.execute(
            "INSERT INTO bank_statement_records (id, bank_statement_import_id, transaction_date, amount, status) \
             VALUES (?1, ?2, '2026-01-01', 100.0, 'Pending')",
            rusqlite::params![record_id + 1000, import.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO internal_transfers (outgoing_record_id, incoming_record_id) VALUES (?1, ?1 + 1000)",
            [record_id],
        )
        .unwrap();

        let result = confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![record_id],
                ..Default::default()
            },
        );

        assert!(matches!(result, Err(DomainError::Conflict(_))));
    }

    #[test]
    fn confirm_cuenta_sin_miembros_se_rechaza_fr009() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: None,
            },
        )
        .unwrap();

        assert!(matches!(
            confirm(&conn, import.id, ConfirmImportRequest::default()),
            Err(DomainError::Conflict(_))
        ));
    }

    #[test]
    fn confirm_un_solo_miembro_recibe_el_100_por_ciento_edge_case() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: None,
            },
        )
        .unwrap();
        let records = list_records(&conn, import.id).unwrap();
        let expense_record = records.iter().find(|r| r.amount < 0.0).unwrap();

        confirm(
            &conn,
            import.id,
            ConfirmImportRequest {
                confirmed_record_ids: vec![expense_record.id],
                ..Default::default()
            },
        )
        .unwrap();

        let ticket_id: i64 = conn
            .query_row(
                "SELECT id FROM tickets WHERE bank_statement_record_id = ?1",
                [expense_record.id],
                |r| r.get(0),
            )
            .unwrap();
        let pct: f64 = conn
            .query_row(
                "SELECT percentage FROM expense_splits WHERE ticket_id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(pct, 100.0);
    }

    #[test]
    fn build_equal_splits_suma_exactamente_100_y_el_total_con_resto_no_exacto() {
        let splits = build_equal_splits(&[1, 2, 3], 100.0);
        let pct_sum: f64 = splits.iter().map(|(_, p, _)| p).sum();
        let amt_sum: f64 = splits.iter().map(|(_, _, a)| a).sum();
        assert!((pct_sum - 100.0).abs() < PERCENTAGE_TOLERANCE);
        assert!((amt_sum - 100.0).abs() < PERCENTAGE_TOLERANCE);
    }

    #[test]
    fn confirm_import_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            confirm(&conn, 999, ConfirmImportRequest::default()),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn delete_import_borra_registros() {
        let conn = conn_with_schema();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1]);
        let import = upload(
            &conn,
            UploadRequest {
                bank_id,
                bank_account_id: account_id,
                file_name: "x.csv".into(),
                content_base64: b64(&sample_csv()),
                imported_by_member_id: None,
            },
        )
        .unwrap();

        delete_import(&conn, import.id).unwrap();

        assert!(matches!(
            get_import(&conn, import.id),
            Err(DomainError::NotFound)
        ));
        let record_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM bank_statement_records WHERE bank_statement_import_id = ?1",
                [import.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(record_count, 0);
    }

    // --- specs/052 T02: aprendizaje de formato de extracto vía IA --------------------------------

    #[test]
    fn parse_statement_decimal_soporta_formato_espanol_e_ingles() {
        assert_eq!(parse_statement_decimal("-45,60", ","), Some(-45.60));
        assert_eq!(parse_statement_decimal("1.234,56", ","), Some(1234.56));
        assert_eq!(parse_statement_decimal("1,234.56", "."), Some(1234.56));
        assert_eq!(parse_statement_decimal("(45.60)", "."), Some(-45.60));
        assert_eq!(parse_statement_decimal("", ","), None);
        assert_eq!(parse_statement_decimal("no-es-un-numero", ","), None);
    }

    fn sample_learned_format() -> StatementFormatResult {
        StatementFormatResult {
            delimiter: ";".to_string(),
            skip_lines: 0,
            has_headers: true,
            encoding: "utf-8".to_string(),
            decimal_separator: ",".to_string(),
            has_quotes: false,
            columns: vec![
                StatementFormatColumn {
                    name: "TransactionDate".to_string(),
                    r#type: "DateTime".to_string(),
                    index: 0,
                    format: Some("dd/MM/yyyy".to_string()),
                },
                StatementFormatColumn {
                    name: "Description".to_string(),
                    r#type: "String".to_string(),
                    index: 1,
                    format: None,
                },
                StatementFormatColumn {
                    name: "Amount".to_string(),
                    r#type: "Decimal".to_string(),
                    index: 2,
                    format: None,
                },
                StatementFormatColumn {
                    name: "Balance".to_string(),
                    r#type: "Decimal".to_string(),
                    index: 3,
                    format: None,
                },
            ],
            account_number_line: None,
            account_number_position: None,
        }
    }

    fn sample_custom_layout_csv() -> String {
        "FECHA;CONCEPTO;IMPORTE;SALDO\n\
         01/03/2026;PAGO EN MERCADONA;-45,60;1.234,56\n\
         02/03/2026;NOMINA;1500,00;2.734,56\n"
            .to_string()
    }

    #[test]
    fn parse_with_learned_format_produce_los_registros_esperados_con_separador_personalizado() {
        let format = sample_learned_format();
        let records = parse_with_learned_format(&sample_custom_layout_csv(), &format).unwrap();

        assert_eq!(records.len(), 2);
        assert_eq!(records[0].transaction_date, "01/03/2026");
        assert_eq!(records[0].description.as_deref(), Some("PAGO EN MERCADONA"));
        assert_eq!(records[0].amount, -45.60);
        assert_eq!(records[0].balance, Some(1234.56));
        assert_eq!(records[1].amount, 1500.00);
    }

    #[test]
    fn parse_with_learned_format_sin_columna_amount_devuelve_error_de_validacion() {
        let mut format = sample_learned_format();
        format.columns.retain(|c| c.name != "Amount");
        assert!(matches!(
            parse_with_learned_format(&sample_custom_layout_csv(), &format),
            Err(DomainError::Validation(_))
        ));
    }

    #[tokio::test]
    async fn learn_format_banco_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        let result = learn_format(conn, 999, &b64(&sample_custom_layout_csv())).await;
        assert!(matches!(result, Err(DomainError::NotFound)));
    }

    #[tokio::test]
    async fn learn_format_sin_proveedor_configurado_devuelve_validation() {
        let conn = conn_with_schema();
        let (bank_id, _) = setup_bank_and_account(&conn, vec![1]);
        // Sin `StatementFormat:ApiKey` en ajustes — el proveedor HTTP por defecto ("groq") lo
        // exige, igual que `DisabledStatementFormatService` en .NET cuando no hay API key.
        let result = learn_format(conn, bank_id, &b64(&sample_custom_layout_csv())).await;
        assert!(matches!(result, Err(DomainError::Validation(_))));
    }

    #[tokio::test]
    async fn learn_format_contenido_vacio_devuelve_validation() {
        let conn = conn_with_schema();
        let (bank_id, _) = setup_bank_and_account(&conn, vec![1]);
        let result = learn_format(conn, bank_id, &b64("")).await;
        assert!(matches!(result, Err(DomainError::Validation(_))));
    }

    /// Contrato completo exigido por la tarea T02 de specs/052: un extracto con layout no
    /// estándar (separador ';', decimales con coma — `parse_csv` fijo lo rompería al partir por
    /// ',') se aprende una vez contra un LLM mockeado (`wiremock`); el formato se persiste en
    /// `banks.file_helpers_config`; una segunda (y tercera) subida del MISMO banco se parsea con
    /// la config persistida SIN volver a llamar al mock — verificado con `.expect(1)`, que falla
    /// la verificación del `MockServer` si se dispara más de una llamada en todo el test.
    #[tokio::test]
    async fn aprende_el_formato_una_vez_y_reutiliza_la_config_sin_volver_a_llamar_a_la_ia() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        // `learn_format` toma `Connection` por valor (ver su doc) — para seguir usando `conn`
        // después de llamarlo (en las subidas posteriores) se abre sobre un fichero real
        // (`tempfile`, ya dev-dependency) en vez de `:memory:`, igual que el patrón de producción
        // (`rpc::dispatch` abre una `own_conn` nueva sobre el mismo fichero vía
        // `crate::storage::open` para `process_ticket`/`get_account_availability`).
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.sqlite");
        let conn = crate::storage::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO members (id, username) VALUES (1, 'ana'), (2, 'bruno')",
            [],
        )
        .unwrap();
        let (bank_id, account_id) = setup_bank_and_account(&conn, vec![1, 2]);

        let mock_server = MockServer::start().await;
        let learned = sample_learned_format();
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": { "content": serde_json::to_string(&learned).unwrap() }
                }]
            })))
            .expect(1)
            .mount(&mock_server)
            .await;

        crate::domain::settings::set_many(
            &conn,
            crate::domain::settings::SettingsPayload {
                settings: vec![
                    crate::domain::settings::SettingItem {
                        key: "StatementFormat:Provider".into(),
                        value: "groq".into(),
                        updated_at: None,
                    },
                    crate::domain::settings::SettingItem {
                        key: "StatementFormat:ApiKey".into(),
                        value: "test-key".into(),
                        updated_at: None,
                    },
                    crate::domain::settings::SettingItem {
                        key: "StatementFormat:BaseUrl".into(),
                        value: mock_server.uri(),
                        updated_at: None,
                    },
                ],
            },
        )
        .unwrap();

        let sample = sample_custom_layout_csv();
        let learn_conn = crate::storage::open(&db_path).unwrap();
        let bank_after_learning = learn_format(learn_conn, bank_id, &b64(&sample))
            .await
            .unwrap();
        assert!(bank_after_learning.file_helpers_config.is_some());

        // Dos subidas más del mismo banco: ambas deben usar la config ya persistida, sin tocar
        // el mock de IA de nuevo (el `MockServer` verifica `expect(1)` al salir de scope).
        for file_name in ["b.csv", "c.csv"] {
            let import = upload(
                &conn,
                UploadRequest {
                    bank_id,
                    bank_account_id: account_id,
                    file_name: file_name.into(),
                    content_base64: b64(&sample),
                    imported_by_member_id: Some(1),
                },
            )
            .unwrap();
            assert_eq!(import.status, "Parsed");
            assert_eq!(import.record_count, 2);
        }

        let last_import_records = list_records(&conn, {
            let mut stmt = conn
                .prepare("SELECT MAX(id) FROM bank_statement_imports")
                .unwrap();
            stmt.query_row([], |r| r.get::<_, i64>(0)).unwrap()
        })
        .unwrap();
        assert_eq!(last_import_records[0].amount, -45.60);
        assert_eq!(last_import_records[1].amount, 1500.00);
    }
}
