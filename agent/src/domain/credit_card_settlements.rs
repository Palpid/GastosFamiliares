//! Tarjetas de crédito y sus liquidaciones (`specs/039-advanced-bank-reconciliation`, US1): una
//! compra con tarjeta de crédito aumenta el saldo pendiente de la cuenta; la liquidación
//! periódica lo reduce sin generar un gasto adicional (ese cargo se trata como transferencia,
//! T009). Soporta dos modos de identificar compras liquidables (research.md R2): "modo A" —
//! registros de un extracto de tarjeta detallado (`bank_statement_records` con
//! `movement_type IN ('Expense','Refund')` importados en una cuenta `CreditCard`) — y "modo B" —
//! tickets marcados con `payment_account_id` sin ningún movimiento bancario propio.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

// --- DTOs ------------------------------------------------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CreditCardBalanceResponse {
    pub account_id: i64,
    pub pending_balance: f64,
    /// true si existen registros de extracto de tarjeta (modo A) para esta cuenta — informativo,
    /// no cambia el cálculo (research.md R2: los dos modos coexisten).
    pub has_detailed_statement: bool,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SettleableItem {
    pub item_type: String,
    pub item_id: i64,
    pub description: Option<String>,
    pub date: String,
    pub amount: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementItemInput {
    pub item_type: String,
    pub item_id: i64,
    pub amount_applied: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSettlementRequest {
    pub credit_card_account_id: i64,
    pub settlement_record_id: i64,
    pub items: Vec<SettlementItemInput>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SettlementResponse {
    pub id: i64,
    pub credit_card_account_id: i64,
    pub settlement_record_id: i64,
    pub amount: f64,
    pub is_partial: bool,
    pub items: Vec<SettlementItemResponse>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SettlementItemResponse {
    pub item_type: String,
    pub item_id: i64,
    pub amount_applied: f64,
}

// --- Helpers internos --------------------------------------------------------------------------

fn is_credit_card_account(conn: &Connection, account_id: i64) -> Result<bool, DomainError> {
    let account_type: Option<String> = conn
        .query_row(
            "SELECT account_type FROM bank_accounts WHERE id = ?1",
            [account_id],
            |row| row.get(0),
        )
        .optional()?;
    match account_type {
        None => Err(DomainError::NotFound),
        Some(t) => Ok(t == "CreditCard"),
    }
}

/// Compras (tickets modo B + registros modo A) atribuidas a la cuenta que todavía no aparecen en
/// ningún `credit_card_settlement_items` — la base tanto del saldo pendiente como de la lista de
/// ítems liquidables.
fn unsettled_items(conn: &Connection, account_id: i64) -> Result<Vec<SettleableItem>, DomainError> {
    let mut items = Vec::new();

    // Modo B: tickets marcados con esta cuenta como forma de pago, sin liquidar todavía.
    let mut ticket_stmt = conn.prepare(
        "SELECT id, description, ticket_date, total FROM tickets \
         WHERE payment_account_id = ?1 \
           AND id NOT IN (SELECT item_id FROM credit_card_settlement_items WHERE item_type = 'Ticket')",
    )?;
    let tickets = ticket_stmt.query_map([account_id], |row| {
        Ok(SettleableItem {
            item_type: "Ticket".to_string(),
            item_id: row.get(0)?,
            description: row.get(1)?,
            date: row.get(2)?,
            amount: row.get(3)?,
        })
    })?;
    for item in tickets {
        items.push(item?);
    }

    // Modo A: registros del extracto de tarjeta importados en esta cuenta (vía
    // bank_statement_imports.bank_account_id), sin liquidar todavía. El importe se conserva con
    // signo (Expense negativo, Refund positivo o viceversa según lo importado) — es lo que
    // permite que una devolución reduzca el saldo pendiente sin más lógica especial (FR-006).
    let mut record_stmt = conn.prepare(
        "SELECT bsr.id, bsr.description, bsr.transaction_date, bsr.amount \
         FROM bank_statement_records bsr \
         JOIN bank_statement_imports bsi ON bsi.id = bsr.bank_statement_import_id \
         WHERE bsi.bank_account_id = ?1 AND bsr.movement_type IN ('Expense', 'Refund') \
           AND bsr.id NOT IN (SELECT item_id FROM credit_card_settlement_items WHERE item_type = 'BankStatementRecord')",
    )?;
    let records = record_stmt.query_map([account_id], |row| {
        let amount: f64 = row.get(3)?;
        Ok(SettleableItem {
            item_type: "BankStatementRecord".to_string(),
            item_id: row.get(0)?,
            description: row.get(1)?,
            date: row.get(2)?,
            amount: amount.abs(),
        })
    })?;
    for item in records {
        items.push(item?);
    }

    Ok(items)
}

// --- API pública ---------------------------------------------------------------------------------

/// R3: calculado en cada consulta, nunca acumulado — mismo espíritu que `banks::get_balance`.
/// Suma de las compras no liquidadas (modo A y B mezclados); una devolución (importe negativo,
/// FR-006) resta de forma natural sin ningún caso especial.
pub fn pending_balance(
    conn: &Connection,
    account_id: i64,
) -> Result<CreditCardBalanceResponse, DomainError> {
    if !is_credit_card_account(conn, account_id)? {
        return Err(DomainError::Conflict(
            "La cuenta no es una cuenta de tarjeta de crédito".to_string(),
        ));
    }

    let items = unsettled_items(conn, account_id)?;
    let pending_balance: f64 = items.iter().map(|i| i.amount).sum();
    let has_detailed_statement: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM bank_statement_records bsr \
         JOIN bank_statement_imports bsi ON bsi.id = bsr.bank_statement_import_id \
         WHERE bsi.bank_account_id = ?1)",
        [account_id],
        |row| row.get(0),
    )?;

    Ok(CreditCardBalanceResponse {
        account_id,
        pending_balance,
        has_detailed_statement,
    })
}

pub fn settleable_items(
    conn: &Connection,
    account_id: i64,
) -> Result<Vec<SettleableItem>, DomainError> {
    if !is_credit_card_account(conn, account_id)? {
        return Err(DomainError::Conflict(
            "La cuenta no es una cuenta de tarjeta de crédito".to_string(),
        ));
    }
    unsettled_items(conn, account_id)
}

fn map_insert_error(e: rusqlite::Error) -> DomainError {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = e {
        if sqlite_err.code == rusqlite::ErrorCode::ConstraintViolation {
            return DomainError::Conflict(
                "Uno de los ítems ya está liquidado en otra liquidación".to_string(),
            );
        }
    }
    DomainError::from(e)
}

/// FR-003/FR-004/FR-005: liquida el conjunto de ítems indicado contra el movimiento bancario de
/// la liquidación — `isPartial` se calcula comparando la suma liquidada con el saldo pendiente
/// justo antes de esta operación.
pub fn create(
    conn: &Connection,
    request: CreateSettlementRequest,
) -> Result<SettlementResponse, DomainError> {
    if !is_credit_card_account(conn, request.credit_card_account_id)? {
        return Err(DomainError::Conflict(
            "La cuenta no es una cuenta de tarjeta de crédito".to_string(),
        ));
    }
    let balance_before = pending_balance(conn, request.credit_card_account_id)?.pending_balance;

    let settlement_amount: f64 = request.items.iter().map(|i| i.amount_applied).sum();
    let is_partial = settlement_amount < balance_before - 0.01;

    conn.execute_batch("BEGIN")?;
    let result = (|| -> Result<i64, DomainError> {
        conn.execute(
            "INSERT INTO credit_card_settlements (credit_card_account_id, settlement_record_id, amount, is_partial) \
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                request.credit_card_account_id,
                request.settlement_record_id,
                settlement_amount,
                is_partial as i64,
            ],
        )?;
        let settlement_id = conn.last_insert_rowid();

        for item in &request.items {
            conn.execute(
                "INSERT INTO credit_card_settlement_items (settlement_id, item_type, item_id, amount_applied) \
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![settlement_id, item.item_type, item.item_id, item.amount_applied],
            )
            .map_err(map_insert_error)?;
        }
        Ok(settlement_id)
    })();

    let settlement_id = match result {
        Ok(id) => {
            conn.execute_batch("COMMIT")?;
            id
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK")?;
            return Err(e);
        }
    };

    get(conn, settlement_id)
}

pub fn get(conn: &Connection, id: i64) -> Result<SettlementResponse, DomainError> {
    let header: Option<(i64, i64, f64, i64)> = conn
        .query_row(
            "SELECT credit_card_account_id, settlement_record_id, amount, is_partial \
             FROM credit_card_settlements WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((credit_card_account_id, settlement_record_id, amount, is_partial)) = header else {
        return Err(DomainError::NotFound);
    };

    let mut stmt = conn.prepare(
        "SELECT item_type, item_id, amount_applied FROM credit_card_settlement_items WHERE settlement_id = ?1 ORDER BY id",
    )?;
    let items = stmt
        .query_map([id], |row| {
            Ok(SettlementItemResponse {
                item_type: row.get(0)?,
                item_id: row.get(1)?,
                amount_applied: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(SettlementResponse {
        id,
        credit_card_account_id,
        settlement_record_id,
        amount,
        is_partial: is_partial != 0,
        items,
    })
}

/// FR-020: deshace la liquidación — los ítems vuelven a estar disponibles, nada se borra salvo
/// las filas propias de la liquidación.
pub fn delete(conn: &Connection, id: i64) -> Result<(), DomainError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM credit_card_settlements WHERE id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "DELETE FROM credit_card_settlement_items WHERE settlement_id = ?1",
        [id],
    )?;
    conn.execute("DELETE FROM credit_card_settlements WHERE id = ?1", [id])?;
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
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();
        conn
    }

    fn seed_credit_card_account(conn: &Connection) -> i64 {
        let bank = banks::create_bank(
            conn,
            banks::BankRequest {
                name: "Visa".into(),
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
                account_number: Some("****1234".into()),
                alias: None,
                currency: Some("EUR".into()),
                is_active: true,
                initial_balance: 0.0,
                initial_balance_date: Some("2026-01-01".into()),
                member_ids: vec![1],
                account_type: "CreditCard".into(),
                is_family_account: false,
            },
        )
        .unwrap();
        account.id
    }

    fn seed_checking_account(conn: &Connection) -> i64 {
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
        account.id
    }

    fn seed_ticket_paid_with(conn: &Connection, account_id: i64, total: f64) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method, payment_account_id) \
             VALUES ('Compra', '2026-08-10', ?1, 1, 'Completed', 'Pending', 'Gasto', 'Manual', ?2)",
            rusqlite::params![total, account_id],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    /// Inserta un movimiento de liquidación en una cuenta corriente cualquiera — no participa en
    /// el saldo pendiente de la tarjeta, solo sirve como `settlement_record_id`.
    fn seed_settlement_movement(conn: &Connection, checking_account_id: i64) -> i64 {
        conn.execute(
            "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count) \
             VALUES (?1, 'x.csv', CURRENT_TIMESTAMP, 'Parsed', 1)",
            [checking_account_id],
        )
        .unwrap();
        let import_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, description, amount, status) \
             VALUES (?1, '2026-09-01', 'Liquidación Visa', -100.0, 'Pending')",
            [import_id],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn pending_balance_suma_compras_modo_b_no_liquidadas() {
        let conn = conn_with_schema();
        let card_id = seed_credit_card_account(&conn);
        seed_ticket_paid_with(&conn, card_id, 30.0);
        seed_ticket_paid_with(&conn, card_id, 20.0);

        let balance = pending_balance(&conn, card_id).unwrap();

        assert_eq!(balance.pending_balance, 50.0);
    }

    #[test]
    fn pending_balance_cuenta_no_es_credit_card_se_rechaza() {
        let conn = conn_with_schema();
        let checking_id = seed_checking_account(&conn);

        assert!(matches!(
            pending_balance(&conn, checking_id),
            Err(DomainError::Conflict(_))
        ));
    }

    #[test]
    fn create_liquida_y_reduce_el_saldo_pendiente_fr003() {
        let conn = conn_with_schema();
        let card_id = seed_credit_card_account(&conn);
        let checking_id = seed_checking_account(&conn);
        let ticket_id = seed_ticket_paid_with(&conn, card_id, 30.0);
        let settlement_record_id = seed_settlement_movement(&conn, checking_id);

        let response = create(
            &conn,
            CreateSettlementRequest {
                credit_card_account_id: card_id,
                settlement_record_id,
                items: vec![SettlementItemInput {
                    item_type: "Ticket".to_string(),
                    item_id: ticket_id,
                    amount_applied: 30.0,
                }],
            },
        )
        .unwrap();

        assert!(!response.is_partial);
        let balance = pending_balance(&conn, card_id).unwrap();
        assert_eq!(balance.pending_balance, 0.0);
    }

    #[test]
    fn create_liquidacion_parcial_deja_visible_lo_pendiente_fr005() {
        let conn = conn_with_schema();
        let card_id = seed_credit_card_account(&conn);
        let checking_id = seed_checking_account(&conn);
        seed_ticket_paid_with(&conn, card_id, 30.0);
        let ticket2 = seed_ticket_paid_with(&conn, card_id, 20.0);
        let settlement_record_id = seed_settlement_movement(&conn, checking_id);

        let response = create(
            &conn,
            CreateSettlementRequest {
                credit_card_account_id: card_id,
                settlement_record_id,
                items: vec![SettlementItemInput {
                    item_type: "Ticket".to_string(),
                    item_id: ticket2,
                    amount_applied: 20.0,
                }],
            },
        )
        .unwrap();

        assert!(response.is_partial);
        let balance = pending_balance(&conn, card_id).unwrap();
        assert_eq!(balance.pending_balance, 30.0); // la compra de 30 sigue pendiente
    }

    /// FR-006: una devolución (ticket con importe negativo) reduce el saldo pendiente sin borrar
    /// la compra original.
    #[test]
    fn devolucion_reduce_el_saldo_pendiente_sin_perder_la_compra_fr006() {
        let conn = conn_with_schema();
        let card_id = seed_credit_card_account(&conn);
        let purchase_id = seed_ticket_paid_with(&conn, card_id, 50.0);
        seed_ticket_paid_with(&conn, card_id, -20.0); // devolución parcial

        let balance = pending_balance(&conn, card_id).unwrap();

        assert_eq!(balance.pending_balance, 30.0);
        // la compra original sigue existiendo, sin modificar
        let original_total: f64 = conn
            .query_row(
                "SELECT total FROM tickets WHERE id = ?1",
                [purchase_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(original_total, 50.0);
    }

    #[test]
    fn item_ya_liquidado_no_puede_liquidarse_dos_veces() {
        let conn = conn_with_schema();
        let card_id = seed_credit_card_account(&conn);
        let checking_id = seed_checking_account(&conn);
        let ticket_id = seed_ticket_paid_with(&conn, card_id, 30.0);
        let record1 = seed_settlement_movement(&conn, checking_id);
        let record2 = seed_settlement_movement(&conn, checking_id);

        create(
            &conn,
            CreateSettlementRequest {
                credit_card_account_id: card_id,
                settlement_record_id: record1,
                items: vec![SettlementItemInput {
                    item_type: "Ticket".to_string(),
                    item_id: ticket_id,
                    amount_applied: 30.0,
                }],
            },
        )
        .unwrap();

        let result = create(
            &conn,
            CreateSettlementRequest {
                credit_card_account_id: card_id,
                settlement_record_id: record2,
                items: vec![SettlementItemInput {
                    item_type: "Ticket".to_string(),
                    item_id: ticket_id,
                    amount_applied: 30.0,
                }],
            },
        );

        assert!(matches!(result, Err(DomainError::Conflict(_))));
    }

    #[test]
    fn delete_deshace_la_liquidacion_y_libera_los_items_fr020() {
        let conn = conn_with_schema();
        let card_id = seed_credit_card_account(&conn);
        let checking_id = seed_checking_account(&conn);
        let ticket_id = seed_ticket_paid_with(&conn, card_id, 30.0);
        let settlement_record_id = seed_settlement_movement(&conn, checking_id);
        let response = create(
            &conn,
            CreateSettlementRequest {
                credit_card_account_id: card_id,
                settlement_record_id,
                items: vec![SettlementItemInput {
                    item_type: "Ticket".to_string(),
                    item_id: ticket_id,
                    amount_applied: 30.0,
                }],
            },
        )
        .unwrap();

        delete(&conn, response.id).unwrap();

        let balance = pending_balance(&conn, card_id).unwrap();
        assert_eq!(balance.pending_balance, 30.0);
        // el ticket sigue existiendo
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tickets WHERE id = ?1",
                [ticket_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(exists, 1);
    }
}
