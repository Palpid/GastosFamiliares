//! Conciliación bancaria explícita (`specs/038-bank-reconciliation`): vincular un movimiento
//! bancario importado a un ticket ya existente o a un gasto periódico, en vez de crear siempre un
//! ticket nuevo (comportamiento clásico de `bank_import::confirm_one`, que se mantiene
//! disponible sin cambios). `bank_reconciliations` es el registro canónico — sus dos columnas
//! `UNIQUE` codifican directamente el 1:1 de FR-003 en ambos sentidos.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

// --- DTOs ------------------------------------------------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationResponse {
    pub id: i64,
    pub bank_statement_record_id: i64,
    pub ticket_id: i64,
    pub match_type: String,
    pub match_confidence: Option<f64>,
    /// FR-009: true si el importe del ticket difiere en más de un 10% del importe del
    /// movimiento — nunca bloquea, solo informa.
    pub amount_mismatch_warning: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TicketCandidate {
    pub ticket_id: i64,
    pub description: Option<String>,
    pub ticket_date: String,
    pub total: f64,
    pub amount_diff: f64,
    pub date_diff_days: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PeriodicExpenseCandidate {
    pub periodic_expense_id: i64,
    pub name: String,
    pub next_date: String,
    pub amount: f64,
    pub amount_diff: f64,
    pub date_diff_days: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationCandidates {
    pub tickets: Vec<TicketCandidate>,
    pub periodic_expenses: Vec<PeriodicExpenseCandidate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileRequest {
    #[serde(default)]
    pub ticket_id: Option<i64>,
    #[serde(default)]
    pub periodic_expense_id: Option<i64>,
    /// Obligatorio junto con `periodic_expense_id` — el `nextDate` que el cliente vio en el
    /// candidato sugerido (`suggest_candidates`), para poder detectar si ya cambió (FR-014).
    #[serde(default)]
    pub periodic_expense_next_date: Option<String>,
    pub match_type: String,
    #[serde(default)]
    pub match_confidence: Option<f64>,
}

// --- Helpers internos --------------------------------------------------------------------------

const AMOUNT_MISMATCH_THRESHOLD: f64 = 0.10;

fn amount_mismatch_warning(ticket_total: f64, record_amount: f64) -> bool {
    let record_abs = record_amount.abs();
    if record_abs == 0.0 {
        return ticket_total != 0.0;
    }
    ((ticket_total - record_abs).abs() / record_abs) > AMOUNT_MISMATCH_THRESHOLD
}

struct RecordBasics {
    transaction_date: String,
    amount: f64,
}

fn get_record_basics(conn: &Connection, record_id: i64) -> Result<RecordBasics, DomainError> {
    conn.query_row(
        "SELECT transaction_date, amount FROM bank_statement_records WHERE id = ?1",
        [record_id],
        |row| {
            Ok(RecordBasics {
                transaction_date: row.get(0)?,
                amount: row.get(1)?,
            })
        },
    )
    .optional()?
    .ok_or(DomainError::NotFound)
}

struct TicketBasics {
    total: f64,
}

fn get_ticket_basics(conn: &Connection, ticket_id: i64) -> Result<TicketBasics, DomainError> {
    conn.query_row(
        "SELECT total FROM tickets WHERE id = ?1",
        [ticket_id],
        |row| Ok(TicketBasics { total: row.get(0)? }),
    )
    .optional()?
    .ok_or(DomainError::NotFound)
}

/// Mapea la violación de cualquiera de las dos `UNIQUE` de `bank_reconciliations` a un
/// `DomainError::Conflict` con mensaje explícito (FR-003) — distingue cuál de las dos se violó
/// inspeccionando el mensaje que SQLite ya incluye en el error.
fn map_insert_error(e: rusqlite::Error) -> DomainError {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, Some(ref message)) = e {
        if sqlite_err.code == rusqlite::ErrorCode::ConstraintViolation {
            if message.contains("bank_statement_record_id") {
                return DomainError::Conflict(
                    "El movimiento bancario ya está conciliado contra otro ticket".to_string(),
                );
            }
            if message.contains("ticket_id") {
                return DomainError::Conflict(
                    "El ticket ya está conciliado contra otro movimiento bancario — un ticket \
                     solo puede conciliarse contra un movimiento"
                        .to_string(),
                );
            }
            return DomainError::Conflict(
                "Conflicto de conciliación — el movimiento o el ticket ya están vinculados"
                    .to_string(),
            );
        }
    }
    DomainError::from(e)
}

/// Inserta la fila de conciliación y devuelve la respuesta completa (incluido
/// `amountMismatchWarning`, calculado con los importes ya conocidos por el llamador). NO actualiza
/// `tickets.bank_statement_record_id` ni `bank_statement_records.status` — eso lo hace cada
/// llamador según su propio flujo (US1 marca `Reconciled`; US4/`confirm_one` ya gestionan el
/// estado del movimiento por su cuenta).
fn insert_reconciliation_row(
    conn: &Connection,
    record_id: i64,
    ticket_id: i64,
    match_type: &str,
    match_confidence: Option<f64>,
    ticket_total: f64,
    record_amount: f64,
) -> Result<ReconciliationResponse, DomainError> {
    // FR-006/US3: el nivel de confianza solo tiene sentido cuando el origen es automático — se
    // rechaza explícitamente en vez de guardarlo en silencio o descartarlo sin avisar, para que
    // un error de cliente (enviar confidence con matchType "Manual") no pase desapercibido.
    if match_confidence.is_some() && match_type != "Automatic" {
        return Err(DomainError::Validation(
            "matchConfidence solo se acepta cuando matchType es \"Automatic\"".to_string(),
        ));
    }

    conn.execute(
        "INSERT INTO bank_reconciliations (bank_statement_record_id, ticket_id, match_type, match_confidence) \
         VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![record_id, ticket_id, match_type, match_confidence],
    )
    .map_err(map_insert_error)?;
    let id = conn.last_insert_rowid();
    let created_at: String = conn.query_row(
        "SELECT created_at FROM bank_reconciliations WHERE id = ?1",
        [id],
        |row| row.get(0),
    )?;

    Ok(ReconciliationResponse {
        id,
        bank_statement_record_id: record_id,
        ticket_id,
        match_type: match_type.to_string(),
        match_confidence,
        amount_mismatch_warning: amount_mismatch_warning(ticket_total, record_amount),
        created_at,
    })
}

// --- US1: vincular a ticket existente -----------------------------------------------------------

/// FR-001/FR-002/FR-003/FR-009: vincula un movimiento a un ticket ya existente, sin restringir la
/// búsqueda por cuenta bancaria compartida (la validación de que el ticket exista ya cubre eso —
/// no hay ningún filtro adicional que aplicar aquí).
pub fn link_ticket(
    conn: &Connection,
    record_id: i64,
    ticket_id: i64,
    match_type: &str,
    match_confidence: Option<f64>,
) -> Result<ReconciliationResponse, DomainError> {
    let record = get_record_basics(conn, record_id)?;
    let ticket = get_ticket_basics(conn, ticket_id)?;

    let response = insert_reconciliation_row(
        conn,
        record_id,
        ticket_id,
        match_type,
        match_confidence,
        ticket.total,
        record.amount,
    )?;

    conn.execute(
        "UPDATE tickets SET bank_statement_record_id = ?1 WHERE id = ?2",
        rusqlite::params![record_id, ticket_id],
    )?;
    conn.execute(
        "UPDATE bank_statement_records SET status = 'Reconciled' WHERE id = ?1",
        [record_id],
    )?;

    Ok(response)
}

/// Igual que `link_ticket`, pero como parte del flujo clásico de `bank_import::confirm_one` —
/// el ticket YA se creó y el movimiento YA pasó a `'Imported'` en ese flujo; aquí solo se añade
/// la fila de auditoría `Manual` (edge case de spec.md: "mismo modelo, solo otra forma de llegar
/// al mismo estado final").
pub(crate) fn record_classic_reconciliation(
    conn: &Connection,
    record_id: i64,
    ticket_id: i64,
    ticket_total: f64,
    record_amount: f64,
) -> Result<(), DomainError> {
    insert_reconciliation_row(
        conn,
        record_id,
        ticket_id,
        "Manual",
        None,
        ticket_total,
        record_amount,
    )?;
    Ok(())
}

// --- US4: vincular a gasto periódico existente ----------------------------------------------------

/// FR-012/FR-013/FR-014: genera el ticket de la ocurrencia vigente del gasto periódico con la
/// fecha/importe reales del movimiento, avanza `next_date`, y concilia — todo en una transacción.
///
/// `expected_next_date` DEBE venir del candidato que el usuario vio (`suggest_candidates`) o de
/// una consulta explícita anterior del llamador — nunca se deriva aquí mismo justo antes de
/// comprobarlo, porque entonces jamás podría detectar que cambió (bug real encontrado durante la
/// implementación: `periodic_expenses::get` justo antes de la comprobación siempre coincidía
/// consigo misma). Es la única forma de detectar de verdad que la generación diaria adelantó esa
/// ocurrencia entre que el usuario vio la sugerencia y confirmó (FR-014).
pub fn link_periodic_expense(
    conn: &Connection,
    record_id: i64,
    periodic_expense_id: i64,
    expected_next_date: &str,
    match_type: &str,
    match_confidence: Option<f64>,
    registered_by_member_id: i64,
) -> Result<ReconciliationResponse, DomainError> {
    let record = get_record_basics(conn, record_id)?;
    let record_total = record.amount.abs();

    conn.execute_batch("BEGIN")?;
    let result = (|| -> Result<ReconciliationResponse, DomainError> {
        let ticket_id = crate::domain::periodic_expenses::generate_ticket_for_reconciliation(
            conn,
            periodic_expense_id,
            expected_next_date,
            &record.transaction_date,
            record_total,
            record_id,
            registered_by_member_id,
        )?;

        insert_reconciliation_row(
            conn,
            record_id,
            ticket_id,
            match_type,
            match_confidence,
            record_total,
            record.amount,
        )
    })();

    match result {
        Ok(response) => {
            conn.execute_batch("COMMIT")?;
            Ok(response)
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK")?;
            Err(e)
        }
    }
}

// --- US2: sugerencias automáticas ---------------------------------------------------------------

const CANDIDATE_DATE_WINDOW_DAYS: i64 = 3;
const CANDIDATE_AMOUNT_TOLERANCE: f64 = 0.01;

/// FR-004/FR-005/FR-015: candidatos de tickets y de gastos periódicos, ordenados por cercanía de
/// importe y luego de fecha — sin restringir por cuenta bancaria compartida (FR-002).
pub fn suggest_candidates(
    conn: &Connection,
    record_id: i64,
) -> Result<ReconciliationCandidates, DomainError> {
    let record = get_record_basics(conn, record_id)?;
    let record_total = record.amount.abs();

    let mut ticket_stmt = conn.prepare(
        "SELECT t.id, t.description, t.ticket_date, t.total \
         FROM tickets t \
         WHERE t.id NOT IN (SELECT ticket_id FROM bank_reconciliations) \
           AND ABS(t.total - ?1) < ?2 \
           AND ABS(JULIANDAY(t.ticket_date) - JULIANDAY(?3)) <= ?4",
    )?;
    let mut tickets: Vec<TicketCandidate> = ticket_stmt
        .query_map(
            rusqlite::params![
                record_total,
                CANDIDATE_AMOUNT_TOLERANCE,
                record.transaction_date,
                CANDIDATE_DATE_WINDOW_DAYS,
            ],
            |row| {
                let total: f64 = row.get(3)?;
                let ticket_date: String = row.get(2)?;
                Ok((row.get::<_, i64>(0)?, row.get(1)?, ticket_date, total))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(ticket_id, description, ticket_date, total)| {
            let date_diff_days = julian_diff(&ticket_date, &record.transaction_date);
            TicketCandidate {
                ticket_id,
                description,
                ticket_date,
                total,
                amount_diff: (total - record_total).abs(),
                date_diff_days,
            }
        })
        .collect();
    tickets.sort_by(|a, b| {
        a.amount_diff
            .partial_cmp(&b.amount_diff)
            .unwrap()
            .then(a.date_diff_days.partial_cmp(&b.date_diff_days).unwrap())
    });

    let mut pe_stmt = conn.prepare(
        "SELECT id, name, next_date, amount FROM periodic_expenses \
         WHERE is_active = 1 \
           AND ABS(amount - ?1) < ?2 \
           AND ABS(JULIANDAY(next_date) - JULIANDAY(?3)) <= ?4",
    )?;
    let mut periodic_expenses: Vec<PeriodicExpenseCandidate> = pe_stmt
        .query_map(
            rusqlite::params![
                record_total,
                CANDIDATE_AMOUNT_TOLERANCE,
                record.transaction_date,
                CANDIDATE_DATE_WINDOW_DAYS,
            ],
            |row| {
                let amount: f64 = row.get(3)?;
                let next_date: String = row.get(2)?;
                Ok((row.get::<_, i64>(0)?, row.get(1)?, next_date, amount))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(periodic_expense_id, name, next_date, amount)| {
            let date_diff_days = julian_diff(&next_date, &record.transaction_date);
            PeriodicExpenseCandidate {
                periodic_expense_id,
                name,
                next_date,
                amount,
                amount_diff: (amount - record_total).abs(),
                date_diff_days,
            }
        })
        .collect();
    periodic_expenses.sort_by(|a, b| {
        a.amount_diff
            .partial_cmp(&b.amount_diff)
            .unwrap()
            .then(a.date_diff_days.partial_cmp(&b.date_diff_days).unwrap())
    });

    Ok(ReconciliationCandidates {
        tickets,
        periodic_expenses,
    })
}

fn julian_diff(a: &str, b: &str) -> f64 {
    // Diferencia en días entre dos fechas ISO — cálculo directo sin depender de SQLite aquí (ya
    // se usó JULIANDAY en la consulta para filtrar; esto es solo para el DTO de salida).
    use time::macros::format_description;
    let fmt = format_description!("[year]-[month]-[day]");
    let (Ok(da), Ok(db)) = (time::Date::parse(a, &fmt), time::Date::parse(b, &fmt)) else {
        return 0.0;
    };
    (da - db).whole_days().abs() as f64
}

// --- Lectura / deshacer --------------------------------------------------------------------------

/// FR-011: conciliación de un ticket, si tiene alguna — para mostrarla al consultar el ticket.
pub fn get_by_ticket(
    conn: &Connection,
    ticket_id: i64,
) -> Result<Option<ReconciliationResponse>, DomainError> {
    let row: Option<(i64, i64, i64, String, Option<f64>, String)> = conn
        .query_row(
            "SELECT id, bank_statement_record_id, ticket_id, match_type, match_confidence, created_at \
             FROM bank_reconciliations WHERE ticket_id = ?1",
            [ticket_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .optional()?;
    let Some((id, record_id, ticket_id, match_type, match_confidence, created_at)) = row else {
        return Ok(None);
    };

    let record = get_record_basics(conn, record_id)?;
    let ticket = get_ticket_basics(conn, ticket_id)?;

    Ok(Some(ReconciliationResponse {
        id,
        bank_statement_record_id: record_id,
        ticket_id,
        match_type,
        match_confidence,
        amount_mismatch_warning: amount_mismatch_warning(ticket.total, record.amount),
        created_at,
    }))
}

/// FR-008: deshace una conciliación — el movimiento vuelve a `Pending`, el ticket queda libre, y
/// ninguno de los dos se borra.
pub fn unlink(conn: &Connection, reconciliation_id: i64) -> Result<(), DomainError> {
    let row: Option<(i64, i64)> = conn
        .query_row(
            "SELECT bank_statement_record_id, ticket_id FROM bank_reconciliations WHERE id = ?1",
            [reconciliation_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((record_id, ticket_id)) = row else {
        return Err(DomainError::NotFound);
    };

    conn.execute_batch("BEGIN")?;
    let result = (|| -> Result<(), DomainError> {
        conn.execute(
            "DELETE FROM bank_reconciliations WHERE id = ?1",
            [reconciliation_id],
        )?;
        conn.execute(
            "UPDATE tickets SET bank_statement_record_id = NULL WHERE id = ?1",
            [ticket_id],
        )?;
        conn.execute(
            "UPDATE bank_statement_records SET status = 'Pending' WHERE id = ?1",
            [record_id],
        )?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{banks, periodic_expenses};
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();
        conn
    }

    fn seed_bank_movement(conn: &Connection, date: &str, amount: f64) -> i64 {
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
                member_ids: vec![1],
                account_type: "Checking".into(),
                is_family_account: false,
            },
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count) \
             VALUES (?1, 'x.csv', CURRENT_TIMESTAMP, 'Parsed', 1)",
            [account.id],
        )
        .unwrap();
        let import_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, description, amount, status) \
             VALUES (?1, ?2, 'Movimiento', ?3, 'Pending')",
            rusqlite::params![import_id, date, amount],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn seed_ticket(conn: &Connection, date: &str, total: f64) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES ('Ticket', ?1, ?2, 1, 'Completed', 'Pending', 'Gasto', 'Manual')",
            rusqlite::params![date, total],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn link_ticket_vincula_y_marca_reconciled_fr001() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -45.30);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 45.30);

        let response = link_ticket(&conn, record_id, ticket_id, "Manual", None).unwrap();

        assert_eq!(response.ticket_id, ticket_id);
        assert!(!response.amount_mismatch_warning);

        let status: String = conn
            .query_row(
                "SELECT status FROM bank_statement_records WHERE id = ?1",
                [record_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "Reconciled");

        let linked_record: Option<i64> = conn
            .query_row(
                "SELECT bank_statement_record_id FROM tickets WHERE id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(linked_record, Some(record_id));
    }

    #[test]
    fn link_ticket_ya_conciliado_contra_otro_movimiento_se_rechaza_fr003() {
        let conn = conn_with_schema();
        let record1 = seed_bank_movement(&conn, "2026-08-20", -45.30);
        let record2 = seed_bank_movement(&conn, "2026-08-21", -45.30);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 45.30);

        link_ticket(&conn, record1, ticket_id, "Manual", None).unwrap();
        let result = link_ticket(&conn, record2, ticket_id, "Manual", None);

        assert!(matches!(result, Err(DomainError::Conflict(_))));
    }

    #[test]
    fn link_ticket_movimiento_ya_conciliado_se_rechaza_fr003() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -45.30);
        let ticket1 = seed_ticket(&conn, "2026-08-20", 45.30);
        let ticket2 = seed_ticket(&conn, "2026-08-20", 45.30);

        link_ticket(&conn, record_id, ticket1, "Manual", None).unwrap();
        let result = link_ticket(&conn, record_id, ticket2, "Manual", None);

        assert!(matches!(result, Err(DomainError::Conflict(_))));
    }

    #[test]
    fn link_ticket_importe_no_coincide_marca_aviso_sin_bloquear_fr009() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -100.0);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 500.0); // >10% de diferencia

        let response = link_ticket(&conn, record_id, ticket_id, "Manual", None).unwrap();

        assert!(response.amount_mismatch_warning);
    }

    #[test]
    fn link_ticket_diferencia_dentro_del_10_por_ciento_no_avisa_fr009() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -100.0);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 105.0); // 5% de diferencia

        let response = link_ticket(&conn, record_id, ticket_id, "Manual", None).unwrap();

        assert!(!response.amount_mismatch_warning);
    }

    #[test]
    fn unlink_deja_movimiento_y_ticket_libres_sin_borrar_nada_fr008() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -45.30);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 45.30);
        let response = link_ticket(&conn, record_id, ticket_id, "Manual", None).unwrap();

        unlink(&conn, response.id).unwrap();

        let status: String = conn
            .query_row(
                "SELECT status FROM bank_statement_records WHERE id = ?1",
                [record_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "Pending");
        let linked_record: Option<i64> = conn
            .query_row(
                "SELECT bank_statement_record_id FROM tickets WHERE id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(linked_record, None);
        // el ticket sigue existiendo
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tickets WHERE id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(exists, 1);

        // vuelve a estar disponible para una nueva conciliación
        let second_ticket = seed_ticket(&conn, "2026-08-20", 45.30);
        assert!(link_ticket(&conn, record_id, second_ticket, "Manual", None).is_ok());
    }

    #[test]
    fn suggest_candidates_ordena_por_cercania_de_importe_y_fecha_fr004_fr005() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -50.00);
        let lejano = seed_ticket(&conn, "2026-08-18", 50.00); // 2 días
        let cercano = seed_ticket(&conn, "2026-08-20", 50.00); // 0 días

        let candidates = suggest_candidates(&conn, record_id).unwrap();

        assert_eq!(candidates.tickets.len(), 2);
        assert_eq!(candidates.tickets[0].ticket_id, cercano);
        assert_eq!(candidates.tickets[1].ticket_id, lejano);
    }

    #[test]
    fn suggest_candidates_fuera_de_la_ventana_de_fecha_no_aparece() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -50.00);
        seed_ticket(&conn, "2026-08-10", 50.00); // fuera de ±3 días

        let candidates = suggest_candidates(&conn, record_id).unwrap();

        assert!(candidates.tickets.is_empty());
    }

    #[test]
    fn suggest_candidates_excluye_tickets_ya_conciliados() {
        let conn = conn_with_schema();
        let record1 = seed_bank_movement(&conn, "2026-08-20", -50.00);
        let record2 = seed_bank_movement(&conn, "2026-08-20", -50.00);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 50.00);
        link_ticket(&conn, record1, ticket_id, "Manual", None).unwrap();

        let candidates = suggest_candidates(&conn, record2).unwrap();

        assert!(candidates.tickets.is_empty());
    }

    #[test]
    fn link_periodic_expense_genera_ticket_y_avanza_next_date_fr012_fr013() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -30.0);
        let pe = periodic_expenses::create(
            &conn,
            periodic_expenses::PeriodicExpenseRequest {
                name: "Netflix".into(),
                description: None,
                amount: 30.0,
                periodicity: "Monthly".into(),
                next_date: "2026-08-20".into(),
                category_id: None,
                is_active: true,
                expense_splits: vec![],
                contribution_splits: vec![],
            },
        )
        .unwrap();

        let response =
            link_periodic_expense(&conn, record_id, pe.id, "2026-08-20", "Manual", None, 1)
                .unwrap();

        let ticket_date: String = conn
            .query_row(
                "SELECT ticket_date FROM tickets WHERE id = ?1",
                [response.ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ticket_date, "2026-08-20");

        let next_date: String = conn
            .query_row(
                "SELECT next_date FROM periodic_expenses WHERE id = ?1",
                [pe.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(next_date, "2026-09-20"); // avanzó un mes
    }

    #[test]
    fn link_periodic_expense_ocurrencia_ya_generada_se_rechaza_fr014() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -30.0);
        let pe = periodic_expenses::create(
            &conn,
            periodic_expenses::PeriodicExpenseRequest {
                name: "Netflix".into(),
                description: None,
                amount: 30.0,
                periodicity: "Monthly".into(),
                next_date: "2026-08-20".into(),
                category_id: None,
                is_active: true,
                expense_splits: vec![],
                contribution_splits: vec![],
            },
        )
        .unwrap();
        // avanza next_date "por su cuenta" (simula la generación automática diaria)
        conn.execute(
            "UPDATE periodic_expenses SET next_date = '2026-09-20' WHERE id = ?1",
            [pe.id],
        )
        .unwrap();

        // el usuario vio la ocurrencia de "2026-08-20" en la sugerencia (research.md R7)
        let result =
            link_periodic_expense(&conn, record_id, pe.id, "2026-08-20", "Manual", None, 1);

        assert!(matches!(result, Err(DomainError::Conflict(_))));
    }

    #[test]
    fn get_by_ticket_sin_conciliacion_devuelve_none() {
        let conn = conn_with_schema();
        let ticket_id = seed_ticket(&conn, "2026-08-20", 45.30);
        assert!(get_by_ticket(&conn, ticket_id).unwrap().is_none());
    }

    /// US3, Escenario de aceptación 1: origen automático + confianza distinguibles al consultar.
    #[test]
    fn conciliacion_automatica_expone_origen_y_confianza_us3() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -45.30);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 45.30);

        link_ticket(&conn, record_id, ticket_id, "Automatic", Some(0.95)).unwrap();

        let reconciliation = get_by_ticket(&conn, ticket_id).unwrap().unwrap();
        assert_eq!(reconciliation.match_type, "Automatic");
        assert_eq!(reconciliation.match_confidence, Some(0.95));
    }

    /// US3, Escenario de aceptación 2: origen manual, sin confianza, igualmente distinguible.
    #[test]
    fn conciliacion_manual_expone_origen_sin_confianza_us3() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -45.30);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 45.30);

        link_ticket(&conn, record_id, ticket_id, "Manual", None).unwrap();

        let reconciliation = get_by_ticket(&conn, ticket_id).unwrap().unwrap();
        assert_eq!(reconciliation.match_type, "Manual");
        assert_eq!(reconciliation.match_confidence, None);
    }

    /// FR-006: un `matchConfidence` con `matchType = "Manual"` es un error de cliente, no un dato
    /// silenciosamente descartado.
    #[test]
    fn match_confidence_con_match_type_manual_se_rechaza() {
        let conn = conn_with_schema();
        let record_id = seed_bank_movement(&conn, "2026-08-20", -45.30);
        let ticket_id = seed_ticket(&conn, "2026-08-20", 45.30);

        let result = link_ticket(&conn, record_id, ticket_id, "Manual", Some(0.5));

        assert!(matches!(result, Err(DomainError::Validation(_))));
    }
}
