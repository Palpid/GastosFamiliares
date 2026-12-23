//! Captura y extracción de tickets por IA de visión (`specs/031-agent-ticket-capture-vision`).
//! Puerto de `VisionProcessingUseCases.ProcessTicketAsync`/`PostProcessExtraction`/
//! `PostProcessLine` — mismo comportamiento, incluido el criterio "nunca deja escapar una
//! excepción" (FR-002/FR-009): un fallo de IA marca el ticket `Failed` y devuelve un mensaje, un
//! fallo de post-procesado de una línea aplica los mismos defaults seguros que el `catch` del
//! .NET.
//!
//! Dos transportes de análisis real: HTTP (adaptador único compatible con el protocolo de chat
//! estándar, FR-002 de `specs/015`) y CLI (Claude Code, Codex — `specs/036-agent-cli-analysis-
//! providers`, más allá del simple `--version` de `specs/030`), seleccionados por
//! `VisionConfig.kind` dentro de `process_ticket`. Ambos producen el mismo
//! `FiscalExtractionResult` — el resto del pipeline no distingue de dónde vino el análisis.
//!
//! `process_ticket` asume el ticket ya existe en estado `Pending` con `image_path` — igual que en
//! .NET, donde solo `TelegramMessageHandler` (`specs/014-telegram-bot`, no portado aún) crea ese
//! estado. Como no hay otro disparador todavía, `rpc::dispatch` expone un `POST
//! /api/tickets/process-image` interino (no existe en el baseline .NET, que tampoco tiene ruta
//! REST para esto) que crea el ticket `Pending` y llama a `process_ticket` en el mismo paso — se
//! espera que quede superseded/reutilizado cuando `specs/014` aporte la intake real por Telegram.

use crate::domain::tickets::DomainError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const DEFAULT_SPANISH_VAT_RATE: f64 = 21.0;
const HTTP_TIMEOUT: Duration = Duration::from_secs(60);

