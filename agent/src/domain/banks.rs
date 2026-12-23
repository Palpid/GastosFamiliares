//! Bancos y cuentas bancarias (`specs/024-agent-bank-import`), mismo patrón que los módulos de
//! dominio anteriores.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

// --- Bancos ------------------------------------------------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BankResponse {
    pub id: i64,
    pub name: String,
    pub swift_code: Option<String>,
    pub file_helpers_config: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BankRequest {
    pub name: String,
    pub swift_code: Option<String>,
    #[serde(default)]
    pub file_helpers_config: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn map_bank_row(row: &Row) -> rusqlite::Result<BankResponse> {
    let is_active: i64 = row.get(4)?;
    Ok(BankResponse {
        id: row.get(0)?,
        name: row.get(1)?,
        swift_code: row.get(2)?,
        file_helpers_config: row.get(3)?,
        is_active: is_active != 0,
    })
}

const BANK_COLUMNS: &str = "id, name, swift_code, file_helpers_config, is_active";

fn get_bank_header(conn: &Connection, id: i64) -> Result<Option<BankResponse>, DomainError> {
    conn.query_row(
        &format!("SELECT {BANK_COLUMNS} FROM banks WHERE id = ?1"),
        [id],
        map_bank_row,
    )
    .optional()
    .map_err(DomainError::from)
}

pub fn list_banks(conn: &Connection) -> Result<Vec<BankResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!("SELECT {BANK_COLUMNS} FROM banks ORDER BY name"))?;
    let rows = stmt.query_map([], map_bank_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

pub fn get_bank(conn: &Connection, id: i64) -> Result<BankResponse, DomainError> {
    get_bank_header(conn, id)?.ok_or(DomainError::NotFound)
}

pub fn create_bank(conn: &Connection, request: BankRequest) -> Result<BankResponse, DomainError> {
    conn.execute(
        "INSERT INTO banks (name, swift_code, file_helpers_config, is_active) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![request.name, request.swift_code, request.file_helpers_config, request.is_active as i64],
    )?;
    get_bank(conn, conn.last_insert_rowid())
}

pub fn update_bank(
    conn: &Connection,
    id: i64,
    request: BankRequest,
) -> Result<BankResponse, DomainError> {
    if get_bank_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "UPDATE banks SET name = ?1, swift_code = ?2, file_helpers_config = ?3, is_active = ?4 WHERE id = ?5",
        rusqlite::params![request.name, request.swift_code, request.file_helpers_config, request.is_active as i64, id],
    )?;
    get_bank(conn, id)
}

pub fn delete_bank(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_bank_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute("DELETE FROM banks WHERE id = ?1", [id])?;
    Ok(())
}

// --- Cuentas bancarias ---------------------------------------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BankAccountResponse {
    pub id: i64,
    pub bank_id: i64,
    pub account_number: Option<String>,
    pub alias: Option<String>,
    pub currency: Option<String>,
    pub is_active: bool,
    pub initial_balance: f64,
    pub initial_balance_date: Option<String>,
    pub member_ids: Vec<i64>,
    // specs/039-advanced-bank-reconciliation FR-001: "Checking" | "CreditCard", atributo
    // explícito de la cuenta, nunca inferido.
    pub account_type: String,
    // specs/040-family-contributions FR-007: atributo explícito, nunca inferido de qué
    // miembros la comparten (bank_account_members).
    pub is_family_account: bool,
}

