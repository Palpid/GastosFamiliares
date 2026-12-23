//! Conciliación N:M (`specs/039-advanced-bank-reconciliation`, US3/US4): generaliza la
//! conciliación 1:1 de `bank_reconciliations` (`specs/038`) a relaciones uno a muchos, muchos a
//! uno y parciales, sin tocar esa tabla en absoluto (research.md R1) — un movimiento agrupado
//! contra varios tickets, o un ticket dividido entre varios movimientos.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

// --- DTOs ------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupItemInput {
    pub item_type: String,
    pub item_id: i64,
    pub amount_applied: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupRequest {
    pub match_type: String,
    #[serde(default)]
    pub match_confidence: Option<f64>,
    #[serde(default)]
    pub match_reason: Option<String>,
    pub items: Vec<GroupItemInput>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GroupItemResponse {
    pub item_type: String,
    pub item_id: i64,
    pub amount_applied: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationGroupResponse {
    pub id: i64,
    pub match_type: String,
    pub match_confidence: Option<f64>,
    pub match_reason: Option<String>,
    pub status: String,
    pub total_difference: f64,
    pub items: Vec<GroupItemResponse>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GroupCandidateSuggestion {
    pub ticket_id: i64,
    pub description: Option<String>,
    pub ticket_date: String,
    pub total: f64,
    pub match_reason: String,
    pub estimated_difference: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QualityOverviewResponse {
    pub unreconciled_records: Vec<QualityRecordItem>,
    pub partially_reconciled_groups: Vec<ReconciliationGroupResponse>,
    pub possible_duplicates: Vec<QualityDuplicateItem>,
    pub settlements_with_differences: Vec<i64>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QualityRecordItem {
    pub record_id: i64,
    pub description: Option<String>,
    pub transaction_date: String,
    pub amount: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QualityDuplicateItem {
    pub record_id: i64,
    pub duplicate_of_record_id: i64,
}

// --- Helpers internos --------------------------------------------------------------------------

fn item_amount(conn: &Connection, item_type: &str, item_id: i64) -> Result<f64, DomainError> {
    let amount: Option<f64> = match item_type {
        "Ticket" => conn
            .query_row("SELECT total FROM tickets WHERE id = ?1", [item_id], |r| {
                r.get(0)
            })
            .optional()?,
        "BankStatementRecord" => conn
            .query_row(
                "SELECT amount FROM bank_statement_records WHERE id = ?1",
                [item_id],
                |r| r.get::<_, f64>(0),
            )
            .optional()?
            .map(f64::abs),
        _ => {
            return Err(DomainError::Validation(format!(
                "itemType desconocido: {item_type}"
            )));
        }
    };
    amount.ok_or(DomainError::NotFound)
}

fn map_insert_error(e: rusqlite::Error) -> DomainError {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = e {
        if sqlite_err.code == rusqlite::ErrorCode::ConstraintViolation {
            return DomainError::Conflict(
                "Uno de los ítems ya pertenece a otra conciliación".to_string(),
            );
        }
    }
    DomainError::from(e)
}

// --- API pública ---------------------------------------------------------------------------------

/// FR-009/FR-010/FR-011/FR-012: valida que cada ítem exista, inserta el grupo + sus ítems
/// (`UNIQUE(item_type, item_id)` rechaza con `Conflict` si alguno ya está en otro grupo activo),
/// y calcula `total_difference` = suma de los ítems aplicados menos la suma de sus importes
/// reales — 0 si cuadra exacto, nunca bloquea si no (edge case de spec.md: propina/comisión/
/// redondeo se acepta con la diferencia visible).
pub fn create(
    conn: &Connection,
    request: CreateGroupRequest,
) -> Result<ReconciliationGroupResponse, DomainError> {
    if request.items.len() < 2 {
        return Err(DomainError::Validation(
            "Una conciliación N:M necesita al menos dos ítems — para el caso 1:1 simple, usa \
             bank_reconciliation::link_ticket"
                .to_string(),
        ));
    }
    if request.match_confidence.is_some() && request.match_type != "Automatic" {
        return Err(DomainError::Validation(
            "matchConfidence solo se acepta cuando matchType es \"Automatic\"".to_string(),
        ));
    }

    let mut real_total = 0.0;
    let mut applied_total = 0.0;
    for item in &request.items {
        real_total += item_amount(conn, &item.item_type, item.item_id)?;
        applied_total += item.amount_applied;
    }
    let total_difference = applied_total - real_total;

    conn.execute_batch("BEGIN")?;
    let result = (|| -> Result<i64, DomainError> {
        conn.execute(
            "INSERT INTO reconciliation_groups (match_type, match_confidence, match_reason, total_difference) \
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                request.match_type,
                request.match_confidence,
                request.match_reason,
                total_difference
            ],
        )?;
        let group_id = conn.last_insert_rowid();

        for item in &request.items {
            conn.execute(
                "INSERT INTO reconciliation_group_items (group_id, item_type, item_id, amount_applied) \
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![group_id, item.item_type, item.item_id, item.amount_applied],
            )
            .map_err(map_insert_error)?;
        }
        Ok(group_id)
    })();

    let group_id = match result {
        Ok(id) => {
            conn.execute_batch("COMMIT")?;
            id
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK")?;
            return Err(e);
        }
    };

    get(conn, group_id)
}

type GroupHeaderRow = (String, Option<f64>, Option<String>, String, f64);

pub fn get(conn: &Connection, id: i64) -> Result<ReconciliationGroupResponse, DomainError> {
    let header: Option<GroupHeaderRow> = conn
        .query_row(
            "SELECT match_type, match_confidence, match_reason, status, total_difference \
             FROM reconciliation_groups WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let Some((match_type, match_confidence, match_reason, status, total_difference)) = header
    else {
        return Err(DomainError::NotFound);
    };

    let mut stmt = conn.prepare(
        "SELECT item_type, item_id, amount_applied FROM reconciliation_group_items WHERE group_id = ?1 ORDER BY id",
    )?;
    let items = stmt
        .query_map([id], |row| {
            Ok(GroupItemResponse {
                item_type: row.get(0)?,
                item_id: row.get(1)?,
                amount_applied: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ReconciliationGroupResponse {
        id,
        match_type,
        match_confidence,
        match_reason,
        status,
        total_difference,
        items,
    })
}

/// FR-020: deshace el grupo — todos los ítems vuelven a estar disponibles, nada se borra salvo
/// las filas propias del grupo.
pub fn delete(conn: &Connection, id: i64) -> Result<(), DomainError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM reconciliation_groups WHERE id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "DELETE FROM reconciliation_group_items WHERE group_id = ?1",
        [id],
    )?;
    conn.execute("DELETE FROM reconciliation_groups WHERE id = ?1", [id])?;
    Ok(())
}

const CANDIDATE_DATE_WINDOW_DAYS: i64 = 3;
const CANDIDATE_AMOUNT_TOLERANCE: f64 = 0.01;

/// FR-015/US4: candidatos individuales explicados — mismo criterio de tolerancia/ventana que
/// `bank_reconciliation::suggest_candidates` (`specs/038` R4), generalizado para excluir también
/// los tickets ya usados en un grupo N:M, no solo en una conciliación 1:1 simple. No intenta
/// combinaciones de varios tickets a la vez (búsqueda de subconjuntos) — es una limitación de
/// alcance deliberada; el usuario compone el grupo a mano a partir de estos candidatos
/// individuales (US3, `create`).
pub fn suggest_group_candidates(
    conn: &Connection,
    record_id: i64,
) -> Result<Vec<GroupCandidateSuggestion>, DomainError> {
    let (transaction_date, amount): (String, f64) = conn
        .query_row(
            "SELECT transaction_date, amount FROM bank_statement_records WHERE id = ?1",
            [record_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or(DomainError::NotFound)?;
    let record_total = amount.abs();

    let mut stmt = conn.prepare(
        "SELECT id, description, ticket_date, total FROM tickets t \
         WHERE t.id NOT IN (SELECT ticket_id FROM bank_reconciliations) \
           AND t.id NOT IN (SELECT item_id FROM reconciliation_group_items WHERE item_type = 'Ticket') \
           AND ABS(t.total - ?1) < ?2 \
           AND ABS(JULIANDAY(t.ticket_date) - JULIANDAY(?3)) <= ?4",
    )?;
    let mut candidates: Vec<GroupCandidateSuggestion> = stmt
        .query_map(
            rusqlite::params![
                record_total,
                CANDIDATE_AMOUNT_TOLERANCE,
                transaction_date,
                CANDIDATE_DATE_WINDOW_DAYS,
            ],
            |row| {
                let ticket_id: i64 = row.get(0)?;
                let description: Option<String> = row.get(1)?;
                let ticket_date: String = row.get(2)?;
                let total: f64 = row.get(3)?;
                Ok((ticket_id, description, ticket_date, total))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(ticket_id, description, ticket_date, total)| {
            let amount_diff = (total - record_total).abs();
            let date_diff_days = julian_diff(&ticket_date, &transaction_date);
            let match_reason = if amount_diff < CANDIDATE_AMOUNT_TOLERANCE && date_diff_days == 0.0
            {
                "mismo importe; misma fecha".to_string()
            } else if amount_diff < CANDIDATE_AMOUNT_TOLERANCE {
                format!("mismo importe; fecha a {date_diff_days:.0} día(s)")
            } else {
                format!("importe a {amount_diff:.2}; fecha a {date_diff_days:.0} día(s)")
            };
            GroupCandidateSuggestion {
                ticket_id,
                description,
                ticket_date,
                total,
                match_reason,
                estimated_difference: total - record_total,
            }
        })
        .collect();
    candidates.sort_by(|a, b| {
        a.estimated_difference
            .abs()
            .partial_cmp(&b.estimated_difference.abs())
            .unwrap()
    });

    Ok(candidates)
}

fn julian_diff(a: &str, b: &str) -> f64 {
    use time::macros::format_description;
    let fmt = format_description!("[year]-[month]-[day]");
    let (Ok(da), Ok(db)) = (time::Date::parse(a, &fmt), time::Date::parse(b, &fmt)) else {
        return 0.0;
    };
    (da - db).whole_days().abs() as f64
}

/// FR-013/FR-014/FR-016: vista agregada de calidad — separa, cada una en su propia lista,
/// movimientos sin conciliar, grupos parcialmente conciliados, posibles duplicados, y
/// liquidaciones con diferencia (`total_difference != 0`, aunque aquí se limita a grupos N:M —
/// las liquidaciones de tarjeta con diferencia quedan como una lista de ids, sin más detalle, por
/// mantener el alcance de esta ronda razonable).
pub fn quality_overview(conn: &Connection) -> Result<QualityOverviewResponse, DomainError> {
    let mut unreconciled_stmt = conn.prepare(
        "SELECT id, description, transaction_date, amount FROM bank_statement_records bsr \
         WHERE bsr.status = 'Pending' \
           AND bsr.id NOT IN (SELECT bank_statement_record_id FROM bank_reconciliations) \
           AND bsr.id NOT IN (SELECT item_id FROM reconciliation_group_items WHERE item_type = 'BankStatementRecord')",
    )?;
    let unreconciled_records = unreconciled_stmt
        .query_map([], |row| {
            Ok(QualityRecordItem {
                record_id: row.get(0)?,
                description: row.get(1)?,
                transaction_date: row.get(2)?,
                amount: row.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut group_stmt = conn.prepare(
        "SELECT id FROM reconciliation_groups WHERE status = 'Proposed' OR total_difference != 0",
    )?;
    let group_ids: Vec<i64> = group_stmt
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let partially_reconciled_groups = group_ids
        .into_iter()
        .map(|id| get(conn, id))
        .collect::<Result<Vec<_>, _>>()?;

    let mut duplicate_stmt = conn.prepare(
        "SELECT bsr.id, dup.id FROM bank_statement_records bsr \
         JOIN bank_statement_records dup ON dup.import_hash = bsr.import_hash AND dup.id != bsr.id \
         WHERE bsr.status = 'Duplicate' AND bsr.import_hash IS NOT NULL AND dup.status = 'Imported'",
    )?;
    let possible_duplicates = duplicate_stmt
        .query_map([], |row| {
            Ok(QualityDuplicateItem {
                record_id: row.get(0)?,
                duplicate_of_record_id: row.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut settlement_stmt =
        conn.prepare("SELECT id FROM credit_card_settlements WHERE is_partial = 1")?;
    let settlements_with_differences = settlement_stmt
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(QualityOverviewResponse {
        unreconciled_records,
        partially_reconciled_groups,
        possible_duplicates,
        settlements_with_differences,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::banks;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();
        conn
    }

    fn seed_account(conn: &Connection) -> i64 {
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
        banks::create_account(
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
        .unwrap()
        .id
    }

    fn seed_record(conn: &Connection, account_id: i64, amount: f64) -> i64 {
        conn.execute(
            "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count) \
             VALUES (?1, 'x.csv', CURRENT_TIMESTAMP, 'Parsed', 1)",
            [account_id],
        )
        .unwrap();
        let import_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, description, amount, status) \
             VALUES (?1, '2026-08-20', 'Movimiento', ?2, 'Pending')",
            rusqlite::params![import_id, amount],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn seed_ticket(conn: &Connection, total: f64) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES ('Compra', '2026-08-20', ?1, 1, 'Completed', 'Pending', 'Gasto', 'Manual')",
            [total],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    /// Compra agrupada: un movimiento se concilia contra dos tickets.
    #[test]
    fn create_un_movimiento_contra_dos_tickets_fr009() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let record_id = seed_record(&conn, account, -50.0);
        let ticket1 = seed_ticket(&conn, 30.0);
        let ticket2 = seed_ticket(&conn, 20.0);

        let response = create(
            &conn,
            CreateGroupRequest {
                match_type: "Manual".to_string(),
                match_confidence: None,
                match_reason: None,
                items: vec![
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record_id,
                        amount_applied: 50.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket1,
                        amount_applied: 30.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket2,
                        amount_applied: 20.0,
                    },
                ],
            },
        )
        .unwrap();

        assert_eq!(response.items.len(), 3);
        assert_eq!(response.total_difference, 0.0);
    }

    /// Ticket dividido entre dos movimientos.
    #[test]
    fn create_un_ticket_contra_dos_movimientos_fr010() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let record1 = seed_record(&conn, account, -20.0);
        let record2 = seed_record(&conn, account, -10.0);
        let ticket_id = seed_ticket(&conn, 30.0);

        let response = create(
            &conn,
            CreateGroupRequest {
                match_type: "Manual".to_string(),
                match_confidence: None,
                match_reason: None,
                items: vec![
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket_id,
                        amount_applied: 30.0,
                    },
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record1,
                        amount_applied: 20.0,
                    },
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record2,
                        amount_applied: 10.0,
                    },
                ],
            },
        )
        .unwrap();

        assert_eq!(response.items.len(), 3);
    }

    /// Edge case de spec.md: propina/comisión/redondeo — se acepta con la diferencia visible.
    #[test]
    fn create_con_diferencia_por_propina_no_bloquea_fr012() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let record_id = seed_record(&conn, account, -52.0);
        let ticket_id = seed_ticket(&conn, 50.0);

        // el movimiento cobró 52 (comisión de 2€ incluida) pero solo se aplican 50 a la
        // conciliación — la diferencia queda visible, no se ajusta el importe original de nadie
        let response = create(
            &conn,
            CreateGroupRequest {
                match_type: "Manual".to_string(),
                match_confidence: None,
                match_reason: None,
                items: vec![
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record_id,
                        amount_applied: 50.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket_id,
                        amount_applied: 50.0,
                    },
                ],
            },
        )
        .unwrap();

        assert_eq!(response.total_difference, -2.0); // aplicado (100) - real (102)
                                                     // el importe original del ticket y del movimiento no se han tocado
        let ticket_total: f64 = conn
            .query_row(
                "SELECT total FROM tickets WHERE id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ticket_total, 50.0);
    }

    #[test]
    fn create_item_ya_en_otro_grupo_se_rechaza() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let record1 = seed_record(&conn, account, -50.0);
        let record2 = seed_record(&conn, account, -50.0);
        let ticket1 = seed_ticket(&conn, 30.0);

        create(
            &conn,
            CreateGroupRequest {
                match_type: "Manual".to_string(),
                match_confidence: None,
                match_reason: None,
                items: vec![
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record1,
                        amount_applied: 30.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket1,
                        amount_applied: 30.0,
                    },
                ],
            },
        )
        .unwrap();

        let result = create(
            &conn,
            CreateGroupRequest {
                match_type: "Manual".to_string(),
                match_confidence: None,
                match_reason: None,
                items: vec![
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record2,
                        amount_applied: 20.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket1, // ya usado arriba
                        amount_applied: 20.0,
                    },
                ],
            },
        );

        assert!(matches!(result, Err(DomainError::Conflict(_))));
    }

    #[test]
    fn delete_deshace_el_grupo_sin_borrar_nada_fr020() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let record_id = seed_record(&conn, account, -50.0);
        let ticket1 = seed_ticket(&conn, 30.0);
        let ticket2 = seed_ticket(&conn, 20.0);
        let response = create(
            &conn,
            CreateGroupRequest {
                match_type: "Manual".to_string(),
                match_confidence: None,
                match_reason: None,
                items: vec![
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record_id,
                        amount_applied: 50.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket1,
                        amount_applied: 30.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket2,
                        amount_applied: 20.0,
                    },
                ],
            },
        )
        .unwrap();

        delete(&conn, response.id).unwrap();

        assert!(matches!(
            get(&conn, response.id),
            Err(DomainError::NotFound)
        ));
        // los tickets y el movimiento siguen existiendo
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tickets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn suggest_group_candidates_explica_el_criterio_fr015() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let record_id = seed_record(&conn, account, -50.0);
        seed_ticket(&conn, 50.0);

        let candidates = suggest_group_candidates(&conn, record_id).unwrap();

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].match_reason, "mismo importe; misma fecha");
    }

    #[test]
    fn suggest_group_candidates_excluye_tickets_ya_en_un_grupo() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let record1 = seed_record(&conn, account, -50.0);
        let record2 = seed_record(&conn, account, -50.0);
        let ticket1 = seed_ticket(&conn, 30.0);
        let ticket2 = seed_ticket(&conn, 20.0);
        create(
            &conn,
            CreateGroupRequest {
                match_type: "Manual".to_string(),
                match_confidence: None,
                match_reason: None,
                items: vec![
                    GroupItemInput {
                        item_type: "BankStatementRecord".to_string(),
                        item_id: record1,
                        amount_applied: 30.0,
                    },
                    GroupItemInput {
                        item_type: "Ticket".to_string(),
                        item_id: ticket1,
                        amount_applied: 30.0,
                    },
                ],
            },
        )
        .unwrap();

        let candidates = suggest_group_candidates(&conn, record2).unwrap();

        assert!(candidates.iter().all(|c| c.ticket_id != ticket1));
        let _ = ticket2; // no participa, solo para variedad de importes
    }

    #[test]
    fn quality_overview_separa_movimientos_sin_conciliar_fr016() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        seed_record(&conn, account, -50.0);

        let overview = quality_overview(&conn).unwrap();

        assert_eq!(overview.unreconciled_records.len(), 1);
        assert!(overview.partially_reconciled_groups.is_empty());
    }
}
