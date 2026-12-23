//! Aportaciones familiares (`specs/040-family-contributions`): registro de qué cuenta como
//! aportación de un miembro al fondo común (transferencia, pago directo desde cuenta personal, o
//! reintegro).

use crate::domain::banks;
use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateContributionRequest {
    pub member_id: i64,
    pub amount: f64,
    pub contribution_date: String,
    pub source_type: String,
    pub source_ref_type: Option<String>,
    pub source_ref_id: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FamilyContributionResponse {
    pub id: i64,
    pub member_id: i64,
    pub amount: f64,
    pub contribution_date: String,
    pub source_type: String,
    pub source_ref_type: Option<String>,
    pub source_ref_id: Option<i64>,
    pub status: String,
    pub created_at: String,
}

fn from_row(row: &Row) -> rusqlite::Result<FamilyContributionResponse> {
    Ok(FamilyContributionResponse {
        id: row.get(0)?,
        member_id: row.get(1)?,
        amount: row.get(2)?,
        contribution_date: row.get(3)?,
        source_type: row.get(4)?,
        source_ref_type: row.get(5)?,
        source_ref_id: row.get(6)?,
        status: row.get(7)?,
        created_at: row.get(8)?,
    })
}

const SELECT_COLUMNS: &str = "id, member_id, amount, contribution_date, source_type, \
     source_ref_type, source_ref_id, status, created_at";

/// FR-007/FR-018: `Transfer` y `Reintegro` nacen `Confirmed`; `DirectPayment` nace `Proposed`
/// (T008 la crea así automáticamente, pero también puede registrarse a mano con este mismo
/// `source_type` si el llamador decide proponerla explícitamente).
pub fn create(
    conn: &rusqlite::Connection,
    request: CreateContributionRequest,
) -> Result<FamilyContributionResponse, DomainError> {
    let member_exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM members WHERE id = ?1)",
        [request.member_id],
        |row| row.get(0),
    )?;
    if !member_exists {
        return Err(DomainError::NotFound);
    }

    let status = if request.source_type == "DirectPayment" {
        "Proposed"
    } else {
        "Confirmed"
    };

    conn.execute(
        "INSERT INTO family_contributions \
         (member_id, amount, contribution_date, source_type, source_ref_type, source_ref_id, status) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            request.member_id,
            request.amount,
            request.contribution_date,
            request.source_type,
            request.source_ref_type,
            request.source_ref_id,
            status,
        ],
    )?;
    let id = conn.last_insert_rowid();
    get(conn, id)
}

pub fn get(
    conn: &rusqlite::Connection,
    id: i64,
) -> Result<FamilyContributionResponse, DomainError> {
    conn.query_row(
        &format!("SELECT {SELECT_COLUMNS} FROM family_contributions WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or(DomainError::NotFound)
}

/// API de dominio completa (mismo criterio que `get`/`list_proposed`) aunque `rpc::dispatch` no la
/// enruta hoy — el contrato de `specs/040-family-contributions` solo pedía `/proposed`, no un
/// listado completo. CI trata cualquier warning de clippy como error (`-D warnings`); esto ya
/// estaba sin usar antes de `specs/043` (confirmado con `git blame`), solo bloqueó el build al
/// activarse por primera vez ese flag estricto.
#[allow(dead_code)]
pub fn list(conn: &rusqlite::Connection) -> Result<Vec<FamilyContributionResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {SELECT_COLUMNS} FROM family_contributions ORDER BY id"
    ))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Solo las propuestas pendientes (`status = 'Proposed'`) — contrato `GET
/// /api/family-contributions/proposed`.
pub fn list_proposed(
    conn: &rusqlite::Connection,
) -> Result<Vec<FamilyContributionResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {SELECT_COLUMNS} FROM family_contributions WHERE status = 'Proposed' ORDER BY id"
    ))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Proposed → Confirmed. `409` si ya estaba confirmada (contrato `rpc-operations.md`).
pub fn confirm(
    conn: &rusqlite::Connection,
    id: i64,
) -> Result<FamilyContributionResponse, DomainError> {
    let current = get(conn, id)?;
    if current.status == "Confirmed" {
        return Err(DomainError::Conflict(
            "La aportación ya estaba confirmada".to_string(),
        ));
    }
    conn.execute(
        "UPDATE family_contributions SET status = 'Confirmed' WHERE id = ?1",
        [id],
    )?;
    get(conn, id)
}

/// Descarta una propuesta o borra una aportación registrada manualmente.
pub fn delete(conn: &rusqlite::Connection, id: i64) -> Result<(), DomainError> {
    let deleted = conn.execute("DELETE FROM family_contributions WHERE id = ?1", [id])?;
    if deleted == 0 {
        return Err(DomainError::NotFound);
    }
    Ok(())
}

