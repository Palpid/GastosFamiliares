//! Transferencias entre cuentas propias (`specs/039-advanced-bank-reconciliation`, US2): marcar
//! un par de movimientos (uno de salida, uno de entrada) como la misma transferencia — no cuenta
//! como ingreso ni gasto en ningún informe (FR-008/T009), pero ambos movimientos siguen siendo
//! consultables en el histórico de su cuenta (no se borra ni modifica ninguno).

use crate::domain::tickets::DomainError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInternalTransferRequest {
    pub outgoing_record_id: i64,
    pub incoming_record_id: i64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InternalTransferResponse {
    pub id: i64,
    pub outgoing_record_id: i64,
    pub incoming_record_id: i64,
}

fn map_insert_error(e: rusqlite::Error) -> DomainError {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = e {
        if sqlite_err.code == rusqlite::ErrorCode::ConstraintViolation {
            return DomainError::Conflict(
                "Uno de los dos movimientos ya es parte de otra transferencia interna".to_string(),
            );
        }
    }
    DomainError::from(e)
}

/// FR-007: ambos movimientos deben existir; `UNIQUE` en ambas columnas de `internal_transfers`
/// aplica que un movimiento es como mucho una pata de una única transferencia.
pub fn create(
    conn: &Connection,
    request: CreateInternalTransferRequest,
) -> Result<InternalTransferResponse, DomainError> {
    for record_id in [request.outgoing_record_id, request.incoming_record_id] {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM bank_statement_records WHERE id = ?1)",
            [record_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(DomainError::NotFound);
        }
    }

    conn.execute(
        "INSERT INTO internal_transfers (outgoing_record_id, incoming_record_id) VALUES (?1, ?2)",
        rusqlite::params![request.outgoing_record_id, request.incoming_record_id],
    )
    .map_err(map_insert_error)?;
    let id = conn.last_insert_rowid();

    Ok(InternalTransferResponse {
        id,
        outgoing_record_id: request.outgoing_record_id,
        incoming_record_id: request.incoming_record_id,
    })
}

/// FR-020: deshace la marca — ambos movimientos vuelven a contarse como ingreso/gasto normal,
/// sin borrar ninguno de los dos.
pub fn delete(conn: &Connection, id: i64) -> Result<(), DomainError> {
    let deleted = conn.execute("DELETE FROM internal_transfers WHERE id = ?1", [id])?;
    if deleted == 0 {
        return Err(DomainError::NotFound);
    }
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
             VALUES (?1, '2026-08-20', 'Transferencia', ?2, 'Imported')",
            rusqlite::params![import_id, amount],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn create_vincula_los_dos_movimientos_fr007() {
        let conn = conn_with_schema();
        let account1 = seed_account(&conn);
        let account2 = seed_account(&conn);
        let outgoing = seed_record(&conn, account1, -500.0);
        let incoming = seed_record(&conn, account2, 500.0);

        let response = create(
            &conn,
            CreateInternalTransferRequest {
                outgoing_record_id: outgoing,
                incoming_record_id: incoming,
            },
        )
        .unwrap();

        assert_eq!(response.outgoing_record_id, outgoing);
        assert_eq!(response.incoming_record_id, incoming);
    }

    #[test]
    fn create_movimiento_ya_usado_en_otra_transferencia_se_rechaza_fr007() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let a = seed_record(&conn, account, -500.0);
        let b = seed_record(&conn, account, 500.0);
        let c = seed_record(&conn, account, 200.0);

        create(
            &conn,
            CreateInternalTransferRequest {
                outgoing_record_id: a,
                incoming_record_id: b,
            },
        )
        .unwrap();

        let result = create(
            &conn,
            CreateInternalTransferRequest {
                outgoing_record_id: a,
                incoming_record_id: c,
            },
        );

        assert!(matches!(result, Err(DomainError::Conflict(_))));
    }

    #[test]
    fn delete_deshace_sin_borrar_los_movimientos_fr020() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let outgoing = seed_record(&conn, account, -500.0);
        let incoming = seed_record(&conn, account, 500.0);
        let response = create(
            &conn,
            CreateInternalTransferRequest {
                outgoing_record_id: outgoing,
                incoming_record_id: incoming,
            },
        )
        .unwrap();

        delete(&conn, response.id).unwrap();

        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM bank_statement_records WHERE id IN (?1, ?2)",
                [outgoing, incoming],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(exists, 2); // ambos siguen existiendo
    }

    #[test]
    fn create_movimiento_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        let account = seed_account(&conn);
        let real = seed_record(&conn, account, -500.0);

        assert!(matches!(
            create(
                &conn,
                CreateInternalTransferRequest {
                    outgoing_record_id: real,
                    incoming_record_id: 9999,
                },
            ),
            Err(DomainError::NotFound)
        ));
    }
}
