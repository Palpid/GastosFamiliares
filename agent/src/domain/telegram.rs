//! Bot de Telegram (`specs/032-agent-telegram-bot`) — lógica pura del negocio (control de
//! acceso, formato del resumen, parseo de callbacks, validación de ficheros de backup), sin
//! saber nada de HTTP ni de la API de Telegram (eso vive en `crate::telegram`, igual que
//! `domain::backups` no sabe nada de SQLite en detalle vs. filesystem — separación puerto/
//! adaptador, Principio I de la constitución). Puerto de
//! `TelegramMessageHandler`/`TelegramBotClientWrapper` — mismo texto, mismo escapado, misma tabla
//! de ancho fijo.

use crate::domain::vision_processing::{FiscalExtractionResult, FiscalLineExtraction};

/// Escapa los caracteres especiales del Markdown "legacy" de Telegram (`_ * `` [`) en texto
/// derivado de OCR/IA — mismo criterio que `TelegramMessageHandler.EscapeMarkdown` (FR-007): el
/// backslash se escapa primero para no doblemente escapar los que introduce el propio método.
pub fn escape_markdown(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('_', "\\_")
        .replace('*', "\\*")
        .replace('`', "\\`")
        .replace('[', "\\[")
}

/// Botón inline: `(texto visible, callback_data)`.
pub type Button = (String, String);

/// FR-005: parsea `"<acción>:<ticketId>"`. `None` si el formato no encaja (acción vacía, sin
/// `:`, o `ticketId` no numérico) — mismo criterio que el `int.TryParse` de .NET (FR-005:
/// "callback malformado... respuesta de error específica, nunca una excepción").
pub fn parse_callback_data(data: &str) -> Option<(String, i64)> {
    let (action, id_str) = data.split_once(':')?;
    if action.is_empty() {
        return None;
    }
    let ticket_id: i64 = id_str.parse().ok()?;
    Some((action.to_string(), ticket_id))
}

/// FR-009: solo `backup_*.zip` (case-insensitive) se acepta como fichero de backup recibido por
/// Telegram — cualquier otro documento se rechaza.
pub fn is_valid_backup_filename(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    lower.starts_with("backup_") && lower.ends_with(".zip")
}

fn pad(text: &str, width: usize, right_align: bool) -> String {
    let trimmed: String = text.chars().take(width).collect();
    let missing = width.saturating_sub(trimmed.chars().count());
    let padding = " ".repeat(missing);
    if right_align {
        format!("{padding}{trimmed}")
    } else {
        format!("{trimmed}{padding}")
    }
}

/// FR-006: tabla de ancho fijo dentro de un bloque de código Markdown — la única forma fiable de
/// alinear columnas en un mensaje de chat. Las líneas para revisar llevan un `*` final en la
/// columna de importe (ASCII plano, no un emoji, para no romper la aritmética de anchos).
fn build_lines_table(lines: &[FiscalLineExtraction]) -> String {
    const NAME_WIDTH: usize = 14;
    const QTY_WIDTH: usize = 9;
    const PRICE_WIDTH: usize = 7;
    const TOTAL_WIDTH: usize = 7;

    let mut table = String::new();
    table.push_str("```\n");
    table.push_str(&format!(
        "{} {} {} {}\n",
        pad("Producto", NAME_WIDTH, false),
        pad("Cant.", QTY_WIDTH, true),
        pad("Precio", PRICE_WIDTH, true),
        pad("Total", TOTAL_WIDTH, true),
    ));

    for line in lines {
        let line_text = line
            .specific_article
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&line.original_text);
        let unit = line
            .unit
            .as_deref()
            .filter(|u| !u.trim().is_empty() && *u != "U.")
            .unwrap_or("");
        let qty_text = format!("{}{}", trim_trailing_zeros(line.quantity), unit);
        let flag = if line.requires_review { "*" } else { "" };

        table.push_str(&format!(
            "{} {} {} {}\n",
            pad(line_text, NAME_WIDTH, false),
            pad(&qty_text, QTY_WIDTH, true),
            pad(&format!("{:.2}", line.unit_price), PRICE_WIDTH, true),
            pad(&format!("{:.2}{flag}", line.line_total), TOTAL_WIDTH, true),
        ));
    }

    table.push_str("```\n");
    table
}