fn default_account_type() -> String {
    "Checking".to_string()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBankAccountRequest {
    pub bank_id: i64,
    pub account_number: Option<String>,
    pub alias: Option<String>,
    pub currency: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub initial_balance: f64,
    pub initial_balance_date: Option<String>,
    #[serde(default)]
    pub member_ids: Vec<i64>,
    #[serde(default = "default_account_type")]
    pub account_type: String,
    #[serde(default)]
    pub is_family_account: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBankAccountRequest {
    pub account_number: Option<String>,
    pub alias: Option<String>,
    pub currency: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub initial_balance: f64,
    pub initial_balance_date: Option<String>,
    // `None` = mantener el account_type/is_family_account ya guardados — nunca los resetea por
    // omisión (a diferencia de create, aquí un valor por defecto silencioso rompería cuentas ya
    // existentes en cuanto alguien las editara sin tocar estos campos).
    #[serde(default)]
    pub account_type: Option<String>,
    #[serde(default)]
    pub is_family_account: Option<bool>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBankAccountMembersRequest {
    #[serde(default)]
    pub member_ids: Vec<i64>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BankAccountFilter {
    pub bank_id: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BankAccountBalanceResponse {
    pub bank_account_id: i64,
    pub initial_balance: f64,
    pub initial_balance_date: Option<String>,
    pub movements_sum: f64,
    pub current_balance: f64,
}

fn load_member_ids(conn: &Connection, bank_account_id: i64) -> Result<Vec<i64>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT member_id FROM bank_account_members WHERE bank_account_id = ?1 ORDER BY member_id",
    )?;
    let rows = stmt.query_map([bank_account_id], |row| row.get(0))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

type BankAccountRow = (
    i64,
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
    i64,
    f64,
    Option<String>,
    String,
    i64,
);

fn map_account_row(row: &Row) -> rusqlite::Result<BankAccountRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
    ))
}

const ACCOUNT_COLUMNS: &str = "id, bank_id, account_number, alias, currency, is_active, initial_balance, initial_balance_date, account_type, is_family_account";

fn to_account_response(
    conn: &Connection,
    row: BankAccountRow,
) -> Result<BankAccountResponse, DomainError> {
    let (
        id,
        bank_id,
        account_number,
        alias,
        currency,
        is_active,
        initial_balance,
        initial_balance_date,
        account_type,
        is_family_account,
    ) = row;
    Ok(BankAccountResponse {
        id,
        bank_id,
        account_number,
        alias,
        currency,
        is_active: is_active != 0,
        initial_balance,
        initial_balance_date,
        member_ids: load_member_ids(conn, id)?,
        account_type,
        is_family_account: is_family_account != 0,
    })
}

fn get_account_header_row(
    conn: &Connection,
    id: i64,
) -> Result<Option<BankAccountRow>, DomainError> {
    conn.query_row(
        &format!("SELECT {ACCOUNT_COLUMNS} FROM bank_accounts WHERE id = ?1"),
        [id],
        map_account_row,
    )
    .optional()
    .map_err(DomainError::from)
}

pub fn list_accounts(
    conn: &Connection,
    filter: &BankAccountFilter,
) -> Result<Vec<BankAccountResponse>, DomainError> {
    let rows: Vec<BankAccountRow> = if let Some(bank_id) = filter.bank_id {
        let mut stmt = conn.prepare(&format!(
            "SELECT {ACCOUNT_COLUMNS} FROM bank_accounts WHERE bank_id = ?1 ORDER BY id"
        ))?;
        let rows = stmt.query_map([bank_id], map_account_row)?;
        rows.collect::<Result<_, _>>()?
    } else {
        let mut stmt = conn.prepare(&format!(
            "SELECT {ACCOUNT_COLUMNS} FROM bank_accounts ORDER BY id"
        ))?;
        let rows = stmt.query_map([], map_account_row)?;
        rows.collect::<Result<_, _>>()?
    };
    rows.into_iter()
        .map(|row| to_account_response(conn, row))
        .collect()
}

pub fn get_account(conn: &Connection, id: i64) -> Result<BankAccountResponse, DomainError> {
    let row = get_account_header_row(conn, id)?.ok_or(DomainError::NotFound)?;
    to_account_response(conn, row)
}

pub fn create_account(
    conn: &Connection,
    request: CreateBankAccountRequest,
) -> Result<BankAccountResponse, DomainError> {
    conn.execute(
        "INSERT INTO bank_accounts (bank_id, account_number, alias, currency, is_active, initial_balance, initial_balance_date, account_type, is_family_account) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![request.bank_id, request.account_number, request.alias, request.currency, request.is_active as i64, request.initial_balance, request.initial_balance_date, request.account_type, request.is_family_account as i64],
    )?;
    let id = conn.last_insert_rowid();
    for member_id in &request.member_ids {
        conn.execute(
            "INSERT INTO bank_account_members (bank_account_id, member_id) VALUES (?1, ?2)",
            rusqlite::params![id, member_id],
        )?;
    }
    get_account(conn, id)
}

pub fn update_account(
    conn: &Connection,
    id: i64,
    request: UpdateBankAccountRequest,
) -> Result<BankAccountResponse, DomainError> {
    let Some(existing) = get_account_header_row(conn, id)? else {
        return Err(DomainError::NotFound);
    };
    // account_type/is_family_account = None mantiene el valor ya guardado (existing.8/.9) —
    // nunca los resetea por omisión (ver comentario del campo en UpdateBankAccountRequest).
    let account_type = request.account_type.unwrap_or(existing.8);
    let is_family_account = request
        .is_family_account
        .map(|v| v as i64)
        .unwrap_or(existing.9);
    conn.execute(
        "UPDATE bank_accounts SET account_number = ?1, alias = ?2, currency = ?3, is_active = ?4, \
         initial_balance = ?5, initial_balance_date = ?6, account_type = ?7, is_family_account = ?8 WHERE id = ?9",
        rusqlite::params![
            request.account_number,
            request.alias,
            request.currency,
            request.is_active as i64,
            request.initial_balance,
            request.initial_balance_date,
            account_type,
            is_family_account,
            id
        ],
    )?;
    get_account(conn, id)
}

pub fn update_account_members(
    conn: &Connection,
    id: i64,
    request: UpdateBankAccountMembersRequest,
) -> Result<BankAccountResponse, DomainError> {
    if get_account_header_row(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "DELETE FROM bank_account_members WHERE bank_account_id = ?1",
        [id],
    )?;
    for member_id in &request.member_ids {
        conn.execute(
            "INSERT INTO bank_account_members (bank_account_id, member_id) VALUES (?1, ?2)",
            rusqlite::params![id, member_id],
        )?;
    }
    get_account(conn, id)
}

pub fn delete_account(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_account_header_row(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "DELETE FROM bank_account_members WHERE bank_account_id = ?1",
        [id],
    )?;
    conn.execute("DELETE FROM bank_accounts WHERE id = ?1", [id])?;
    Ok(())
}

/// FR-010: saldo = saldo inicial + suma con signo de los movimientos importados posteriores a la
/// fecha de saldo inicial — calculado en cada consulta, nunca persistido.
pub fn get_balance(conn: &Connection, id: i64) -> Result<BankAccountBalanceResponse, DomainError> {
    let row = get_account_header_row(conn, id)?.ok_or(DomainError::NotFound)?;
    let (
        id,
        _bank_id,
        _account_number,
        _alias,
        _currency,
        _is_active,
        initial_balance,
        initial_balance_date,
        _account_type,
        _is_family_account,
    ) = row;

    let movements_sum: f64 = conn.query_row(
        "SELECT COALESCE(SUM(bsr.amount), 0) FROM bank_statement_records bsr \
         INNER JOIN bank_statement_imports bsi ON bsi.id = bsr.bank_statement_import_id \
         WHERE bsi.bank_account_id = ?1 AND bsr.status = 'Imported' \
         AND (?2 IS NULL OR bsr.transaction_date >= ?2)",
        rusqlite::params![id, initial_balance_date],
        |row| row.get(0),
    )?;

    Ok(BankAccountBalanceResponse {
        bank_account_id: id,
        initial_balance,
        initial_balance_date,
        movements_sum,
        current_balance: initial_balance + movements_sum,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn bank_request() -> BankRequest {
        BankRequest {
            name: "BBVA".into(),
            swift_code: Some("BBVAESMM".into()),
            file_helpers_config: None,
            is_active: true,
        }
    }

    #[test]
    fn crea_y_edita_banco() {
        let conn = conn_with_schema();
        let created = create_bank(&conn, bank_request()).unwrap();
        let updated = update_bank(
            &conn,
            created.id,
            BankRequest {
                name: "BBVA SA".into(),
                ..bank_request()
            },
        )
        .unwrap();
        assert_eq!(updated.name, "BBVA SA");
    }

    #[test]
    fn get_bank_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(get_bank(&conn, 999), Err(DomainError::NotFound)));
    }

    #[test]
    fn delete_bank_funciona() {
        let conn = conn_with_schema();
        let created = create_bank(&conn, bank_request()).unwrap();
        delete_bank(&conn, created.id).unwrap();
        assert!(matches!(
            get_bank(&conn, created.id),
            Err(DomainError::NotFound)
        ));
    }

    fn account_request(bank_id: i64, member_ids: Vec<i64>) -> CreateBankAccountRequest {
        CreateBankAccountRequest {
            bank_id,
            account_number: Some("ES00 1234".into()),
            alias: Some("Cuenta corriente".into()),
            currency: Some("EUR".into()),
            is_active: true,
            initial_balance: 1000.0,
            initial_balance_date: Some("2026-01-01".into()),
            member_ids,
            account_type: "Checking".into(),
            is_family_account: false,
        }
    }

    #[test]
    fn crea_cuenta_con_miembros() {
        let conn = conn_with_schema();
        let bank = create_bank(&conn, bank_request()).unwrap();
        let account = create_account(&conn, account_request(bank.id, vec![1, 2])).unwrap();
        assert_eq!(account.member_ids, vec![1, 2]);
    }

    /// specs/039-advanced-bank-reconciliation FR-001: cuentas existentes (creadas antes de esta
    /// spec) quedan "Checking" por defecto; una cuenta nueva puede pedir "CreditCard" desde el
    /// principio.
    #[test]
    fn account_type_por_defecto_checking_y_configurable_a_credit_card_fr001() {
        let conn = conn_with_schema();
        let bank = create_bank(&conn, bank_request()).unwrap();

        let checking = create_account(&conn, account_request(bank.id, vec![1])).unwrap();
        assert_eq!(checking.account_type, "Checking");

        let mut credit_card_request = account_request(bank.id, vec![1]);
        credit_card_request.account_type = "CreditCard".into();
        let credit_card = create_account(&conn, credit_card_request).unwrap();
        assert_eq!(credit_card.account_type, "CreditCard");
    }

    /// Editar una cuenta sin enviar `accountType` NO debe resetearla a "Checking" — bug real que
    /// se habría introducido con un `#[serde(default)]` ingenuo en `UpdateBankAccountRequest`.
    #[test]
    fn update_account_sin_account_type_no_lo_resetea() {
        let conn = conn_with_schema();
        let bank = create_bank(&conn, bank_request()).unwrap();
        let mut request = account_request(bank.id, vec![1]);
        request.account_type = "CreditCard".into();
        let account = create_account(&conn, request).unwrap();

        let updated = update_account(
            &conn,
            account.id,
            UpdateBankAccountRequest {
                account_number: account.account_number.clone(),
                alias: account.alias.clone(),
                currency: account.currency.clone(),
                is_active: true,
                initial_balance: account.initial_balance,
                initial_balance_date: account.initial_balance_date.clone(),
                account_type: None,
                is_family_account: Some(account.is_family_account),
            },
        )
        .unwrap();

        assert_eq!(updated.account_type, "CreditCard");
    }

    #[test]
    fn update_account_members_reemplaza_la_lista() {
        let conn = conn_with_schema();
        let bank = create_bank(&conn, bank_request()).unwrap();
        let account = create_account(&conn, account_request(bank.id, vec![1, 2])).unwrap();
        let updated = update_account_members(
            &conn,
            account.id,
            UpdateBankAccountMembersRequest {
                member_ids: vec![2],
            },
        )
        .unwrap();
        assert_eq!(updated.member_ids, vec![2]);
    }

    #[test]
    fn list_accounts_filtra_por_bank_id() {
        let conn = conn_with_schema();
        let bank1 = create_bank(&conn, bank_request()).unwrap();
        let bank2 = create_bank(
            &conn,
            BankRequest {
                name: "Santander".into(),
                ..bank_request()
            },
        )
        .unwrap();
        create_account(&conn, account_request(bank1.id, vec![])).unwrap();
        create_account(&conn, account_request(bank2.id, vec![])).unwrap();

        let filtered = list_accounts(
            &conn,
            &BankAccountFilter {
                bank_id: Some(bank1.id),
            },
        )
        .unwrap();
        assert_eq!(filtered.len(), 1);
        let all = list_accounts(&conn, &BankAccountFilter::default()).unwrap();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn get_balance_sin_movimientos_es_el_saldo_inicial() {
        let conn = conn_with_schema();
        let bank = create_bank(&conn, bank_request()).unwrap();
        let account = create_account(&conn, account_request(bank.id, vec![1])).unwrap();
        let balance = get_balance(&conn, account.id).unwrap();
        assert_eq!(balance.current_balance, 1000.0);
        assert_eq!(balance.movements_sum, 0.0);
    }

    #[test]
    fn get_balance_suma_movimientos_importados_posteriores_a_la_fecha_inicial_fr010() {
        let conn = conn_with_schema();
        let bank = create_bank(&conn, bank_request()).unwrap();
        let account = create_account(&conn, account_request(bank.id, vec![1])).unwrap();

        conn.execute(
            "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count) \
             VALUES (?1, 'x.csv', '2026-02-01', 'Parsed', 2)",
            [account.id],
        )
        .unwrap();
        let import_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, amount, status) \
             VALUES (?1, '2026-02-05', -50.0, 'Imported'), (?1, '2025-12-01', -999.0, 'Imported')", // anterior a initial_balance_date, no cuenta
            [import_id],
        )
        .unwrap();

        let balance = get_balance(&conn, account.id).unwrap();
        assert_eq!(balance.movements_sum, -50.0);
        assert_eq!(balance.current_balance, 950.0);
    }

    #[test]
    fn get_balance_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_balance(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }
}
