//! Capacidad completa de tickets (`specs/018-agent-ticket-lifecycle`), extiende la capacidad de
//! referencia mínima de solo lectura portada en la Fase 6 de `specs/017-remote-local-agent`
//! (T040) al ciclo de vida entero ya CONFIRMED en `specs/002-ticket-review-lifecycle` +
//! `specs/003-expense-splits`: revisión completa, gasto manual, transición de estado, borrado en
//! cascada, navegación y normalización de línea — mismo modelo de negocio que el backend .NET
//! (`TicketReviewUseCases`, `TicketUseCases`, `TicketValidationUseCases`,
//! `TicketManualExpenseUseCases`), sin reinterpretarlo.

use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

const PERCENTAGE_TOLERANCE: f64 = 0.01;

/// Error de dominio, independiente de HTTP — `rpc::dispatch` lo traduce al código de estado
/// correspondiente (`contracts/rpc-operations.md`, mapeo de errores).
#[derive(Debug)]
pub enum DomainError {
    NotFound,
    Validation(String),
    /// Conflicto de estado (equivalente a `InvalidOperationException`→409 en el .NET original,
    /// `contracts/http-api-gateway.md` §4) — p. ej. cambiar la contraseña de un miembro sin
    /// `username` (`specs/019-agent-member-management` FR-002).
    Conflict(String),
    Internal(String),
}

impl From<rusqlite::Error> for DomainError {
    fn from(e: rusqlite::Error) -> Self {
        DomainError::Internal(e.to_string())
    }
}

// --- DTOs (mismos campos/nombres JSON que Application/DTOs/TicketDtos.cs, camelCase) ----------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TicketResponse {
    pub id: i64,
    pub image_path: Option<String>,
    pub ticket_date: String,
    pub received_date: String,
    pub registered_by_member_id: i64,
    pub processing_status: String,
    pub validation_status: String,
    pub provider_id: Option<i64>,
    pub location_id: Option<i64>,
    pub ticket_number: Option<String>,
    pub cashier: Option<String>,
    pub tax_base: f64,
    pub vat_total: f64,
    pub total: f64,
    #[serde(rename = "type")]
    pub ticket_type: String,
    pub entry_method: String,
    pub confidence: Option<f64>,
    pub description: Option<String>,
    // specs/031-agent-ticket-capture-vision FR-007 — proveedor detectado por IA sin coincidencia
    // en catálogo (mutuamente excluyente con `provider_id`: uno u otro, nunca ambos a la vez).
    pub detected_provider_type: Option<String>,
    pub detected_address: Option<String>,
    pub detected_city: Option<String>,
    pub detected_postal_code: Option<String>,
    pub detected_nif: Option<String>,
    pub detected_phone: Option<String>,
    pub detected_email: Option<String>,
    pub detected_website: Option<String>,
    // specs/038-bank-reconciliation FR-011: visible al consultar el ticket que un movimiento
    // bancario está vinculado, con acceso directo a él.
    pub bank_statement_record_id: Option<i64>,
    // specs/039-advanced-bank-reconciliation: cuenta/tarjeta con la que se pagó — independiente
    // de si existe un bank_statement_record para esta compra (modo B de FR-003).
    pub payment_account_id: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct TicketLine {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub ticket_id: Option<i64>,
    pub original_text: String,
    pub specific_article: Option<String>,
    pub generic_article: Option<String>,
    pub category: Option<String>,
    pub quantity: f64,
    pub unit: Option<String>,
    pub unit_price: f64,
    pub line_total: f64,
    pub vat_rate: f64,
    #[serde(default)]
    pub confidence: Option<f64>,
    pub generic_article_code: Option<String>,
    pub article_type: Option<String>,
    pub has_vat_breakdown: Option<bool>,
    pub tax_base: Option<f64>,
    pub vat_amount: Option<f64>,
    pub requires_review: Option<bool>,
    pub classification_source: Option<String>,
}