/// Formato `"0.###"` de .NET: hasta 3 decimales, sin ceros de más.
fn trim_trailing_zeros(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// Resultado de un ticket ya procesado (equivalente reducido de `VisionProcessingResult` — solo
/// lo que el resumen necesita).
pub struct SummaryInput<'a> {
    pub ticket_id: i64,
    pub extraction: &'a FiscalExtractionResult,
    pub is_duplicate: bool,
    pub provider_linked: bool,
}

/// FR-006/FR-008: construye el texto del resumen (Markdown) y los botones inline — mismo
/// contenido/orden que `ProcessAndSendSummaryAsync` + `BuildLinesTable` en .NET.
pub fn build_summary(input: &SummaryInput) -> (String, Vec<Button>) {
    let e = input.extraction;
    let mut summary = String::new();

    if input.is_duplicate {
        summary.push_str("⚠️ *Posible duplicado detectado*\n\n");
    }

    summary.push_str(&format!("📋 *Resumen del ticket* — #{}\n", input.ticket_id));
    if let Some(name) = e.provider_name.as_deref().filter(|s| !s.trim().is_empty()) {
        summary.push_str(&format!("🏪 Comercio: {}\n", escape_markdown(name)));
    }
    if let Some(date) = &e.ticket_date {
        summary.push_str(&format!("📅 Fecha: {}\n", reformat_date_ddmmyyyy(date)));
    }
    if let Some(number) = e.ticket_number.as_deref().filter(|s| !s.trim().is_empty()) {
        summary.push_str(&format!("🔢 Número: {}\n", escape_markdown(number)));
    }
    if let Some(cashier) = e.cashier.as_deref().filter(|s| !s.trim().is_empty()) {
        summary.push_str(&format!("👤 Cajero/a: {}\n", escape_markdown(cashier)));
    }

    summary.push('\n');
    summary.push_str(&format!("🛒 *Líneas* ({})\n", e.lines.len()));
    summary.push_str(&build_lines_table(&e.lines));

    let review_count = e.lines.iter().filter(|l| l.requires_review).count();
    if review_count > 0 {
        summary.push('\n');
        summary.push_str(&format!(
            "⚠️ {review_count} de {} líneas marcadas con \\* no tienen artículo genérico asignado — revísalas en el backoffice\n",
            e.lines.len()
        ));
    }

    summary.push('\n');
    if e.has_vat_breakdown {
        summary.push_str(&format!(
            "💶 Base imponible: {}\n",
            format_euros(e.tax_base)
        ));
        summary.push_str(&format!("💶 IVA: {}\n", format_euros(e.vat_total)));
    }
    summary.push_str(&format!("💰 *Total: {}*\n", format_euros(e.total)));
    summary.push_str(&format!(
        "🎯 Confianza global: {:.0}%\n",
        e.confidence * 100.0
    ));

    let mut buttons = vec![
        (
            "✅ Confirmar".to_string(),
            format!("validate:{}", input.ticket_id),
        ),
        (
            "❌ Rechazar".to_string(),
            format!("reject:{}", input.ticket_id),
        ),
        (
            "🔄 Revisar".to_string(),
            format!("review:{}", input.ticket_id),
        ),
    ];

    // FR-008: establecimiento no reconocido — aviso al principio + botón de alta.
    if !input.provider_linked {
        if let Some(name) = e.provider_name.as_deref().filter(|s| !s.trim().is_empty()) {
            summary = format!(
                "❓ Establecimiento no reconocido: *{}*\n\n{summary}",
                escape_markdown(name)
            );
            buttons.push((
                "🏪 Dar de alta establecimiento".to_string(),
                format!("createprovider:{}", input.ticket_id),
            ));
        }
    }

    (summary, buttons)
}

fn reformat_date_ddmmyyyy(iso_date: &str) -> String {
    let parts: Vec<&str> = iso_date.splitn(3, '-').collect();
    match parts.as_slice() {
        [y, m, d] => format!("{d}/{m}/{y}"),
        _ => iso_date.to_string(),
    }
}