/// FR-008: al confirmar un ticket de gasto pagado desde una cuenta personal (no marcada
/// `is_family_account`, un único miembro asociado), propone automáticamente una aportación
/// `DirectPayment` — nunca `Confirmed` directamente, siempre requiere el `/confirm` explícito
/// del usuario (T009). No hace nada si la cuenta no existe (p. ej. `set_payment_account` no
/// valida el id — modo B de `specs/039` FR-003, cargo agregado sin cuenta real todavía), es
/// familiar, está compartida por varios miembros, o si ya existe una propuesta para este ticket
/// (llamador idempotente: `bank_import::confirm_one` y `tickets::set_payment_account` pueden
/// invocarla sobre el mismo ticket más de una vez).
pub fn propose_direct_payment_for_personal_account(
    conn: &Connection,
    ticket_id: i64,
    account_id: i64,
) -> Result<(), DomainError> {
    let account = match banks::get_account(conn, account_id) {
        Ok(account) => account,
        Err(DomainError::NotFound) => return Ok(()),
        Err(e) => return Err(e),
    };
    if account.is_family_account || account.member_ids.len() != 1 {
        return Ok(());
    }
    let member_id = account.member_ids[0];

    let (total, ticket_date, ticket_type): (f64, String, String) = conn.query_row(
        "SELECT total, ticket_date, type FROM tickets WHERE id = ?1",
        [ticket_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    if ticket_type != "Gasto" {
        return Ok(());
    }

    let already_proposed: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM family_contributions \
         WHERE source_ref_type = 'Ticket' AND source_ref_id = ?1)",
        [ticket_id],
        |row| row.get(0),
    )?;
    if already_proposed {
        return Ok(());
    }

    create(
        conn,
        CreateContributionRequest {
            member_id,
            amount: total,
            contribution_date: ticket_date,
            source_type: "DirectPayment".into(),
            source_ref_type: Some("Ticket".into()),
            source_ref_id: Some(ticket_id),
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;
    use rusqlite::Connection;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();
        conn
    }

    fn transfer_request(member_id: i64) -> CreateContributionRequest {
        CreateContributionRequest {
            member_id,
            amount: 300.0,
            contribution_date: "2026-08-20".into(),
            source_type: "Transfer".into(),
            source_ref_type: None,
            source_ref_id: None,
        }
    }

    #[test]
    fn create_transfer_nace_confirmed() {
        let conn = conn_with_schema();
        let response = create(&conn, transfer_request(1)).unwrap();
        assert_eq!(response.status, "Confirmed");
        assert_eq!(response.amount, 300.0);
    }

    #[test]
    fn create_reintegro_nace_confirmed_y_admite_importe_negativo_fr018() {
        let conn = conn_with_schema();
        let mut request = transfer_request(1);
        request.source_type = "Reintegro".into();
        request.amount = -50.0;
        let response = create(&conn, request).unwrap();
        assert_eq!(response.status, "Confirmed");
        assert_eq!(response.amount, -50.0);
    }

    #[test]
    fn create_direct_payment_nace_proposed_fr008() {
        let conn = conn_with_schema();
        let mut request = transfer_request(1);
        request.source_type = "DirectPayment".into();
        let response = create(&conn, request).unwrap();
        assert_eq!(response.status, "Proposed");
    }

    #[test]
    fn create_member_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            create(&conn, transfer_request(999)),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn list_proposed_solo_devuelve_las_propuestas() {
        let conn = conn_with_schema();
        let mut proposed_request = transfer_request(1);
        proposed_request.source_type = "DirectPayment".into();
        create(&conn, proposed_request).unwrap();
        create(&conn, transfer_request(1)).unwrap();

        let proposed = list_proposed(&conn).unwrap();
        assert_eq!(proposed.len(), 1);
        assert_eq!(proposed[0].status, "Proposed");
    }

    #[test]
    fn confirm_pasa_de_proposed_a_confirmed() {
        let conn = conn_with_schema();
        let mut request = transfer_request(1);
        request.source_type = "DirectPayment".into();
        let created = create(&conn, request).unwrap();

        let confirmed = confirm(&conn, created.id).unwrap();
        assert_eq!(confirmed.status, "Confirmed");
    }

    #[test]
    fn confirm_ya_confirmada_devuelve_conflict() {
        let conn = conn_with_schema();
        let created = create(&conn, transfer_request(1)).unwrap();
        assert!(matches!(
            confirm(&conn, created.id),
            Err(DomainError::Conflict(_))
        ));
    }

    #[test]
    fn confirm_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(confirm(&conn, 999), Err(DomainError::NotFound)));
    }

    #[test]
    fn delete_borra_la_aportacion() {
        let conn = conn_with_schema();
        let created = create(&conn, transfer_request(1)).unwrap();
        delete(&conn, created.id).unwrap();
        assert!(matches!(get(&conn, created.id), Err(DomainError::NotFound)));
    }

    #[test]
    fn delete_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(delete(&conn, 999), Err(DomainError::NotFound)));
    }
}
