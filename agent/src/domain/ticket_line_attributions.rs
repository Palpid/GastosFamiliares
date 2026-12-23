//! Atribución de líneas de ticket a miembros concretos (`specs/040-family-contributions`, US3):
//! reemplaza de una vez el conjunto de atribuciones de una línea — vacío quita la atribución y
//! la línea vuelve a seguir el reparto general de `expense_splits` (sin cambios).

use crate::domain::tickets::DomainError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AttributionInput {
    #[serde(rename = "memberId")]
    pub member_id: i64,
    /// `None` reparte a partes iguales entre todas las entradas de la petición (FR-013).
    pub proportion: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetAttributionsRequest {
    pub attributions: Vec<AttributionInput>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TicketLineAttributionResponse {
    pub member_id: i64,
    pub proportion: f64,
}

fn ticket_line_exists(conn: &Connection, ticket_line_id: i64) -> Result<bool, DomainError> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM ticket_lines WHERE id = ?1)",
        [ticket_line_id],
        |row| row.get(0),
    )?)
}

/// Reemplaza el conjunto de atribuciones de una línea de una vez (FR-013). Una petición vacía
/// borra todas las atribuciones de la línea (quita la atribución individual).
pub fn set_attributions(
    conn: &Connection,
    ticket_line_id: i64,
    request: SetAttributionsRequest,
) -> Result<Vec<TicketLineAttributionResponse>, DomainError> {
    if !ticket_line_exists(conn, ticket_line_id)? {
        return Err(DomainError::NotFound);
    }

    conn.execute(
        "DELETE FROM ticket_line_attributions WHERE ticket_line_id = ?1",
        [ticket_line_id],
    )?;

    if request.attributions.is_empty() {
        return Ok(Vec::new());
    }

    let equal_share = 1.0 / request.attributions.len() as f64;
    let mut result = Vec::with_capacity(request.attributions.len());
    for attribution in &request.attributions {
        let proportion = attribution.proportion.unwrap_or(equal_share);
        conn.execute(
            "INSERT INTO ticket_line_attributions (ticket_line_id, member_id, proportion) \
             VALUES (?1, ?2, ?3)",
            rusqlite::params![ticket_line_id, attribution.member_id, proportion],
        )?;
        result.push(TicketLineAttributionResponse {
            member_id: attribution.member_id,
            proportion,
        });
    }

    Ok(result)
}

/// API de dominio completa (mismo criterio que el resto del módulo) aunque `rpc::dispatch` no la
/// enruta hoy — pre-existente desde `specs/040-family-contributions`, sin relación con
/// `specs/043`; solo bloqueó CI al activarse por primera vez `clippy -D warnings`.
#[allow(dead_code)]
pub fn get_attributions(
    conn: &Connection,
    ticket_line_id: i64,
) -> Result<Vec<TicketLineAttributionResponse>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT member_id, proportion FROM ticket_line_attributions \
         WHERE ticket_line_id = ?1 ORDER BY member_id",
    )?;
    let rows = stmt.query_map([ticket_line_id], |row| {
        Ok(TicketLineAttributionResponse {
            member_id: row.get(0)?,
            proportion: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (2, 'bea')", [])
            .unwrap();
        conn
    }

    fn seed_ticket_line(conn: &Connection) -> i64 {
        conn.execute(
            "INSERT INTO tickets \
             (id, description, ticket_date, total, registered_by_member_id, \
              processing_status, validation_status, type, entry_method) \
             VALUES (1, 'T', '2026-08-20', 100.0, 1, 'Completed', 'Validated', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines \
             (ticket_id, original_text, quantity, unit_price, line_total, vat_rate) \
             VALUES (1, 'Compra', 1.0, 40.0, 40.0, 0.0)",
            [],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn set_attributions_sin_proporcion_reparte_a_partes_iguales_fr013() {
        let conn = conn_with_schema();
        let line_id = seed_ticket_line(&conn);

        let result = set_attributions(
            &conn,
            line_id,
            SetAttributionsRequest {
                attributions: vec![
                    AttributionInput {
                        member_id: 1,
                        proportion: None,
                    },
                    AttributionInput {
                        member_id: 2,
                        proportion: None,
                    },
                ],
            },
        )
        .unwrap();

        assert_eq!(result.len(), 2);
        assert!(result.iter().all(|a| (a.proportion - 0.5).abs() < 1e-9));
    }

    #[test]
    fn set_attributions_respeta_proporciones_explicitas() {
        let conn = conn_with_schema();
        let line_id = seed_ticket_line(&conn);

        let result = set_attributions(
            &conn,
            line_id,
            SetAttributionsRequest {
                attributions: vec![
                    AttributionInput {
                        member_id: 1,
                        proportion: Some(0.7),
                    },
                    AttributionInput {
                        member_id: 2,
                        proportion: Some(0.3),
                    },
                ],
            },
        )
        .unwrap();

        assert_eq!(result[0].proportion, 0.7);
        assert_eq!(result[1].proportion, 0.3);
    }

    #[test]
    fn set_attributions_vacio_quita_la_atribucion() {
        let conn = conn_with_schema();
        let line_id = seed_ticket_line(&conn);
        set_attributions(
            &conn,
            line_id,
            SetAttributionsRequest {
                attributions: vec![AttributionInput {
                    member_id: 1,
                    proportion: None,
                }],
            },
        )
        .unwrap();

        let result = set_attributions(
            &conn,
            line_id,
            SetAttributionsRequest {
                attributions: vec![],
            },
        )
        .unwrap();

        assert!(result.is_empty());
        assert!(get_attributions(&conn, line_id).unwrap().is_empty());
    }

    #[test]
    fn set_attributions_reemplaza_el_conjunto_anterior() {
        let conn = conn_with_schema();
        let line_id = seed_ticket_line(&conn);
        set_attributions(
            &conn,
            line_id,
            SetAttributionsRequest {
                attributions: vec![AttributionInput {
                    member_id: 1,
                    proportion: Some(1.0),
                }],
            },
        )
        .unwrap();

        set_attributions(
            &conn,
            line_id,
            SetAttributionsRequest {
                attributions: vec![AttributionInput {
                    member_id: 2,
                    proportion: Some(1.0),
                }],
            },
        )
        .unwrap();

        let stored = get_attributions(&conn, line_id).unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].member_id, 2);
    }

    #[test]
    fn set_attributions_linea_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            set_attributions(
                &conn,
                999,
                SetAttributionsRequest {
                    attributions: vec![],
                },
            ),
            Err(DomainError::NotFound)
        ));
    }
}