/// Forma compartida por `expense_splits` y `contribution_splits` (misma estructura, distinta
/// tabla — igual que `ExpenseSplitDto`/`ContributionSplitDto` del backend .NET).
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SplitDto {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub ticket_id: Option<i64>,
    pub member_id: i64,
    pub percentage: f64,
    pub amount: f64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TicketDetail {
    #[serde(flatten)]
    pub header: TicketResponse,
    pub lines: Vec<TicketLine>,
    pub expense_splits: Vec<SplitDto>,
    pub contribution_splits: Vec<SplitDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TicketFilter {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub member_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveTicketReviewRequest {
    pub provider_id: Option<i64>,
    pub location_id: Option<i64>,
    pub ticket_number: Option<String>,
    pub cashier: Option<String>,
    pub tax_base: f64,
    pub vat_total: f64,
    pub total: f64,
    pub description: Option<String>,
    #[serde(default)]
    pub lines: Vec<TicketLine>,
    #[serde(default)]
    pub expense_splits: Vec<SplitDto>,
    #[serde(default)]
    pub contribution_splits: Vec<SplitDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateManualExpenseRequest {
    pub ticket_date: String,
    pub registered_by_member_id: i64,
    pub provider_id: Option<i64>,
    pub location_id: Option<i64>,
    pub ticket_number: Option<String>,
    pub cashier: Option<String>,
    pub tax_base: f64,
    pub vat_total: f64,
    pub total: f64,
    pub description: Option<String>,
    #[serde(default)]
    pub lines: Vec<TicketLine>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketStatusResult {
    pub id: i64,
    pub validation_status: String,
    pub processing_status: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizeResult {
    pub specific_text: String,
    pub generic_article_name: Option<String>,
    pub generic_article_id: Option<i64>,
    pub category_name: Option<String>,
    pub found: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketImage {
    pub content_type: String,
    pub data_base64: String,
}

const TICKET_COLUMNS: &str = "id, description, ticket_date, total, image_path, received_date, \
    registered_by_member_id, processing_status, validation_status, provider_id, location_id, \
    ticket_number, cashier, tax_base, vat_total, type, entry_method, confidence, \
    detected_provider_type, detected_address, detected_city, detected_postal_code, \
    detected_nif, detected_phone, detected_email, detected_website, bank_statement_record_id, \
    payment_account_id";

fn map_ticket_row(row: &Row) -> rusqlite::Result<TicketResponse> {
    Ok(TicketResponse {
        id: row.get(0)?,
        description: row.get(1)?,
        ticket_date: row.get(2)?,
        total: row.get(3)?,
        image_path: row.get(4)?,
        received_date: row.get(5)?,
        registered_by_member_id: row.get(6)?,
        processing_status: row.get(7)?,
        validation_status: row.get(8)?,
        provider_id: row.get(9)?,
        location_id: row.get(10)?,
        ticket_number: row.get(11)?,
        cashier: row.get(12)?,
        tax_base: row.get(13)?,
        vat_total: row.get(14)?,
        ticket_type: row.get(15)?,
        entry_method: row.get(16)?,
        confidence: row.get(17)?,
        detected_provider_type: row.get(18)?,
        detected_address: row.get(19)?,
        detected_city: row.get(20)?,
        detected_postal_code: row.get(21)?,
        detected_nif: row.get(22)?,
        detected_phone: row.get(23)?,
        detected_email: row.get(24)?,
        detected_website: row.get(25)?,
        bank_statement_record_id: row.get(26)?,
        payment_account_id: row.get(27)?,
    })
}

/// specs/039-advanced-bank-reconciliation: marca con qué cuenta/tarjeta se pagó un ticket,
/// independiente de que exista o no un `bank_statement_record` para esa compra (modo B de FR-003
/// — solo hay cargo agregado de la liquidación, sin extracto de tarjeta detallado).
pub fn set_payment_account(
    conn: &Connection,
    ticket_id: i64,
    payment_account_id: Option<i64>,
) -> Result<TicketResponse, DomainError> {
    let updated = conn.execute(
        "UPDATE tickets SET payment_account_id = ?1 WHERE id = ?2",
        rusqlite::params![payment_account_id, ticket_id],
    )?;
    if updated == 0 {
        return Err(DomainError::NotFound);
    }

    // specs/040-family-contributions FR-008: mismo hook que bank_import.rs::confirm_one, pero
    // para el flujo manual (ticket sin bank_statement_record, marcado con su cuenta de pago).
    if let Some(account_id) = payment_account_id {
        crate::domain::family_contributions::propose_direct_payment_for_personal_account(
            conn, ticket_id, account_id,
        )?;
    }

    get_header(conn, ticket_id)?.ok_or(DomainError::NotFound)
}

fn opt_bool_to_i(b: Option<bool>) -> Option<i64> {
    b.map(|v| if v { 1 } else { 0 })
}

fn i_to_opt_bool(i: Option<i64>) -> Option<bool> {
    i.map(|v| v != 0)
}

// --- US1: revisión completa (T004/T005) ---------------------------------------------------------

/// Carga el ticket completo (cabecera, líneas, ambos tipos de reparto). `404` si no existe.
pub fn get_detail(conn: &Connection, ticket_id: i64) -> Result<TicketDetail, DomainError> {
    let header = get_header(conn, ticket_id)?.ok_or(DomainError::NotFound)?;

    let mut lines_stmt = conn.prepare(
        "SELECT id, ticket_id, original_text, specific_article, generic_article, category, \
         quantity, unit, unit_price, line_total, vat_rate, confidence, generic_article_code, \
         article_type, has_vat_breakdown, tax_base, vat_amount, requires_review, \
         classification_source FROM ticket_lines WHERE ticket_id = ?1 ORDER BY id",
    )?;
    let lines = lines_stmt
        .query_map([ticket_id], map_line_row)?
        .collect::<Result<Vec<_>, _>>()?;

    let expense_splits = load_splits(conn, "expense_splits", ticket_id)?;
    let contribution_splits = load_splits(conn, "contribution_splits", ticket_id)?;

    Ok(TicketDetail {
        header,
        lines,
        expense_splits,
        contribution_splits,
    })
}

/// `pub(crate)` — reutilizado por `domain::vision_processing`
/// (`specs/031-agent-ticket-capture-vision`) para releer el ticket recién creado antes de
/// procesarlo.
pub(crate) fn get_header(
    conn: &Connection,
    ticket_id: i64,
) -> Result<Option<TicketResponse>, DomainError> {
    conn.query_row(
        &format!("SELECT {TICKET_COLUMNS} FROM tickets WHERE id = ?1"),
        [ticket_id],
        map_ticket_row,
    )
    .optional()
    .map_err(DomainError::from)
}

fn map_line_row(row: &Row) -> rusqlite::Result<TicketLine> {
    Ok(TicketLine {
        id: row.get(0)?,
        ticket_id: row.get(1)?,
        original_text: row.get(2)?,
        specific_article: row.get(3)?,
        generic_article: row.get(4)?,
        category: row.get(5)?,
        quantity: row.get(6)?,
        unit: row.get(7)?,
        unit_price: row.get(8)?,
        line_total: row.get(9)?,
        vat_rate: row.get(10)?,
        confidence: row.get(11)?,
        generic_article_code: row.get(12)?,
        article_type: row.get(13)?,
        has_vat_breakdown: i_to_opt_bool(row.get(14)?),
        tax_base: row.get(15)?,
        vat_amount: row.get(16)?,
        requires_review: i_to_opt_bool(row.get(17)?),
        classification_source: row.get(18)?,
    })
}

fn load_splits(
    conn: &Connection,
    table: &str,
    ticket_id: i64,
) -> Result<Vec<SplitDto>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT id, ticket_id, member_id, percentage, amount FROM {table} WHERE ticket_id = ?1 ORDER BY id"
    ))?;
    let splits = stmt
        .query_map([ticket_id], |row| {
            Ok(SplitDto {
                id: row.get(0)?,
                ticket_id: row.get(1)?,
                member_id: row.get(2)?,
                percentage: row.get(3)?,
                amount: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(splits)
}

fn validate_split_sums(splits: &[SplitDto], ticket_total: f64) -> Result<(), DomainError> {
    if splits.is_empty() {
        return Ok(());
    }
    let pct_sum: f64 = splits.iter().map(|s| s.percentage).sum();
    if (pct_sum - 100.0).abs() > PERCENTAGE_TOLERANCE {
        return Err(DomainError::Validation(format!(
            "La suma de porcentajes de los repartos es {pct_sum:.2}% pero debe ser 100%"
        )));
    }
    let amount_sum: f64 = splits.iter().map(|s| s.amount).sum();
    let tolerance = f64::max(
        PERCENTAGE_TOLERANCE,
        ticket_total.abs() * PERCENTAGE_TOLERANCE / 100.0,
    );
    if (amount_sum - ticket_total).abs() > tolerance {
        return Err(DomainError::Validation(format!(
            "La suma de importes de los repartos es {amount_sum:.2} pero el total del ticket es {ticket_total:.2}"
        )));
    }
    Ok(())
}

/// Sustituye por completo cabecera (campos editables), líneas y ambos tipos de reparto (FR-001).
/// Transacción atómica: borra e inserta todo, o no cambia nada.
pub fn save_review(
    conn: &Connection,
    ticket_id: i64,
    request: SaveTicketReviewRequest,
) -> Result<TicketDetail, DomainError> {
    if get_header(conn, ticket_id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    validate_split_sums(&request.expense_splits, request.total)?;
    validate_split_sums(&request.contribution_splits, request.total)?;

    conn.execute_batch("BEGIN")?;
    let result = (|| -> Result<(), DomainError> {
        conn.execute(
            "UPDATE tickets SET provider_id = ?1, location_id = ?2, ticket_number = ?3, \
             cashier = ?4, tax_base = ?5, vat_total = ?6, total = ?7, description = ?8 \
             WHERE id = ?9",
            rusqlite::params![
                request.provider_id,
                request.location_id,
                request.ticket_number,
                request.cashier,
                request.tax_base,
                request.vat_total,
                request.total,
                request.description,
                ticket_id
            ],
        )?;

        conn.execute("DELETE FROM ticket_lines WHERE ticket_id = ?1", [ticket_id])?;
        for line in &request.lines {
            insert_line(conn, ticket_id, line)?;
        }

        conn.execute(
            "DELETE FROM expense_splits WHERE ticket_id = ?1",
            [ticket_id],
        )?;
        for split in &request.expense_splits {
            insert_split(conn, "expense_splits", ticket_id, split)?;
        }

        conn.execute(
            "DELETE FROM contribution_splits WHERE ticket_id = ?1",
            [ticket_id],
        )?;
        for split in &request.contribution_splits {
            insert_split(conn, "contribution_splits", ticket_id, split)?;
        }

        Ok(())
    })();

    match result {
        Ok(()) => conn.execute_batch("COMMIT")?,
        Err(e) => {
            conn.execute_batch("ROLLBACK")?;
            return Err(e);
        }
    }

    get_detail(conn, ticket_id)
}

/// `pub(crate)` — reutilizado por `domain::vision_processing` para guardar las líneas extraídas
/// por la IA (mismo esquema que las líneas de un gasto manual).
pub(crate) fn insert_line(
    conn: &Connection,
    ticket_id: i64,
    line: &TicketLine,
) -> Result<(), DomainError> {
    conn.execute(
        "INSERT INTO ticket_lines (ticket_id, original_text, specific_article, generic_article, \
         category, quantity, unit, unit_price, line_total, vat_rate, generic_article_code, \
         article_type, has_vat_breakdown, tax_base, vat_amount, requires_review, \
         classification_source) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        rusqlite::params![
            ticket_id,
            line.original_text,
            line.specific_article,
            line.generic_article,
            line.category,
            line.quantity,
            line.unit,
            line.unit_price,
            line.line_total,
            line.vat_rate,
            line.generic_article_code,
            line.article_type,
            opt_bool_to_i(line.has_vat_breakdown),
            line.tax_base,
            line.vat_amount,
            opt_bool_to_i(line.requires_review),
            line.classification_source,
        ],
    )?;
    Ok(())
}

fn insert_split(
    conn: &Connection,
    table: &str,
    ticket_id: i64,
    split: &SplitDto,
) -> Result<(), DomainError> {
    conn.execute(
        &format!("INSERT INTO {table} (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)"),
        rusqlite::params![ticket_id, split.member_id, split.percentage, split.amount],
    )?;
    Ok(())
}

// --- US2: gasto manual (T008) --------------------------------------------------------------------

/// Crea un gasto manual sin imagen: `processing_status=Completed`, `validation_status=Pending`,
/// `entry_method=Manual`, sin pasar por IA (FR-003). `404` si el miembro no existe.
pub fn create_manual_expense(
    conn: &Connection,
    request: CreateManualExpenseRequest,
) -> Result<TicketDetail, DomainError> {
    let member_exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM members WHERE id = ?1)",
        [request.registered_by_member_id],
        |row| row.get(0),
    )?;
    if !member_exists {
        return Err(DomainError::NotFound);
    }

    conn.execute_batch("BEGIN")?;
    let ticket_id_result = (|| -> Result<i64, DomainError> {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, received_date, \
             registered_by_member_id, processing_status, validation_status, provider_id, \
             location_id, ticket_number, cashier, tax_base, vat_total, type, entry_method) \
             VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP, ?4, 'Completed', 'Pending', ?5, ?6, ?7, ?8, ?9, ?10, 'Gasto', 'Manual')",
            rusqlite::params![
                request.description,
                request.ticket_date,
                request.total,
                request.registered_by_member_id,
                request.provider_id,
                request.location_id,
                request.ticket_number,
                request.cashier,
                request.tax_base,
                request.vat_total,
            ],
        )?;
        let ticket_id = conn.last_insert_rowid();

        for line in &request.lines {
            insert_line(conn, ticket_id, line)?;
        }

        Ok(ticket_id)
    })();

    let ticket_id = match ticket_id_result {
        Ok(id) => {
            conn.execute_batch("COMMIT")?;
            id
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK")?;
            return Err(e);
        }
    };

    get_detail(conn, ticket_id)
}

// --- US3: transición de estado (T011) -------------------------------------------------------------

/// Transiciona `validation_status`. Rechaza explícitamente volver a `Pending` (FR-002).
pub fn update_validation_status(
    conn: &Connection,
    ticket_id: i64,
    status: &str,
) -> Result<TicketStatusResult, DomainError> {
    let header = get_header(conn, ticket_id)?.ok_or(DomainError::NotFound)?;

    let new_status = match status {
        "Valid" | "Invalid" | "NeedsReview" => status,
        "Pending" => {
            return Err(DomainError::Validation(
                "No se puede volver al estado Pending".to_string(),
            ))
        }
        other => {
            return Err(DomainError::Validation(format!(
                "Estado de validación desconocido: {other}"
            )))
        }
    };

    conn.execute(
        "UPDATE tickets SET validation_status = ?1 WHERE id = ?2",
        rusqlite::params![new_status, ticket_id],
    )?;

    Ok(TicketStatusResult {
        id: ticket_id,
        validation_status: new_status.to_string(),
        processing_status: header.processing_status,
    })
}

// --- US4: borrado en cascada (T014) ---------------------------------------------------------------

/// Borra líneas, ambos tipos de reparto y la cabecera, en ese orden, dentro de una transacción
/// (FR-004) — igual que `TicketReviewUseCases.DeleteAsync` del backend .NET.
pub fn delete(conn: &Connection, ticket_id: i64) -> Result<(), DomainError> {
    if get_header(conn, ticket_id)?.is_none() {
        return Err(DomainError::NotFound);
    }

    conn.execute_batch("BEGIN")?;
    let result = (|| -> Result<(), DomainError> {
        conn.execute("DELETE FROM ticket_lines WHERE ticket_id = ?1", [ticket_id])?;
        conn.execute(
            "DELETE FROM expense_splits WHERE ticket_id = ?1",
            [ticket_id],
        )?;
        conn.execute(
            "DELETE FROM contribution_splits WHERE ticket_id = ?1",
            [ticket_id],
        )?;
        conn.execute("DELETE FROM tickets WHERE id = ?1", [ticket_id])?;
        Ok(())
    })();

    match result {
        Ok(()) => conn.execute_batch("COMMIT").map_err(DomainError::from),
        Err(e) => {
            conn.execute_batch("ROLLBACK")?;
            Err(e)
        }
    }
}

// --- US5: listado, navegación, normalización, imagen (T017-T019) -----------------------------------

/// Lista tickets aplicando como máximo un criterio de filtro server-side (FR-006: rango de fechas
/// gana sobre filtro de miembro).
pub fn list(conn: &Connection, filter: &TicketFilter) -> Result<Vec<TicketResponse>, DomainError> {
    let sql_all = format!("SELECT {TICKET_COLUMNS} FROM tickets ORDER BY ticket_date DESC");

    if let (Some(from), Some(to)) = (&filter.from_date, &filter.to_date) {
        let mut stmt = conn.prepare(&format!(
            "SELECT {TICKET_COLUMNS} FROM tickets WHERE ticket_date >= ?1 AND ticket_date <= ?2 ORDER BY ticket_date DESC"
        ))?;
        let rows = stmt.query_map(rusqlite::params![from, to], map_ticket_row)?;
        return rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(DomainError::from);
    }

    if let Some(member_id) = filter.member_id {
        let mut stmt = conn.prepare(&format!(
            "SELECT {TICKET_COLUMNS} FROM tickets WHERE registered_by_member_id = ?1 ORDER BY ticket_date DESC"
        ))?;
        let rows = stmt.query_map([member_id], map_ticket_row)?;
        return rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(DomainError::from);
    }

    let mut stmt = conn.prepare(&sql_all)?;
    let rows = stmt.query_map([], map_ticket_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

/// Ids en el mismo orden que `list` — soporta la navegación anterior/siguiente del frontend
/// (aritmética de índice hecha en el cliente, igual que hoy en self-hosted).
pub fn list_ids(conn: &Connection, filter: &TicketFilter) -> Result<Vec<i64>, DomainError> {
    Ok(list(conn, filter)?.into_iter().map(|t| t.id).collect())
}

/// Normaliza el texto de una línea a un artículo genérico; crea la equivalencia automáticamente
/// si no existe pero se aporta un nombre de artículo genérico válido (FR-005). Nunca falla por
/// "no encontrado" — devuelve `found: false`.
pub fn normalize_line(
    conn: &Connection,
    specific_text: &str,
    generic_article_name: Option<&str>,
) -> Result<NormalizeResult, DomainError> {
    let existing: Option<(i64, i64)> = conn
        .query_row(
            "SELECT ae.id, ae.generic_article_id FROM article_equivalences ae WHERE ae.specific_text = ?1",
            [specific_text],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;

    if let Some((_, generic_article_id)) = existing {
        return resolve_generic_article(conn, specific_text, generic_article_id);
    }

    if let Some(name) = generic_article_name.filter(|n| !n.trim().is_empty()) {
        let generic: Option<i64> = conn
            .query_row(
                "SELECT id FROM generic_articles WHERE name = ?1",
                [name],
                |row| row.get(0),
            )
            .optional()?;

        if let Some(generic_article_id) = generic {
            conn.execute(
                "INSERT INTO article_equivalences (specific_text, generic_article_id) VALUES (?1, ?2)",
                rusqlite::params![specific_text, generic_article_id],
            )?;
            return resolve_generic_article(conn, specific_text, generic_article_id);
        }
    }

    Ok(NormalizeResult {
        specific_text: specific_text.to_string(),
        generic_article_name: None,
        generic_article_id: None,
        category_name: None,
        found: false,
    })
}

fn resolve_generic_article(
    conn: &Connection,
    specific_text: &str,
    generic_article_id: i64,
) -> Result<NormalizeResult, DomainError> {
    let article: Option<(String, Option<i64>)> = conn
        .query_row(
            "SELECT name, category_id FROM generic_articles WHERE id = ?1",
            [generic_article_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;

    let Some((name, _category_id)) = article else {
        // Equivalencia huérfana (el artículo genérico referenciado ya no existe) — mismo caso
        // límite que TicketReviewUseCases.NormalizeLineAsync en .NET: se trata como "no encontrado".
        return Ok(NormalizeResult {
            specific_text: specific_text.to_string(),
            generic_article_name: None,
            generic_article_id: None,
            category_name: None,
            found: false,
        });
    };

    // El catálogo de categorías (specs/004-product-catalog) aún no está portado — category_name
    // queda sin resolver hasta esa ronda; no rompe el contrato (campo opcional).
    Ok(NormalizeResult {
        specific_text: specific_text.to_string(),
        generic_article_name: Some(name),
        generic_article_id: Some(generic_article_id),
        category_name: None,
        found: true,
    })
}

/// Sirve la imagen de un ticket codificada en Base64 dentro del JSON cifrado (research.md R3).
/// `404` si el ticket no existe o no tiene imagen asociada (FR-008).
pub fn get_image(
    conn: &Connection,
    ticket_id: i64,
    content_root: &std::path::Path,
) -> Result<TicketImage, DomainError> {
    let header = get_header(conn, ticket_id)?.ok_or(DomainError::NotFound)?;
    let image_path = header.image_path.ok_or(DomainError::NotFound)?;

    let path = std::path::Path::new(&image_path);
    let full_path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        content_root.join(path)
    };

    let bytes = std::fs::read(&full_path).map_err(|_| DomainError::NotFound)?;
    let content_type = match full_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    };

    Ok(TicketImage {
        content_type: content_type.to_string(),
        data_base64: base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes),
    })
}

// --- Captura por IA de visión (specs/031-agent-ticket-capture-vision) --------------------------

/// Crea el ticket `Pending` que dispara el procesado de IA (equivalente a
/// `TicketUseCases.CreateFromTelegramAsync` en .NET, pero sin resolver el miembro por
/// `TelegramId` — `specs/014-telegram-bot` no está portado aún, así que el llamador aporta
/// `registered_by_member_id` directamente). `entry_method='Telegram'` porque este es el mismo
/// flujo de negocio que producirá el bot cuando se porte (una foto → procesado por IA), no un
/// cuarto valor de `EntryMethod` inventado para el agente.
pub fn create_pending(
    conn: &Connection,
    image_path: &str,
    registered_by_member_id: i64,
    ticket_date: &str,
) -> Result<i64, DomainError> {
    let member_exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM members WHERE id = ?1)",
        [registered_by_member_id],
        |row| row.get(0),
    )?;
    if !member_exists {
        return Err(DomainError::NotFound);
    }

    conn.execute(
        "INSERT INTO tickets (description, image_path, ticket_date, total, received_date, \
         registered_by_member_id, processing_status, validation_status, tax_base, vat_total, \
         type, entry_method) \
         VALUES ('', ?1, ?2, 0, CURRENT_TIMESTAMP, ?3, 'Pending', 'Pending', 0, 0, 'Gasto', 'Telegram')",
        rusqlite::params![image_path, ticket_date, registered_by_member_id],
    )?;
    Ok(conn.last_insert_rowid())
}

/// FR-002: el procesado nunca deja el ticket colgado en `Processing` — primer paso de
/// `process_ticket`.
pub fn mark_processing(conn: &Connection, ticket_id: i64) -> Result<(), DomainError> {
    conn.execute(
        "UPDATE tickets SET processing_status = 'Processing' WHERE id = ?1",
        [ticket_id],
    )?;
    Ok(())
}

pub fn mark_failed(conn: &Connection, ticket_id: i64) -> Result<(), DomainError> {
    conn.execute(
        "UPDATE tickets SET processing_status = 'Failed' WHERE id = ?1",
        [ticket_id],
    )?;
    Ok(())
}

/// FR-008: dos tickets son "posible duplicado" si coinciden en `description` (nombre de
/// proveedor extraído) + `ticket_date` + `total` — mismo criterio exacto que
/// `TicketRepository.GetByProviderDateTotalAsync` en .NET (no un `LIKE`/normalizado).
pub fn count_duplicates(
    conn: &Connection,
    provider_name: &str,
    ticket_date: &str,
    total: f64,
    exclude_ticket_id: i64,
) -> Result<i64, DomainError> {
    conn.query_row(
        "SELECT COUNT(*) FROM tickets \
         WHERE description = ?1 AND ticket_date = ?2 AND total = ?3 AND id != ?4",
        rusqlite::params![provider_name, ticket_date, total, exclude_ticket_id],
        |r| r.get(0),
    )
    .map_err(DomainError::from)
}

/// Campos que `process_ticket` reescribe tras la extracción de la IA (FR-007: o bien enlaza un
/// proveedor existente, o bien guarda lo detectado en los campos `Detected*` — nunca ambos).
#[derive(Debug, Default)]
pub struct VisionExtractionUpdate {
    pub description: Option<String>,
    pub ticket_number: Option<String>,
    pub cashier: Option<String>,
    pub ticket_date: Option<String>,
    pub tax_base: f64,
    pub vat_total: f64,
    pub total: f64,
    pub confidence: Option<f64>,
    pub provider_id: Option<i64>,
    pub detected_provider_type: Option<String>,
    pub detected_address: Option<String>,
    pub detected_city: Option<String>,
    pub detected_postal_code: Option<String>,
    pub detected_nif: Option<String>,
    pub detected_phone: Option<String>,
    pub detected_email: Option<String>,
    pub detected_website: Option<String>,
}

pub fn apply_vision_extraction(
    conn: &Connection,
    ticket_id: i64,
    u: &VisionExtractionUpdate,
) -> Result<(), DomainError> {
    conn.execute(
        "UPDATE tickets SET \
         description = ?1, ticket_number = ?2, cashier = ?3, \
         ticket_date = COALESCE(?4, ticket_date), tax_base = ?5, vat_total = ?6, total = ?7, \
         confidence = ?8, processing_status = 'Completed', provider_id = ?9, \
         detected_provider_type = ?10, detected_address = ?11, detected_city = ?12, \
         detected_postal_code = ?13, detected_nif = ?14, detected_phone = ?15, \
         detected_email = ?16, detected_website = ?17 \
         WHERE id = ?18",
        rusqlite::params![
            u.description,
            u.ticket_number,
            u.cashier,
            u.ticket_date,
            u.tax_base,
            u.vat_total,
            u.total,
            u.confidence,
            u.provider_id,
            u.detected_provider_type,
            u.detected_address,
            u.detected_city,
            u.detected_postal_code,
            u.detected_nif,
            u.detected_phone,
            u.detected_email,
            u.detected_website,
            ticket_id,
        ],
    )?;
    Ok(())
}

/// `specs/032-agent-telegram-bot` (`ProviderUseCases.CreateFromTicketAsync` en .NET): tras dar de
/// alta el proveedor/ubicación detectados por IA, enlaza el ticket y limpia los campos
/// `Detected*` — igual que `apply_vision_extraction`, `provider_id` y `Detected*` son mutuamente
/// excluyentes.
pub fn link_provider_and_clear_detected(
    conn: &Connection,
    ticket_id: i64,
    provider_id: i64,
    location_id: i64,
) -> Result<(), DomainError> {
    conn.execute(
        "UPDATE tickets SET provider_id = ?1, location_id = ?2, detected_provider_type = NULL, \
         detected_address = NULL, detected_city = NULL, detected_postal_code = NULL, \
         detected_nif = NULL, detected_phone = NULL, detected_email = NULL, \
         detected_website = NULL WHERE id = ?3",
        rusqlite::params![provider_id, location_id, ticket_id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        // `members` ya existe desde V1 (username/password_hash/role/is_active) — sin columna
        // `name` (corrección frente a research.md R2, ver V3__tickets_full.sql).
        conn.execute(
            "INSERT INTO members (id, username) VALUES (1, 'ana'), (2, 'bruno')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche')",
            [],
        )
        .unwrap();
        conn
    }

    fn seed_ticket(conn: &Connection, description: &str, date: &str, total: f64) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES (?1, ?2, ?3, 1, 'Completed', 'Pending', 'Gasto', 'Manual')",
            rusqlite::params![description, date, total],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn lista_tickets_ordenados_por_fecha_descendente() {
        let conn = conn_with_schema();
        seed_ticket(&conn, "Mercadona", "2026-08-20", 42.5);
        seed_ticket(&conn, "Carrefour", "2026-08-22", 15.3);

        let tickets = list(&conn, &TicketFilter::default()).unwrap();

        assert_eq!(tickets.len(), 2);
        assert_eq!(tickets[0].description.as_deref(), Some("Carrefour"));
        assert_eq!(tickets[1].description.as_deref(), Some("Mercadona"));
    }

    /// specs/038-bank-reconciliation FR-011: el campo viaja en el DTO tal cual está en BD, tanto
    /// cuando no hay vínculo (`None`) como cuando lo hay.
    #[test]
    fn ticket_response_incluye_bank_statement_record_id() {
        let conn = conn_with_schema();
        let id_sin_vinculo = seed_ticket(&conn, "Sin conciliar", "2026-08-20", 10.0);
        let id_con_vinculo = seed_ticket(&conn, "Conciliado", "2026-08-21", 20.0);
        conn.execute(
            "UPDATE tickets SET bank_statement_record_id = 99 WHERE id = ?1",
            [id_con_vinculo],
        )
        .unwrap();

        let tickets = list(&conn, &TicketFilter::default()).unwrap();
        let sin_vinculo = tickets.iter().find(|t| t.id == id_sin_vinculo).unwrap();
        let con_vinculo = tickets.iter().find(|t| t.id == id_con_vinculo).unwrap();
        assert_eq!(sin_vinculo.bank_statement_record_id, None);
        assert_eq!(con_vinculo.bank_statement_record_id, Some(99));
    }

    /// specs/039-advanced-bank-reconciliation: marca la cuenta de pago de un ticket sin que
    /// exista ningún movimiento bancario para esa compra (modo B de FR-003).
    #[test]
    fn set_payment_account_marca_la_cuenta_sin_movimiento_bancario() {
        let conn = conn_with_schema();
        let ticket_id = seed_ticket(&conn, "Tarjeta", "2026-08-20", 30.0);

        // 7 no corresponde a ninguna cuenta real — modo B de specs/039 FR-003 (cargo agregado
        // de liquidación, todavía sin cuenta concreta); no debe fallar por no encontrarla.
        let updated = set_payment_account(&conn, ticket_id, Some(7)).unwrap();

        assert_eq!(updated.payment_account_id, Some(7));
        assert_eq!(updated.bank_statement_record_id, None);
    }

    /// specs/040-family-contributions FR-008: mismo hook que `bank_import::confirm_one`, para el
    /// flujo manual (ticket sin movimiento bancario, marcado con una cuenta personal real).
    #[test]
    fn set_payment_account_con_cuenta_personal_propone_aportacion_fr008() {
        let conn = conn_with_schema();
        let ticket_id = seed_ticket(&conn, "Tarjeta", "2026-08-20", 30.0);
        let bank = crate::domain::banks::create_bank(
            &conn,
            crate::domain::banks::BankRequest {
                name: "BBVA".into(),
                swift_code: None,
                file_helpers_config: None,
                is_active: true,
            },
        )
        .unwrap();
        let account = crate::domain::banks::create_account(
            &conn,
            crate::domain::banks::CreateBankAccountRequest {
                bank_id: bank.id,
                account_number: Some("ES00".into()),
                alias: None,
                currency: Some("EUR".into()),
                is_active: true,
                initial_balance: 0.0,
                initial_balance_date: Some("2026-01-01".into()),
                member_ids: vec![1],
                account_type: "Checking".into(),
                is_family_account: false,
            },
        )
        .unwrap();

        set_payment_account(&conn, ticket_id, Some(account.id)).unwrap();

        let proposed = crate::domain::family_contributions::list_proposed(&conn).unwrap();
        assert_eq!(proposed.len(), 1);
        assert_eq!(proposed[0].member_id, 1);
        assert_eq!(proposed[0].amount, 30.0);
    }

    #[test]
    fn set_payment_account_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            set_payment_account(&conn, 999, Some(1)),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn lista_vacia_si_no_hay_tickets() {
        let conn = conn_with_schema();
        assert!(list(&conn, &TicketFilter::default()).unwrap().is_empty());
    }

    #[test]
    fn filtro_de_fechas_gana_sobre_filtro_de_miembro_fr006() {
        let conn = conn_with_schema();
        seed_ticket(&conn, "Dentro de rango", "2026-08-20", 10.0);
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES ('Otro miembro', '2026-08-21', 5.0, 2, 'Completed', 'Pending', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();

        let filter = TicketFilter {
            from_date: Some("2026-08-20".into()),
            to_date: Some("2026-08-20".into()),
            member_id: Some(1),
        };
        let tickets = list(&conn, &filter).unwrap();
        assert_eq!(tickets.len(), 1);
        assert_eq!(tickets[0].description.as_deref(), Some("Dentro de rango"));
    }

    #[test]
    fn get_detail_incluye_lineas_y_repartos() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "Con detalle", "2026-08-20", 20.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'agua', 1, 20.0, 20.0, 0.1)",
            [id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) VALUES (?1, 1, 100, 20.0)",
            [id],
        )
        .unwrap();

        let detail = get_detail(&conn, id).unwrap();
        assert_eq!(detail.lines.len(), 1);
        assert_eq!(detail.expense_splits.len(), 1);
        assert!(detail.contribution_splits.is_empty());
    }

    #[test]
    fn get_detail_ticket_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(get_detail(&conn, 999), Err(DomainError::NotFound)));
    }

    #[test]
    fn save_review_sustituye_por_completo_lineas_y_repartos_sc002() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "Original", "2026-08-20", 10.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'vieja', 1, 10.0, 10.0, 0.1)",
            [id],
        )
        .unwrap();

        let request = SaveTicketReviewRequest {
            provider_id: None,
            location_id: None,
            ticket_number: None,
            cashier: None,
            tax_base: 18.0,
            vat_total: 2.0,
            total: 20.0,
            description: Some("Revisado".into()),
            lines: vec![TicketLine {
                id: None,
                ticket_id: None,
                original_text: "nueva".into(),
                specific_article: None,
                generic_article: None,
                category: None,
                quantity: 2.0,
                unit: Some("U.".into()),
                unit_price: 10.0,
                line_total: 20.0,
                vat_rate: 0.1,
                confidence: None,
                generic_article_code: None,
                article_type: None,
                has_vat_breakdown: None,
                tax_base: None,
                vat_amount: None,
                requires_review: None,
                classification_source: None,
            }],
            expense_splits: vec![SplitDto {
                id: None,
                ticket_id: None,
                member_id: 1,
                percentage: 100.0,
                amount: 20.0,
            }],
            contribution_splits: vec![],
        };

        let detail = save_review(&conn, id, request).unwrap();
        assert_eq!(detail.lines.len(), 1);
        assert_eq!(detail.lines[0].original_text, "nueva");
        assert_eq!(detail.expense_splits.len(), 1);
        assert_eq!(detail.header.description.as_deref(), Some("Revisado"));
    }

    #[test]
    fn save_review_rechaza_repartos_que_no_cuadran() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "T", "2026-08-20", 10.0);

        let request = SaveTicketReviewRequest {
            provider_id: None,
            location_id: None,
            ticket_number: None,
            cashier: None,
            tax_base: 10.0,
            vat_total: 0.0,
            total: 10.0,
            description: None,
            lines: vec![],
            expense_splits: vec![SplitDto {
                id: None,
                ticket_id: None,
                member_id: 1,
                percentage: 50.0, // no suma 100
                amount: 5.0,
            }],
            contribution_splits: vec![],
        };

        assert!(matches!(
            save_review(&conn, id, request),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn save_review_ticket_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        let request = SaveTicketReviewRequest {
            provider_id: None,
            location_id: None,
            ticket_number: None,
            cashier: None,
            tax_base: 0.0,
            vat_total: 0.0,
            total: 0.0,
            description: None,
            lines: vec![],
            expense_splits: vec![],
            contribution_splits: vec![],
        };
        assert!(matches!(
            save_review(&conn, 999, request),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn create_manual_expense_nace_completed_pending_manual() {
        let conn = conn_with_schema();
        let request = CreateManualExpenseRequest {
            ticket_date: "2026-08-25".into(),
            registered_by_member_id: 1,
            provider_id: None,
            location_id: None,
            ticket_number: None,
            cashier: None,
            tax_base: 10.0,
            vat_total: 0.0,
            total: 10.0,
            description: Some("Transferencia".into()),
            lines: vec![],
        };

        let detail = create_manual_expense(&conn, request).unwrap();
        assert_eq!(detail.header.processing_status, "Completed");
        assert_eq!(detail.header.validation_status, "Pending");
        assert_eq!(detail.header.entry_method, "Manual");
        assert!(detail.header.image_path.is_none());
    }

    #[test]
    fn create_manual_expense_miembro_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        let request = CreateManualExpenseRequest {
            ticket_date: "2026-08-25".into(),
            registered_by_member_id: 999,
            provider_id: None,
            location_id: None,
            ticket_number: None,
            cashier: None,
            tax_base: 0.0,
            vat_total: 0.0,
            total: 0.0,
            description: None,
            lines: vec![],
        };
        assert!(matches!(
            create_manual_expense(&conn, request),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn update_validation_status_transiciones_validas() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "T", "2026-08-20", 10.0);

        let result = update_validation_status(&conn, id, "Valid").unwrap();
        assert_eq!(result.validation_status, "Valid");

        let result = update_validation_status(&conn, id, "Invalid").unwrap();
        assert_eq!(result.validation_status, "Invalid");

        let result = update_validation_status(&conn, id, "NeedsReview").unwrap();
        assert_eq!(result.validation_status, "NeedsReview");
    }

    #[test]
    fn update_validation_status_rechaza_volver_a_pending_fr002() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "T", "2026-08-20", 10.0);
        assert!(matches!(
            update_validation_status(&conn, id, "Pending"),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn update_validation_status_valor_desconocido_es_validation_error() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "T", "2026-08-20", 10.0);
        assert!(matches!(
            update_validation_status(&conn, id, "Bogus"),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn update_validation_status_ticket_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            update_validation_status(&conn, 999, "Valid"),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn delete_borra_ticket_lineas_y_repartos_sin_huerfanos_fr004() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "T", "2026-08-20", 10.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'x', 1, 10.0, 10.0, 0.1)",
            [id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) VALUES (?1, 1, 100, 10.0)",
            [id],
        )
        .unwrap();

        delete(&conn, id).unwrap();

        let lines: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM ticket_lines WHERE ticket_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        let splits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM expense_splits WHERE ticket_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(lines, 0);
        assert_eq!(splits, 0);
        assert!(matches!(get_detail(&conn, id), Err(DomainError::NotFound)));
    }

    #[test]
    fn delete_ticket_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(delete(&conn, 999), Err(DomainError::NotFound)));
    }

    #[test]
    fn list_ids_mismo_orden_que_list() {
        let conn = conn_with_schema();
        let id1 = seed_ticket(&conn, "A", "2026-08-20", 1.0);
        let id2 = seed_ticket(&conn, "B", "2026-08-22", 1.0);

        let ids = list_ids(&conn, &TicketFilter::default()).unwrap();
        assert_eq!(ids, vec![id2, id1]);
    }

    #[test]
    fn normalize_line_equivalencia_existente() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO article_equivalences (specific_text, generic_article_id) VALUES ('leche pascual 1l', 1)",
            [],
        )
        .unwrap();

        let result = normalize_line(&conn, "leche pascual 1l", None).unwrap();
        assert!(result.found);
        assert_eq!(result.generic_article_name.as_deref(), Some("Leche"));
    }

    #[test]
    fn normalize_line_crea_equivalencia_automaticamente_fr005() {
        let conn = conn_with_schema();
        let result = normalize_line(&conn, "leche hacendado 1l", Some("Leche")).unwrap();
        assert!(result.found);

        // repetir la misma llamada no debe duplicar la equivalencia (UNIQUE en specific_text)
        let result2 = normalize_line(&conn, "leche hacendado 1l", Some("Leche")).unwrap();
        assert!(result2.found);
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM article_equivalences WHERE specific_text = 'leche hacendado 1l'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn normalize_line_sin_equivalencia_ni_nombre_valido_no_falla() {
        let conn = conn_with_schema();
        let result = normalize_line(&conn, "algo desconocido", None).unwrap();
        assert!(!result.found);
    }

    #[test]
    fn get_image_ticket_sin_imagen_devuelve_not_found() {
        let conn = conn_with_schema();
        let id = seed_ticket(&conn, "T", "2026-08-20", 10.0);
        assert!(matches!(
            get_image(&conn, id, std::path::Path::new(".")),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn get_image_ticket_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_image(&conn, 999, std::path::Path::new(".")),
            Err(DomainError::NotFound)
        ));
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;

    /// El frontend (`SaveTicketLineRequest` en `types.ts`) no envía todos los campos opcionales
    /// de `TicketLine` (p. ej. `genericArticleCode`, `hasVatBreakdown`) — confirma que serde
    /// trata los campos `Option<T>` como opcionales automáticamente (sin `#[serde(default)]`
    /// explícito), así que el contrato con el frontend no se rompe por esto.
    #[test]
    fn deserializa_linea_minima_sin_campos_opcionales_omitidos() {
        let json =
            r#"{"originalText":"agua","quantity":1,"unitPrice":1.0,"lineTotal":1.0,"vatRate":0.1}"#;
        let line: TicketLine = serde_json::from_str(json).unwrap();
        assert_eq!(line.original_text, "agua");
        assert!(line.specific_article.is_none());
    }
}