fn format_euros(v: f64) -> String {
    // es-ES: coma decimal, símbolo € al final — mismo formato que `{0:C}` con CultureInfo es-ES.
    format!("{:.2} €", v).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_markdown_escapa_los_5_caracteres_especiales_fr007() {
        assert_eq!(escape_markdown("a_b*c`d[e\\f"), "a\\_b\\*c\\`d\\[e\\\\f");
    }

    #[test]
    fn escape_markdown_texto_normal_no_cambia() {
        assert_eq!(escape_markdown("Mercadona"), "Mercadona");
    }

    #[test]
    fn parse_callback_data_valido() {
        assert_eq!(
            parse_callback_data("validate:42"),
            Some(("validate".to_string(), 42))
        );
    }

    #[test]
    fn parse_callback_data_sin_dos_puntos_es_none_fr005() {
        assert_eq!(parse_callback_data("validate"), None);
    }

    #[test]
    fn parse_callback_data_id_no_numerico_es_none_fr005() {
        assert_eq!(parse_callback_data("validate:abc"), None);
    }

    #[test]
    fn parse_callback_data_accion_vacia_es_none() {
        assert_eq!(parse_callback_data(":42"), None);
    }

    #[test]
    fn is_valid_backup_filename_acepta_patron_esperado_fr009() {
        assert!(is_valid_backup_filename("backup_20260825_030000.zip"));
        assert!(is_valid_backup_filename("BACKUP_X.ZIP"));
    }

    #[test]
    fn is_valid_backup_filename_rechaza_otros_ficheros_fr009() {
        assert!(!is_valid_backup_filename("documento.pdf"));
        assert!(!is_valid_backup_filename("backup_sin_extension"));
        assert!(!is_valid_backup_filename("no_es_backup.zip"));
    }

    fn sample_extraction() -> FiscalExtractionResult {
        FiscalExtractionResult {
            provider_name: Some("Mercadona".to_string()),
            ticket_date: Some("2026-08-25".to_string()),
            total: 12.5,
            confidence: 0.95,
            lines: vec![FiscalLineExtraction {
                original_text: "LECHE".to_string(),
                specific_article: Some("Leche semidesnatada".to_string()),
                quantity: 2.0,
                unit: Some("U.".to_string()),
                unit_price: 1.0,
                line_total: 2.0,
                requires_review: false,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn build_summary_incluye_comercio_fecha_y_total_fr006() {
        let extraction = sample_extraction();
        let input = SummaryInput {
            ticket_id: 7,
            extraction: &extraction,
            is_duplicate: false,
            provider_linked: true,
        };
        let (text, buttons) = build_summary(&input);
        assert!(text.contains("Mercadona"));
        assert!(text.contains("25/08/2026"));
        assert!(text.contains("12,50 €"));
        assert_eq!(buttons.len(), 3); // sin botón de alta — proveedor ya enlazado
    }

    #[test]
    fn build_summary_proveedor_no_enlazado_antepone_aviso_y_anade_boton_fr008() {
        let extraction = sample_extraction();
        let input = SummaryInput {
            ticket_id: 7,
            extraction: &extraction,
            is_duplicate: false,
            provider_linked: false,
        };
        let (text, buttons) = build_summary(&input);
        assert!(text.starts_with("❓ Establecimiento no reconocido"));
        assert_eq!(buttons.len(), 4);
        assert_eq!(buttons[3].1, "createprovider:7");
    }

    #[test]
    fn build_summary_duplicado_antepone_aviso_fr008() {
        let extraction = sample_extraction();
        let input = SummaryInput {
            ticket_id: 7,
            extraction: &extraction,
            is_duplicate: true,
            provider_linked: true,
        };
        let (text, _) = build_summary(&input);
        assert!(text.contains("Posible duplicado detectado"));
    }

    #[test]
    fn build_summary_lineas_para_revisar_se_cuentan_fr006() {
        let mut extraction = sample_extraction();
        extraction.lines.push(FiscalLineExtraction {
            original_text: "??".to_string(),
            requires_review: true,
            ..Default::default()
        });
        let input = SummaryInput {
            ticket_id: 7,
            extraction: &extraction,
            is_duplicate: false,
            provider_linked: true,
        };
        let (text, _) = build_summary(&input);
        assert!(text.contains("1 de 2 líneas marcadas"));
    }
}