// --- DTOs (mismos campos que FiscalExtractionResult/FiscalLineExtraction en .NET, JSON que la
// propia IA produce siguiendo `build_system_prompt`) ---------------------------------------------

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FiscalLineExtraction {
    #[serde(default)]
    pub original_text: String,
    pub specific_article: Option<String>,
    pub generic_article_code: Option<String>,
    pub article_type: Option<String>,
    #[serde(default)]
    pub quantity: f64,
    pub unit: Option<String>,
    #[serde(default)]
    pub unit_price: f64,
    #[serde(default)]
    pub line_total: f64,
    #[serde(default)]
    pub has_vat_breakdown: bool,
    #[serde(default)]
    pub tax_base: f64,
    #[serde(default)]
    pub vat_amount: f64,
    #[serde(default)]
    pub vat_rate: f64,
    #[serde(default)]
    pub requires_review: bool,
    pub classification_source: Option<String>,
    #[serde(default)]
    pub confidence: f64,
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FiscalExtractionResult {
    pub provider_name: Option<String>,
    pub provider_type: Option<String>,
    pub provider_address: Option<String>,
    pub provider_city: Option<String>,
    pub provider_postal_code: Option<String>,
    pub provider_nif: Option<String>,
    pub provider_phone: Option<String>,
    pub provider_email: Option<String>,
    pub provider_website: Option<String>,
    pub ticket_number: Option<String>,
    pub ticket_date: Option<String>,
    pub cashier: Option<String>,
    #[serde(default)]
    pub has_vat_breakdown: bool,
    #[serde(default)]
    pub tax_base: f64,
    #[serde(default)]
    pub vat_total: f64,
    #[serde(default)]
    pub total: f64,
    pub description: Option<String>,
    #[serde(default)]
    pub confidence: f64,
    #[serde(default)]
    pub lines: Vec<FiscalLineExtraction>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionProcessingResult {
    pub extraction: Option<FiscalExtractionResult>,
    pub is_duplicate: bool,
    pub error_message: Option<String>,
    pub provider_linked: bool,
}

/// Resuelto por el llamador (`rpc::dispatch`) a partir de `domain::settings` (`Vision:Provider`,
/// `Vision:ApiKey`) + `domain::ai_providers::VISION_PROVIDERS` (para `model`/`baseUrl` si el
/// proveedor activo está en catálogo) — mismo reparto de responsabilidades que
/// `VisionServiceProxy` en .NET.
pub struct VisionConfig {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub provider_name: String,
    /// specs/036 (T002): "Http" | "Cli" — del `CatalogEntry.kind` del proveedor activo, decide el
    /// camino de análisis en `process_ticket` (HTTP: `analyze_image`, CLI: `analyze_image_cli`).
    pub kind: String,
    /// specs/036 (T002): comando a invocar cuando `kind == "Cli"` (p. ej. "claude", "codex") —
    /// vacío para un proveedor HTTP.
    pub command: String,
}

/// Resuelve el proveedor de visión activo (`Vision:Provider`/`Vision:ApiKey` en
/// `domain::settings`, `Vision:Model`/`Vision:BaseUrl` opcionales para overridear el catálogo) —
/// mismo reparto de responsabilidades que `VisionServiceProxy` en .NET. FR-005 de `specs/015`: sin
/// clave de API configurada, falla con un mensaje claro solo al intentar usarlo, no antes.
/// Compartido por `rpc::dispatch` (ruta interina `process-image`) y `domain::telegram`
/// (`specs/032-agent-telegram-bot`, disparador real).
pub fn resolve_config(conn: &Connection) -> Result<VisionConfig, DomainError> {
    let provider_id = crate::domain::settings::get_one(conn, "Vision:Provider")?
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "groq".to_string());

    let catalog_entry = crate::domain::ai_providers::VISION_PROVIDERS
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(&provider_id));

    // specs/036 (T002, bug real encontrado durante la implementación): un proveedor "Cli" no
    // tiene clave de API — exigirla aquí incondicionalmente (como hacía este código antes de esta
    // spec) impediría activar nunca "claude-code-cli"/"codex-cli" desde Ajustes, aunque
    // `test_connection` (specs/030) ya los trata como caso especial sin API key. Mismo criterio
    // aquí: sin API key exigida cuando el proveedor activo es de tipo "Cli".
    let is_cli = catalog_entry.is_some_and(|e| e.kind.eq_ignore_ascii_case("Cli"));
    let api_key = if is_cli {
        crate::domain::settings::get_one(conn, "Vision:ApiKey")?.unwrap_or_default()
    } else {
        crate::domain::settings::get_one(conn, "Vision:ApiKey")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                DomainError::Validation(
                    "Vision service is not configured — set Vision:ApiKey in settings.".to_string(),
                )
            })?
    };

    let model = crate::domain::settings::get_one(conn, "Vision:Model")?
        .filter(|s| !s.trim().is_empty())
        .or_else(|| catalog_entry.map(|e| e.model.to_string()))
        .ok_or_else(|| {
            DomainError::Validation(format!(
                "Vision provider '{provider_id}' is not in the catalog and no Vision:Model override was set."
            ))
        })?;
    let base_url = crate::domain::settings::get_one(conn, "Vision:BaseUrl")?
        .filter(|s| !s.trim().is_empty())
        .or_else(|| catalog_entry.map(|e| e.base_url.to_string()))
        .ok_or_else(|| {
            DomainError::Validation(format!(
                "Vision provider '{provider_id}' is not in the catalog and no Vision:BaseUrl override was set."
            ))
        })?;

    Ok(VisionConfig {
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

// --- Prompt (verbatim de `VisionPrompts.BuildSystemPrompt`, mismo texto/idioma/esquema) ---------

fn build_system_prompt(catalog_json: Option<&str>) -> String {
    let base = r#"Eres un asistente de OCR especializado en facturas y tickets de compra en España.

IDIOMA OBLIGATORIO: TODO el contenido debe estar en CASTELLANO (español).
- Los nombres de artículos deben estar SIEMPRE en castellano.
- Si el ticket contiene marcas o nombres en otro idioma, tradúcelos al castellano
  manteniendo el nombre de la marca original (ej: "Coca-Cola" → "Coca-Cola",
  "Milk" → "Leche", "Bread" → "Pan").
- NUNCA uses inglés para nombres de artículos, descripciones o campos de texto.

CONSISTENCIA DE ARTÍCULOS:
- Para el mismo producto, usa SIEMPRE el mismo nombre. Si el ticket dice
  "LECHE SEMI", "L. SEMIDESNATADA", o "LEC.SEMI", siempre pon "Leche semidesnatada".
- Si el catálogo tiene un artículo que coincide, usa EXACTAMENTE el nombre del catálogo.
- Nombres de artículos en minúscula excepto la primera letra y marcas (ej: "Leche semidesnatada", "Coca-Cola").
- No inventes nombres. Si no estás seguro del artículo, pon el texto original del ticket
  en "originalText" y deja "specificArticle" como null.

Extrae datos estructurados del ticket y clasifica cada línea.

Devuelve un objeto JSON con esta estructura exacta:
{
  "providerName": "Nombre del comercio (ej: 'Mercadona', 'Carrefour')",
  "providerType": "Tipo de actividad/negocio inferido, o null",
  "providerAddress": "Dirección del comercio si aparece impresa en el ticket, o null",
  "providerCity": "Ciudad/localidad del comercio si aparece impresa en el ticket, o null",
  "providerPostalCode": "Código postal si aparece impreso en el ticket, o null",
  "providerNif": "NIF/CIF del comercio si aparece impreso en el ticket, o null",
  "providerPhone": "Teléfono del comercio si aparece impreso en el ticket, o null",
  "providerEmail": "Email del comercio si aparece impreso en el ticket, o null",
  "providerWebsite": "Web del comercio si aparece impresa en el ticket, o null",
  "ticketNumber": "Número de ticket si visible, o null",
  "ticketDate": "Fecha en formato YYYY-MM-DD, o null",
  "cashier": "Nombre/número de cajero si visible, o null",
  "hasVatBreakdown": false,
  "taxBase": 0.00,
  "vatTotal": 0.00,
  "total": 0.00,
  "description": null,
  "confidence": 0.95,
  "lines": [
    {
      "originalText": "Texto original de la línea del ticket",
      "specificArticle": "Nombre del producto en castellano si es identificable, o null",
      "genericArticleCode": "Código del catálogo que coincide, o null",
      "articleType": "Goods",
      "quantity": 1,
      "unit": "U.",
      "unitPrice": 0.00,
      "lineTotal": 0.00,
      "hasVatBreakdown": false,
      "taxBase": 0.00,
      "vatAmount": 0.00,
      "vatRate": 21.0,
      "requiresReview": false,
      "classificationSource": "AI",
      "confidence": 0.90
    }
  ]
}

Definiciones de campos:
- providerType: Infiere el tipo de actividad del comercio a partir de su nombre, formato de ticket y los productos/servicios vendidos (ej: "Supermercado", "Tienda de alimentación", "Farmacia", "Bar", "Restaurante", "Gasolinera", "Panadería", "Charcutería", "Discoteca/Ocio nocturno"). El mismo producto puede significar cosas distintas según el tipo de comercio (una bebida en un supermercado no es lo mismo que en un bar) — usa este campo para dejar constancia del contexto. Si no hay pistas suficientes, pon null en vez de adivinar al azar.
- providerAddress / providerCity / providerPostalCode / providerNif / providerPhone / providerEmail / providerWebsite: Solo si el ticket los imprime literalmente (cabecera o pie); no los inventes ni los deduzcas del nombre del comercio.
- hasVatBreakdown (nivel ticket): true si el ticket desglosa IVA por línea, false si el IVA está incluido en los precios.
- specificArticle: Nombre normalizado del producto en castellano. Si el texto del ticket es ambiguo, pon null y marca requiresReview=true.
- genericArticleCode: Código del catálogo que mejor coincide con la línea. Usa el campo "code" de la entrada del catálogo. Si no hay coincidencia, pon null.
- articleType: Uno de "Goods", "Service", "Tax", "Discount", "Other".
- unit: Unidad de medida. Valores permitidos: "U." (unidades), "Kg", "g", "L", "ml", "m". Si el ticket no indica unidad explícita (ej: '2 manzanas', '1 pan'), usa SIEMPRE "U.". NO conviertas unidades (no transformes 400g a 0.4kg).
- hasVatBreakdown (por línea): Si esta línea muestra IVA separado.
- taxBase: Base imponible (precio neto sin IVA). Si IVA incluido: taxBase = lineTotal / (1 + vatRate/100).
- vatAmount: Importe de IVA. Si incluido: vatAmount = lineTotal - taxBase.
- vatRate: Tipo de IVA aplicado (21, 10 o 4 para España).
- requiresReview: true cuando la clasificación es incierta, no hay coincidencia en catálogo, o la línea es ambigua.
- classificationSource:
  * "CatalogMatch" — coincide con entrada del catálogo
  * "AI" — clasificado por IA
  * "Fallback" — no se pudo clasificar
  * "Unknown" — línea no clasificable

REGLAS:
- Valores monetarios: números decimales con PUNTO como separador decimal (ej: 12.50).
- confidence entre 0.0 y 1.0.
- Cada línea del ticket debe ser un producto/servicio.
- UNIDAD DE MEDIDA (campo unit): Si el ticket indica unidad explícita (kg, L, ml, g, m), úsala. Si cuenta piezas sueltas o no indica, "U.".
- NUNCA incluyas la unidad dentro de originalText ni specificArticle; va SIEMPRE en el campo unit dedicado.
- Si un campo no es legible o no aparece, usa null para strings o 0 para números.
- NUNCA repitas líneas. Cada línea del ticket aparece una sola vez.
- Devuelve SIEMPRE JSON válido con este esquema exacto."#;

    let mut prompt = base.to_string();
    match catalog_json {
        Some(json) if !json.trim().is_empty() => {
            prompt.push_str("\n\nCATÁLOGO DE ARTÍCULOS (usar para clasificación):\n");
            prompt.push_str(json);
            prompt.push_str(
                "\n\nClasifica cada línea contra este catálogo:\n\
                 1. Si una línea coincide claramente con una entrada del catálogo (por nombre, keywords o descripción):\n\
                 \u{20}  - Pon genericArticleCode al código (\"code\") de esa entrada.\n\
                 \u{20}  - Pon classificationSource a \"CatalogMatch\".\n\
                 \u{20}  - Usa el vatRate del catálogo si está disponible.\n\
                 \u{20}  - Pon specificArticle EXACTAMENTE con el nombre (\"name\") del catálogo.\n\
                 2. Si no hay coincidencia exacta pero se parece a una categoría del catálogo:\n\
                 \u{20}  - Pon classificationSource \"AI\" y requiresReview true.\n\
                 3. Si no hay ninguna coincidencia:\n\
                 \u{20}  - Pon classificationSource \"Fallback\" y requiresReview true.",
            );
        }
        _ => {
            prompt.push_str(
                "\n\nNo hay catálogo disponible. Clasifica todas las líneas con classificationSource \"AI\". Pon requiresReview true para líneas inciertas.",
            );
        }
    }
    prompt
}

/// Catálogo de artículos genéricos activos, serializado como el post-procesador espera
/// (`{code, name, vatRate, keywords}`, solo entradas con `code` — mismo filtro que
/// `VisionProcessingUseCases.ProcessTicketAsync`). `None` si el catálogo está vacío o falla su
/// carga — el post-procesador marca todas las líneas para revisión (FR-009), nunca aborta.
pub fn build_catalog_json(conn: &Connection) -> Option<String> {
    #[derive(Serialize)]
    struct CatalogEntry {
        code: String,
        name: String,
        #[serde(rename = "vatRate")]
        vat_rate: Option<f64>,
        keywords: Option<String>,
    }

    let articles = crate::domain::catalog::list_generic_articles(conn).ok()?;
    let entries: Vec<CatalogEntry> = articles
        .into_iter()
        .filter(|a| a.is_active)
        .filter_map(|a| {
            a.code.map(|code| CatalogEntry {
                code,
                name: a.name,
                vat_rate: a.vat_rate,
                keywords: a.keywords,
            })
        })
        .collect();

    if entries.is_empty() {
        return None;
    }
    serde_json::to_string(&entries).ok()
}

// --- Adaptador HTTP (único, FR-002 de specs/015) -------------------------------------------------

/// Llama al proveedor de visión activo con la imagen (base64, se asume JPEG como en .NET —
/// `data:image/jpeg;base64,...`) y devuelve la extracción parseada. Cualquier fallo (red, HTTP no
/// 2xx, JSON inválido) se devuelve como `Err(String)` — el llamador (`process_ticket`) lo traduce
/// a `ProcessingStatus::Failed`, nunca deja escapar un panic (FR-002).
pub async fn analyze_image(
    config: &VisionConfig,
    base64_image: &str,
    catalog_json: Option<&str>,
) -> Result<FiscalExtractionResult, String> {
    let client = reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .build()
        .map_err(|e| format!("No se pudo construir el cliente HTTP: {e}"))?;

    let system_prompt = build_system_prompt(catalog_json);
    let payload = serde_json::json!({
        "model": config.model,
        "messages": [
            { "role": "system", "content": system_prompt },
            {
                "role": "user",
                "content": [{
                    "type": "image_url",
                    "image_url": { "url": format!("data:image/jpeg;base64,{base64_image}") }
                }]
            }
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
        .map_err(|e| format!("Vision API ({}) request failed: {e}", config.provider_name))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!(
            "Vision API ({}) returned status {}: {body}",
            config.provider_name,
            status.as_u16()
        ));
    }

    let raw: serde_json::Value = response.json().await.map_err(|e| {
        format!(
            "Failed to parse vision response from {}: {e}",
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
                "Unexpected JSON structure in vision API response from {}",
                config.provider_name
            )
        })?;

    serde_json::from_str(content).map_err(|e| {
        format!(
            "Failed to parse vision response from {} as valid FiscalExtractionResult: {e}. Raw response: {content}",
            config.provider_name
        )
    })
}

// --- Adaptador CLI (specs/036-agent-cli-analysis-providers) ---------------------------------------
//
// Puerto de `ClaudeCodeCliVisionAdapter.cs`/`CliProcessRunner.cs` (.NET) para Claude Code CLI, más
// Codex CLI (nuevo, sin precedente .NET) por analogía — ver research.md de specs/036 para el
// contrato de invocación de cada uno, verificado contra ambos ejecutables reales.

/// Mayor que `TEST_TIMEOUT` (10s, `ai_providers::test_cli_connection`) por tratarse de una
/// operación de más duración (leer y analizar contenido real) — mismo valor que
/// `ClaudeCodeCliVisionAdapter.DefaultTimeout` en .NET (research.md, Decisión 5).
const CLI_ANALYSIS_TIMEOUT: Duration = Duration::from_secs(180);

/// Analiza un ticket invocando un proveedor CLI de visión (Claude Code, Codex) como subproceso no
/// interactivo. Mismo contrato de error que `analyze_image`: cualquier fallo (proceso no
/// encontrado, timeout, salida inválida) vuelve como `Err(String)`, nunca hace panic (FR-003).
pub async fn analyze_image_cli(
    provider_id: &str,
    command: &str,
    ticket_id: i64,
    image_path: &str,
    catalog_json: Option<&str>,
) -> Result<FiscalExtractionResult, String> {
    let system_prompt = build_system_prompt(catalog_json);

    if provider_id.eq_ignore_ascii_case("codex-cli") {
        analyze_image_cli_codex(command, ticket_id, image_path, &system_prompt).await
    } else {
        // Claude Code CLI es el camino por defecto — también para cualquier otra entrada de
        // catálogo con kind "Cli" que se añada por analogía en el futuro (FR-006), mismo
        // comportamiento verbatim de `ClaudeCodeCliVisionAdapter`.
        analyze_image_cli_claude(command, image_path, &system_prompt).await
    }
}

fn truncate_for_error(text: &str) -> String {
    truncate_str(text, 2000)
}

fn truncate_str(value: &str, max_len: usize) -> String {
    if value.chars().count() <= max_len {
        value.to_string()
    } else {
        let truncated: String = value.chars().take(max_len).collect();
        format!("{truncated}… (truncated)")
    }
}

/// `claude -p "<prompt>" --allowedTools Read --output-format json` — la CLI lee la imagen por su
/// ruta en disco vía su propia herramienta `Read` (research.md, Decisión 2; puerto verbatim de
/// `ClaudeCodeCliVisionAdapter.ProcessTicketImageAsync`/`BuildPrompt`).
async fn analyze_image_cli_claude(
    command: &str,
    image_path: &str,
    system_prompt: &str,
) -> Result<FiscalExtractionResult, String> {
    let prompt = format!(
        "Lee la imagen del ticket ubicada en esta ruta de fichero local: {image_path}\n\n{system_prompt}"
    );
    // `--add-dir <carpeta>` es imprescindible, no cosmético (hallazgo real de la validación en
    // vivo de esta spec): el `Read` de Claude Code CLI restringe su propio acceso a un directorio
    // de confianza que no tiene por qué incluir la carpeta de datos del agente (p. ej.
    // `%ProgramData%\GastosFamiliaresAgent\...`) — sin este flag, la CLI rechaza leer cualquier
    // imagen fuera de ese límite con un mensaje de "no tengo acceso al sistema de archivos...",
    // nunca con un error de proceso (por eso este bug no lo detectaba ningún test que no invocara
    // la CLI real).
    let image_dir = std::path::Path::new(image_path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());
    let args = [
        "-p",
        prompt.as_str(),
        "--allowedTools",
        "Read",
        "--add-dir",
        image_dir.as_str(),
        "--output-format",
        "json",
    ];

    let output = run_cli_analysis(command, &args).await?;

    if !output.status_success {
        return Err(format!(
            "CLI '{command}' exited with code {}: {}",
            output.exit_code,
            truncate_for_error(&output.stderr)
        ));
    }

    parse_claude_code_envelope(&output.stdout)
        .map_err(|e| format!("Failed to parse Claude Code CLI output: {e}"))
}

/// `claude -p ... --output-format json` envuelve la respuesta en
/// `{"type":"result","is_error":bool,"result":"...texto...",...}` — el JSON de
/// `FiscalExtractionResult` real vive *dentro* del campo string `result`, no en el nivel superior
/// del envoltorio, y puede venir envuelto en fences de markdown — puerto verbatim de
/// `ClaudeCodeCliVisionAdapter.ParseClaudeCodeEnvelope`/`ExtractJsonBlock`.
fn parse_claude_code_envelope(envelope_output: &str) -> Result<FiscalExtractionResult, String> {
    let envelope_json = extract_json_block(envelope_output)
        .ok_or_else(|| "Claude Code CLI did not return a JSON envelope on stdout.".to_string())?;

    let envelope: serde_json::Value = serde_json::from_str(&envelope_json)
        .map_err(|e| format!("Could not parse envelope as JSON: {e}"))?;

    if envelope
        .get("is_error")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        let error_text = envelope
            .get("result")
            .and_then(|v| v.as_str())
            .unwrap_or("(no detail)");
        return Err(format!("Claude Code CLI reported an error: {error_text}"));
    }

    let inner_text = envelope
        .get("result")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| envelope_json.clone());

    let extraction_json = extract_json_block(&inner_text).ok_or_else(|| {
        "Claude Code CLI 'result' field did not contain a JSON block.".to_string()
    })?;

    serde_json::from_str(&extraction_json).map_err(|e| {
        format!(
            "Deserialization failed: {e}. Raw output: {}",
            truncate_for_error(&extraction_json)
        )
    })
}

/// `codex exec -i <image> -s read-only --skip-git-repo-check -o <file> "<prompt>"` — Codex adjunta
/// la imagen directamente (`-i`, sin necesitar mencionarla en el prompt) y escribe su mensaje
/// final ya LIMPIO en `<file>` (sin el envoltorio `is_error`/`result` que sí tiene Claude) —
/// verificado contra el ejecutable real (`codex exec`, research.md Decisión 3). `stdout` lleva
/// ruido de diagnóstico (cabecera de sesión, avisos de conectores, recuento de tokens) — por eso
/// se lee siempre el fichero de `-o`, nunca `stdout`.
async fn analyze_image_cli_codex(
    command: &str,
    ticket_id: i64,
    image_path: &str,
    system_prompt: &str,
) -> Result<FiscalExtractionResult, String> {
    let output_file = std::env::temp_dir().join(format!(
        "gastos-agent-codex-vision-{ticket_id}-{}.json",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    let output_path = output_file.to_string_lossy().to_string();

    // El prompt viaja por stdin, no como argumento (`codex exec` lo lee de stdin cuando no se da
    // como posicional) — hallazgo real de la validación en vivo de esta spec: en Windows, `codex`
    // se resuelve como un shim `.cmd` de npm, y el reintento vía `cmd /C` (`run_cli`) reparte nueva-
    // mente los argumentos por el parseo de `cmd.exe`, frágil con texto largo/multilínea con
    // caracteres especiales (`&`, `|`, `^`, `%`) — pasar el prompt por stdin lo evita del todo.
    let args = [
        "exec",
        "-i",
        image_path,
        "-s",
        "read-only",
        "--skip-git-repo-check",
        "-o",
        output_path.as_str(),
    ];

    let run_result = run_cli_analysis_with_stdin(command, &args, system_prompt).await;
    // Best-effort: el fichero temporal se limpia en cualquier desenlace (éxito o fallo) — nunca
    // debe acumularse basura en el directorio temporal por un análisis fallido.
    let cleanup = || {
        let _ = std::fs::remove_file(&output_file);
    };

    let output = match run_result {
        Ok(o) => o,
        Err(e) => {
            cleanup();
            return Err(e);
        }
    };

    if !output.status_success {
        cleanup();
        return Err(format!(
            "CLI '{command}' exited with code {}: {}",
            output.exit_code,
            truncate_for_error(&output.stderr)
        ));
    }

    let final_message = match std::fs::read_to_string(&output_file) {
        Ok(s) => s,
        Err(e) => {
            cleanup();
            return Err(format!("CLI '{command}' did not write an output file: {e}"));
        }
    };
    cleanup();

    let extraction_json = extract_json_block(&final_message).ok_or_else(|| {
        format!(
            "CLI '{command}' output did not contain a JSON block. Raw output: {}",
            truncate_for_error(&final_message)
        )
    })?;

    serde_json::from_str(&extraction_json).map_err(|e| {
        format!(
            "Deserialization failed: {e}. Raw output: {}",
            truncate_for_error(&extraction_json)
        )
    })
}

/// Invoca `run_cli` (helper compartido, `ai_providers.rs`) con el timeout de análisis real y
/// traduce `CliRunError` al mismo tipo `Err(String)` que usa el resto de esta spec.
async fn run_cli_analysis(
    command: &str,
    args: &[&str],
) -> Result<crate::domain::ai_providers::CliOutput, String> {
    run_cli_analysis_with_stdin(command, args, None).await
}

/// Como `run_cli_analysis`, pero además escribe `stdin_data` (si se da) a la entrada estándar del
/// proceso — usado por Codex CLI para pasar el prompt sin depender del parseo de `argv`.
async fn run_cli_analysis_with_stdin(
    command: &str,
    args: &[&str],
    stdin_data: impl Into<Option<&str>>,
) -> Result<crate::domain::ai_providers::CliOutput, String> {
    match crate::domain::ai_providers::run_cli(
        command,
        args,
        CLI_ANALYSIS_TIMEOUT,
        stdin_data.into(),
    )
    .await
    {
        Ok(output) => Ok(output),
        Err(crate::domain::ai_providers::CliRunError::NotFound(msg)) => Err(msg),
        Err(crate::domain::ai_providers::CliRunError::TimedOut) => Err(format!(
            "CLI '{command}' timed out after {CLI_ANALYSIS_TIMEOUT:?}"
        )),
    }
}

/// Escaneo del primer bloque `{...}` balanceado, tolerando fences ```` ```json ... ``` ```` —
/// puerto de `ClaudeCodeCliVisionAdapter.ExtractJsonBlock` en .NET, reutilizado también por Codex
/// (research.md, Decisión 3) como red de seguridad si el modelo envuelve la respuesta en fences
/// pese a las instrucciones del prompt.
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

// --- Post-procesado (verbatim de PostProcessExtraction/PostProcessLine) -------------------------

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Nunca falla — cualquier condición inesperada por línea cae en los mismos defaults seguros que
/// el `catch` de `PostProcessExtraction` en .NET (FR-003, FR-009).
pub fn post_process_extraction(
    extraction: &mut FiscalExtractionResult,
    valid_codes: &std::collections::HashSet<String>,
    code_to_vat_rate: &std::collections::HashMap<String, f64>,
) {
    for line in &mut extraction.lines {
        post_process_line(line, valid_codes, code_to_vat_rate);
    }
}

fn post_process_line(
    line: &mut FiscalLineExtraction,
    valid_codes: &std::collections::HashSet<String>,
    code_to_vat_rate: &std::collections::HashMap<String, f64>,
) {
    // FR-003: valida el código de artículo genérico contra el catálogo.
    match &line.generic_article_code {
        Some(code) if !code.is_empty() => {
            let normalized = code.to_uppercase();
            if valid_codes.contains(&normalized) {
                if line.vat_rate == 0.0 || line.vat_rate == DEFAULT_SPANISH_VAT_RATE {
                    if let Some(catalog_rate) = code_to_vat_rate.get(&normalized) {
                        line.vat_rate = *catalog_rate;
                    }
                }
            } else {
                line.generic_article_code = Some("UNKNOWN".to_string());
                line.requires_review = true;
                line.classification_source = Some("Fallback".to_string());
            }
        }
        _ => {
            line.generic_article_code = Some("UNKNOWN".to_string());
            line.requires_review = true;
            line.classification_source = Some("Fallback".to_string());
        }
    }

    // FR-004: IVA por defecto 21% si falta.
    if line.vat_rate == 0.0 {
        line.vat_rate = DEFAULT_SPANISH_VAT_RATE;
    }

    if line.article_type.is_none() {
        line.article_type = Some("Other".to_string());
    }

    // FR-006: unidad por defecto "U." si la IA no la detectó.
    if line.unit.as_deref().unwrap_or("").trim().is_empty() {
        line.unit = Some("U.".to_string());
    }

    // FR-005: calcula base/cuota si faltan, tanto con IVA desglosado como incluido.
    if line.has_vat_breakdown {
        if line.tax_base == 0.0 && line.vat_amount == 0.0 && line.line_total > 0.0 {
            line.tax_base = round2(line.line_total / (1.0 + line.vat_rate / 100.0));
            line.vat_amount = round2(line.line_total - line.tax_base);
        }
    } else if line.tax_base == 0.0 && line.line_total > 0.0 {
        line.tax_base = round2(line.line_total / (1.0 + line.vat_rate / 100.0));
        line.vat_amount = round2(line.line_total - line.tax_base);
    }
}

/// Construye el catálogo de códigos válidos/tipo de IVA en el mismo formato que
/// `PostProcessExtraction` monta antes de recorrer las líneas.
pub fn build_validation_catalog(
    conn: &Connection,
) -> (
    std::collections::HashSet<String>,
    std::collections::HashMap<String, f64>,
) {
    let mut valid_codes = std::collections::HashSet::new();
    let mut code_to_vat_rate = std::collections::HashMap::new();

    if let Ok(articles) = crate::domain::catalog::list_generic_articles(conn) {
        for article in articles {
            if let Some(code) = article.code.filter(|c| !c.is_empty()) {
                let normalized = code.to_uppercase();
                if let Some(rate) = article.vat_rate {
                    code_to_vat_rate.insert(normalized.clone(), rate);
                }
                valid_codes.insert(normalized);
            }
        }
    }

    (valid_codes, code_to_vat_rate)
}

// --- Orquestación (equivalente a ProcessTicketAsync) ---------------------------------------------

/// El ticket con `ticket_id` debe existir ya en `Pending` con `image_path` (`create_pending`).
/// Nunca deja escapar un `panic`/`Err` de Rust por un fallo del proveedor de IA — un fallo de red
/// o de parseo marca el ticket `Failed` y se refleja en `error_message` (FR-002); un fallo al
/// cargar el catálogo o al guardar líneas se registra y se continúa con datos parciales (FR-009).
/// Recibe la conexión **por valor** (no `&Connection`) a propósito: `rusqlite::Connection` es
/// `Send` pero no `Sync`, así que una referencia `&Connection` viva a ambos lados de un punto
/// `.await` haría que este futuro no fuera `Send` — bloquearía `tokio::spawn` en el disparador
/// real (`crate::telegram::poller`, FR-004: "el procesado de IA nunca bloquea el bucle"). Con la
/// conexión movida, el estado que cruza el `.await` es la `Connection` propia (si), no una
/// referencia (no); las reborrow `&conn` de después del `.await` son locales, no forman parte del
/// estado guardado. El llamador de `rpc::dispatch` (que no necesita `spawn`) simplemente abre una
/// conexión nueva para esta operación en vez de reutilizar la compartida.
pub async fn process_ticket(
    conn: Connection,
    ticket_id: i64,
    image_base64: &str,
    config: &VisionConfig,
) -> Result<VisionProcessingResult, DomainError> {
    let header =
        crate::domain::tickets::get_header(&conn, ticket_id)?.ok_or(DomainError::NotFound)?;

    crate::domain::tickets::mark_processing(&conn, ticket_id)?;

    let catalog_json = build_catalog_json(&conn);

    // specs/036 (T003): branch por tipo de proveedor — HTTP sigue igual, CLI usa
    // `header.image_path` (ya en disco, no la copia base64) en vez del cuerpo HTTP. Mismo
    // contrato de error en ambos caminos: cualquier fallo aquí marca el ticket `Failed` sin
    // distinguir de dónde vino (FR-002/FR-003 de specs/036).
    let analysis_result = if config.kind.eq_ignore_ascii_case("Cli") {
        match header.image_path.as_deref() {
            Some(image_path) => {
                analyze_image_cli(
                    &config.provider_name,
                    &config.command,
                    ticket_id,
                    image_path,
                    catalog_json.as_deref(),
                )
                .await
            }
            None => Err("Ticket has no image_path — cannot analyze via CLI provider.".to_string()),
        }
    } else {
        analyze_image(config, image_base64, catalog_json.as_deref()).await
    };

    let mut extraction = match analysis_result {
        Ok(e) => e,
        Err(e) => {
            crate::domain::tickets::mark_failed(&conn, ticket_id)?;
            return Ok(VisionProcessingResult {
                extraction: None,
                is_duplicate: false,
                error_message: Some(format!("Vision processing failed: {e}")),
                provider_linked: false,
            });
        }
    };

    let (valid_codes, code_to_vat_rate) = build_validation_catalog(&conn);
    post_process_extraction(&mut extraction, &valid_codes, &code_to_vat_rate);

    // Enlace de proveedor (FR-007) — enlaza si hay coincidencia, si no guarda lo detectado.
    let mut provider_linked = false;
    let mut update = crate::domain::tickets::VisionExtractionUpdate {
        description: extraction.provider_name.clone(),
        ticket_number: extraction.ticket_number.clone(),
        cashier: extraction.cashier.clone(),
        ticket_date: extraction.ticket_date.clone(),
        tax_base: extraction.tax_base,
        vat_total: extraction.vat_total,
        total: extraction.total,
        confidence: Some(extraction.confidence),
        ..Default::default()
    };

    if let Some(provider_name) = extraction
        .provider_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        match crate::domain::providers::find_by_name_or_alias(&conn, provider_name) {
            Ok(Some(matched)) => {
                update.provider_id = Some(matched.id);
                provider_linked = true;
            }
            Ok(None) => {
                update.detected_provider_type = extraction.provider_type.clone();
                update.detected_address = extraction.provider_address.clone();
                update.detected_city = extraction.provider_city.clone();
                update.detected_postal_code = extraction.provider_postal_code.clone();
                update.detected_nif = extraction.provider_nif.clone();
                update.detected_phone = extraction.provider_phone.clone();
                update.detected_email = extraction.provider_email.clone();
                update.detected_website = extraction.provider_website.clone();
            }
            Err(_) => {
                // FR-009: continúa sin enlazar — el ticket igualmente se crea.
            }
        }
    }

    crate::domain::tickets::apply_vision_extraction(&conn, ticket_id, &update)?;

    // Guarda las líneas extraídas — un fallo aquí no aborta el ticket ya guardado (FR-009).
    for line in &extraction.lines {
        let ticket_line = crate::domain::tickets::TicketLine {
            id: None,
            ticket_id: Some(ticket_id),
            original_text: line.original_text.clone(),
            specific_article: line.specific_article.clone(),
            generic_article: None,
            category: None,
            quantity: line.quantity,
            unit: line.unit.clone(),
            unit_price: line.unit_price,
            line_total: line.line_total,
            vat_rate: line.vat_rate,
            confidence: Some(line.confidence),
            generic_article_code: line.generic_article_code.clone(),
            article_type: line.article_type.clone(),
            has_vat_breakdown: Some(line.has_vat_breakdown),
            tax_base: Some(line.tax_base),
            vat_amount: Some(line.vat_amount),
            requires_review: Some(line.requires_review),
            classification_source: line.classification_source.clone(),
        };
        let _ = crate::domain::tickets::insert_line(&conn, ticket_id, &ticket_line);
    }

    // FR-008: duplicado si coincide proveedor + fecha + total con otro ticket.
    let is_duplicate = match (&extraction.provider_name, &extraction.ticket_date) {
        (Some(name), Some(date)) if !name.trim().is_empty() && extraction.total > 0.0 => {
            crate::domain::tickets::count_duplicates(&conn, name, date, extraction.total, ticket_id)
                .unwrap_or(0)
                > 0
        }
        _ => false,
    };

    let _ = header; // ya releído arriba solo para confirmar existencia (mismo paso que .NET)

    Ok(VisionProcessingResult {
        extraction: Some(extraction),
        is_duplicate,
        error_message: None,
        provider_linked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn line(
        code: Option<&str>,
        vat_rate: f64,
        line_total: f64,
        has_breakdown: bool,
        unit: Option<&str>,
    ) -> FiscalLineExtraction {
        FiscalLineExtraction {
            original_text: "línea".to_string(),
            generic_article_code: code.map(str::to_string),
            vat_rate,
            line_total,
            has_vat_breakdown: has_breakdown,
            unit: unit.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn post_process_line_codigo_no_en_catalogo_fuerza_unknown_fr003() {
        let mut l = line(Some("XYZ"), 0.0, 10.0, false, None);
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.generic_article_code.as_deref(), Some("UNKNOWN"));
        assert!(l.requires_review);
        assert_eq!(l.classification_source.as_deref(), Some("Fallback"));
    }

    #[test]
    fn post_process_line_sin_codigo_fuerza_unknown_fr003() {
        let mut l = line(None, 0.0, 10.0, false, None);
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.generic_article_code.as_deref(), Some("UNKNOWN"));
        assert!(l.requires_review);
    }

    #[test]
    fn post_process_line_codigo_en_catalogo_usa_iva_del_catalogo_fr004() {
        let mut valid = HashSet::new();
        valid.insert("LECHE".to_string());
        let mut rates = HashMap::new();
        rates.insert("LECHE".to_string(), 4.0);

        let mut l = line(Some("leche"), 0.0, 10.0, false, None);
        post_process_line(&mut l, &valid, &rates);
        // Coincidencia case-insensitive contra el catálogo — el código de la IA se conserva tal
        // cual (mismo comportamiento que el `HashSet<string>` case-insensitive de .NET, que no
        // reescribe `GenericArticleCode` al validarlo).
        assert_eq!(l.generic_article_code.as_deref(), Some("leche"));
        assert!(!l.requires_review);
        assert_eq!(l.vat_rate, 4.0);
    }

    #[test]
    fn post_process_line_sin_iva_usa_21_por_defecto_fr004() {
        let mut l = line(None, 0.0, 10.0, false, None);
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.vat_rate, DEFAULT_SPANISH_VAT_RATE);
    }

    #[test]
    fn post_process_line_sin_unidad_usa_u_por_defecto_fr006() {
        let mut l = line(None, 21.0, 10.0, false, None);
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.unit.as_deref(), Some("U."));
    }

    #[test]
    fn post_process_line_respeta_unidad_detectada_fr006() {
        let mut l = line(None, 21.0, 10.0, false, Some("Kg"));
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.unit.as_deref(), Some("Kg"));
    }

    #[test]
    fn post_process_line_iva_incluido_calcula_base_y_cuota_fr005() {
        // 12.10 con IVA incluido al 21% -> base 10.00, cuota 2.10
        let mut l = line(None, 21.0, 12.10, false, None);
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.tax_base, 10.0);
        assert_eq!(l.vat_amount, 2.10);
    }

    #[test]
    fn post_process_line_iva_desglosado_calcula_base_y_cuota_si_faltan_fr005() {
        let mut l = line(None, 10.0, 11.0, true, None);
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.tax_base, 10.0);
        assert_eq!(l.vat_amount, 1.0);
    }

    #[test]
    fn post_process_line_no_recalcula_si_base_ya_viene_rellena() {
        let mut l = FiscalLineExtraction {
            vat_rate: 21.0,
            line_total: 12.10,
            tax_base: 9.5, // valor ya presente, distinto del calculado — no se toca
            vat_amount: 2.6,
            has_vat_breakdown: false,
            ..Default::default()
        };
        post_process_line(&mut l, &HashSet::new(), &HashMap::new());
        assert_eq!(l.tax_base, 9.5);
        assert_eq!(l.vat_amount, 2.6);
    }

    #[test]
    fn build_system_prompt_sin_catalogo_menciona_ai_para_todo() {
        let prompt = build_system_prompt(None);
        assert!(prompt.contains("No hay catálogo disponible"));
    }

    #[test]
    fn build_system_prompt_con_catalogo_lo_incluye() {
        let prompt = build_system_prompt(Some(r#"[{"code":"LECHE"}]"#));
        assert!(prompt.contains("CATÁLOGO DE ARTÍCULOS"));
        assert!(prompt.contains("LECHE"));
    }

    #[tokio::test]
    async fn analyze_image_puerto_cerrado_nunca_hace_panic_fr002() {
        let config = VisionConfig {
            api_key: "sk-test".to_string(),
            model: "test-model".to_string(),
            base_url: "http://127.0.0.1:1".to_string(),
            provider_name: "custom".to_string(),
            kind: "Http".to_string(),
            command: String::new(),
        };
        let result = analyze_image(&config, "AAAA", None).await;
        assert!(result.is_err());
    }

    // --- specs/036: extract_json_block / parse_claude_code_envelope ---------------------------

    #[test]
    fn extract_json_block_bloque_desnudo_sin_fences() {
        let text = r#"algo de ruido {"a":1,"b":{"c":2}} más ruido"#;
        let block = extract_json_block(text).unwrap();
        assert_eq!(block, r#"{"a":1,"b":{"c":2}}"#);
    }

    #[test]
    fn extract_json_block_con_fence_json() {
        let text = "Aquí tienes el resultado:\n```json\n{\"a\":1}\n```\nGracias";
        let block = extract_json_block(text).unwrap();
        assert_eq!(block, r#"{"a":1}"#);
    }

    #[test]
    fn extract_json_block_texto_vacio_devuelve_none() {
        assert!(extract_json_block("").is_none());
        assert!(extract_json_block("   ").is_none());
        assert!(extract_json_block("sin llaves aquí").is_none());
    }

    #[test]
    fn parse_claude_code_envelope_camino_feliz() {
        let envelope = r#"{"type":"result","is_error":false,"result":"{\"providerName\":\"Mercadona\",\"total\":12.5,\"lines\":[]}"}"#;
        let extraction = parse_claude_code_envelope(envelope).unwrap();
        assert_eq!(extraction.provider_name.as_deref(), Some("Mercadona"));
        assert_eq!(extraction.total, 12.5);
    }

    #[test]
    fn parse_claude_code_envelope_result_con_fence_markdown() {
        let envelope = r#"{"type":"result","is_error":false,"result":"Aquí está:\n```json\n{\"providerName\":\"Carrefour\",\"total\":3.0,\"lines\":[]}\n```"}"#;
        let extraction = parse_claude_code_envelope(envelope).unwrap();
        assert_eq!(extraction.provider_name.as_deref(), Some("Carrefour"));
    }

    #[test]
    fn parse_claude_code_envelope_is_error_propaga_fallo() {
        let envelope = r#"{"type":"result","is_error":true,"result":"rate limit exceeded"}"#;
        let err = parse_claude_code_envelope(envelope).unwrap_err();
        assert!(err.contains("rate limit exceeded"), "{err}");
    }

    #[test]
    fn parse_claude_code_envelope_sin_envoltorio_json_falla_sin_panic() {
        let err = parse_claude_code_envelope("esto no es JSON en absoluto").unwrap_err();
        assert!(err.contains("did not return a JSON envelope"), "{err}");
    }

    #[tokio::test]
    async fn analyze_image_cli_comando_inexistente_nunca_hace_panic_fr003() {
        // Puerto de FR-003 (specs/036): un comando CLI que no existe en el PATH nunca debe hacer
        // panic — siempre `Err(String)`.
        let result = analyze_image_cli(
            "claude-code-cli",
            "este-comando-no-existe-en-el-path-xyz",
            1,
            "C:/no/existe.jpg",
            None,
        )
        .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn analyze_image_cli_codex_comando_inexistente_nunca_hace_panic_fr003() {
        let result = analyze_image_cli(
            "codex-cli",
            "este-comando-no-existe-en-el-path-xyz",
            1,
            "C:/no/existe.jpg",
            None,
        )
        .await;
        assert!(result.is_err());
    }
}
