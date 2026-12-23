//! Dashboard analítico (`specs/025-agent-dashboard`) — agregación de solo lectura sobre tablas ya
//! existentes (tickets, líneas, repartos, catálogo, proveedores, miembros). Mismo modelo de
//! negocio que `DashboardUseCases`/`DashboardRepository` del backend .NET.

use crate::domain::tickets::DomainError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use time::{Date, Duration};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardQuery {
    pub from_date: String,
    pub to_date: String,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CategoryBreakdownItem {
    pub category_id: i64,
    pub category_name: String,
    pub amount: f64,
    pub percentage: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MemberSplitItem {
    pub member_id: i64,
    pub member_name: String,
    pub contribution: f64,
    pub expense: f64,
    pub balance: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TopProductItem {
    pub product_name: String,
    pub total_amount: f64,
    pub quantity: i64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TemporalEvolutionItem {
    pub date: String,
    pub amount: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProviderBreakdownItem {
    pub provider_id: i64,
    pub provider_name: String,
    pub amount: f64,
    pub percentage: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummaryResponse {
    pub total_spent: f64,
    pub previous_period_total: Option<f64>,
    pub change_percentage: Option<f64>,
    pub pending_count: i64,
    pub valid_count: i64,
    pub total_count: i64,
    pub duplicate_count: i64,
    pub category_breakdown: Vec<CategoryBreakdownItem>,
    pub member_splits: Vec<MemberSplitItem>,
    pub top_products: Vec<TopProductItem>,
    pub temporal_evolution: Vec<TemporalEvolutionItem>,
    pub provider_breakdown: Vec<ProviderBreakdownItem>,
}

fn get_total_spent(conn: &Connection, from: &str, to: &str) -> Result<f64, DomainError> {
    conn.query_row(
        "SELECT COALESCE(SUM(total), 0) FROM tickets WHERE validation_status = 'Valid' AND ticket_date >= ?1 AND ticket_date <= ?2",
        rusqlite::params![from, to],
        |r| r.get(0),
    )
    .map_err(DomainError::from)
}

fn get_pending_count(conn: &Connection, from: &str, to: &str) -> Result<i64, DomainError> {
    conn.query_row(
        "SELECT COUNT(*) FROM tickets WHERE validation_status = 'Pending' AND ticket_date >= ?1 AND ticket_date <= ?2",
        rusqlite::params![from, to],
        |r| r.get(0),
    )
    .map_err(DomainError::from)
}

fn get_valid_count(conn: &Connection, from: &str, to: &str) -> Result<i64, DomainError> {
    conn.query_row(
        "SELECT COUNT(*) FROM tickets WHERE validation_status = 'Valid' AND ticket_date BETWEEN ?1 AND ?2",
        rusqlite::params![from, to],
        |r| r.get(0),
    )
    .map_err(DomainError::from)
}

fn get_total_count(conn: &Connection, from: &str, to: &str) -> Result<i64, DomainError> {
    conn.query_row(
        "SELECT COUNT(*) FROM tickets WHERE ticket_date BETWEEN ?1 AND ?2",
        rusqlite::params![from, to],
        |r| r.get(0),
    )
    .map_err(DomainError::from)
}

/// specs/057: un ticket es "posible duplicado" cuando otro ticket del mismo periodo comparte
/// proveedor + fecha + importe total. Solo cuentan tickets con `provider_id` asignado — sin
/// proveedor no hay base de comparación fiable. Cuenta tickets, no grupos (cada fila duplicada
/// es revisable individualmente).
fn get_duplicate_count(conn: &Connection, from: &str, to: &str) -> Result<i64, DomainError> {
    conn.query_row(
        "SELECT COUNT(*) FROM tickets t1 \
         WHERE t1.provider_id IS NOT NULL AND t1.ticket_date >= ?1 AND t1.ticket_date <= ?2 \
         AND EXISTS ( \
           SELECT 1 FROM tickets t2 \
           WHERE t2.id != t1.id AND t2.provider_id = t1.provider_id \
           AND t2.ticket_date = t1.ticket_date AND t2.total = t1.total \
           AND t2.ticket_date >= ?1 AND t2.ticket_date <= ?2 \
         )",
        rusqlite::params![from, to],
        |r| r.get(0),
    )
    .map_err(DomainError::from)
}

/// Periodo anterior de igual longitud (research.md R2) — `None` si las fechas no son parseables
/// (defensivo; en la práctica siempre llegan validadas desde `get_summary`).
fn get_previous_period_total(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<Option<f64>, DomainError> {
    let from_date = parse_iso_date(from)?;
    let to_date = parse_iso_date(to)?;
    let days = (to_date - from_date).whole_days() + 1;
    let prev_to = from_date - Duration::days(1);
    let prev_from = prev_to - Duration::days(days - 1);

    let total: Option<f64> = conn.query_row(
        "SELECT SUM(total) FROM tickets WHERE validation_status IN ('Pending', 'Valid') AND ticket_date >= ?1 AND ticket_date <= ?2",
        rusqlite::params![format_iso_date(prev_from), format_iso_date(prev_to)],
        |r| r.get(0),
    )?;
    Ok(total)
}

fn parse_iso_date(s: &str) -> Result<Date, DomainError> {
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 {
        return Err(DomainError::Validation(format!(
            "Fecha con formato inválido: {s}"
        )));
    }
    let year: i32 = parts[0]
        .parse()
        .map_err(|_| DomainError::Validation(format!("Fecha inválida: {s}")))?;
    let month: u8 = parts[1]
        .parse()
        .map_err(|_| DomainError::Validation(format!("Fecha inválida: {s}")))?;
    let day: u8 = parts[2]
        .parse()
        .map_err(|_| DomainError::Validation(format!("Fecha inválida: {s}")))?;
    let month = time::Month::try_from(month).map_err(|e| DomainError::Internal(e.to_string()))?;
    Date::from_calendar_date(year, month, day).map_err(|e| DomainError::Internal(e.to_string()))
}

fn format_iso_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        date.month() as u8,
        date.day()
    )
}

fn get_category_breakdown(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<Vec<(i64, String, f64)>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, COALESCE(SUM(tl.line_total), 0) AS total \
         FROM ticket_lines tl \
         JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status IN ('Pending', 'Valid') \
         JOIN generic_articles ga ON ga.name = tl.generic_article \
         JOIN categories c ON c.id = ga.category_id \
         WHERE t.ticket_date >= ?1 AND t.ticket_date <= ?2 \
         GROUP BY c.id, c.name ORDER BY total DESC",
    )?;
    let rows = stmt.query_map(rusqlite::params![from, to], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

fn get_member_splits(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<Vec<(i64, String, f64, f64)>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT m.id, m.name, \
                COALESCE((SELECT SUM(es.amount) FROM expense_splits es JOIN tickets t ON t.id = es.ticket_id \
                           WHERE es.member_id = m.id AND t.validation_status IN ('Pending', 'Valid') \
                           AND t.ticket_date >= ?1 AND t.ticket_date <= ?2), 0) AS expense, \
                COALESCE((SELECT SUM(cs.amount) FROM contribution_splits cs JOIN tickets t ON t.id = cs.ticket_id \
                           WHERE cs.member_id = m.id AND t.validation_status IN ('Pending', 'Valid') \
                           AND t.ticket_date >= ?1 AND t.ticket_date <= ?2), 0) AS contribution \
         FROM members m",
    )?;
    let rows = stmt.query_map(rusqlite::params![from, to], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

fn get_top_products(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<Vec<(String, f64, i64)>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT tl.generic_article, SUM(tl.line_total), CAST(SUM(tl.quantity) AS INTEGER) \
         FROM ticket_lines tl \
         JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status IN ('Pending', 'Valid') \
         WHERE t.ticket_date >= ?1 AND t.ticket_date <= ?2 AND tl.generic_article IS NOT NULL \
         GROUP BY tl.generic_article ORDER BY SUM(tl.line_total) DESC LIMIT 10",
    )?;
    let rows = stmt.query_map(rusqlite::params![from, to], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

fn get_temporal_evolution(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<Vec<(String, f64)>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT substr(ticket_date, 1, 7) AS period, SUM(total) \
         FROM tickets WHERE validation_status IN ('Pending', 'Valid') AND ticket_date >= ?1 AND ticket_date <= ?2 \
         GROUP BY period ORDER BY period",
    )?;
    let rows = stmt.query_map(rusqlite::params![from, to], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

fn get_provider_breakdown(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<Vec<(i64, String, f64)>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, SUM(t.total) \
         FROM tickets t JOIN providers p ON p.id = t.provider_id \
         WHERE t.validation_status IN ('Pending', 'Valid') AND t.ticket_date >= ?1 AND t.ticket_date <= ?2 \
         GROUP BY p.id, p.name ORDER BY SUM(t.total) DESC LIMIT 10",
    )?;
    let rows = stmt.query_map(rusqlite::params![from, to], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

/// FR-001: agrega todo en una sola respuesta. FR-002: `changePercentage` solo si hay total
/// anterior != 0. SC-001: un periodo sin datos es un resumen vacío válido, nunca un error.
pub fn get_summary(
    conn: &Connection,
    query: &DashboardQuery,
) -> Result<DashboardSummaryResponse, DomainError> {
    let from = &query.from_date;
    let to = &query.to_date;

    let total_spent = get_total_spent(conn, from, to)?;
    let pending_count = get_pending_count(conn, from, to)?;
    let valid_count = get_valid_count(conn, from, to)?;
    let total_count = get_total_count(conn, from, to)?;
    let duplicate_count = get_duplicate_count(conn, from, to)?;
    let previous_period_total = get_previous_period_total(conn, from, to)?;

    let change_percentage = match previous_period_total {
        Some(prev) if prev != 0.0 => {
            Some((((total_spent - prev) / prev * 100.0) * 100.0).round() / 100.0)
        }
        _ => None,
    };

    let category_breakdown = get_category_breakdown(conn, from, to)?
        .into_iter()
        .map(
            |(category_id, category_name, amount)| CategoryBreakdownItem {
                category_id,
                category_name,
                amount,
                percentage: if total_spent > 0.0 {
                    ((amount / total_spent * 100.0) * 100.0).round() / 100.0
                } else {
                    0.0
                },
            },
        )
        .collect();

    let member_splits = get_member_splits(conn, from, to)?
        .into_iter()
        .map(
            |(member_id, member_name, expense, contribution)| MemberSplitItem {
                member_id,
                member_name,
                contribution,
                expense,
                balance: contribution - expense,
            },
        )
        .collect();

    let top_products = get_top_products(conn, from, to)?
        .into_iter()
        .map(|(product_name, total_amount, quantity)| TopProductItem {
            product_name,
            total_amount,
            quantity,
        })
        .collect();

    let temporal_evolution = get_temporal_evolution(conn, from, to)?
        .into_iter()
        .map(|(date, amount)| TemporalEvolutionItem { date, amount })
        .collect();

    let provider_breakdown = get_provider_breakdown(conn, from, to)?
        .into_iter()
        .map(
            |(provider_id, provider_name, amount)| ProviderBreakdownItem {
                provider_id,
                provider_name,
                amount,
                percentage: if total_spent > 0.0 {
                    ((amount / total_spent * 100.0) * 100.0).round() / 100.0
                } else {
                    0.0
                },
            },
        )
        .collect();

    Ok(DashboardSummaryResponse {
        total_spent,
        previous_period_total,
        change_percentage,
        pending_count,
        valid_count,
        total_count,
        duplicate_count,
        category_breakdown,
        member_splits,
        top_products,
        temporal_evolution,
        provider_breakdown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username, name) VALUES (1, 'ana', 'Ana'), (2, 'bruno', 'Bruno')", []).unwrap();
        conn
    }

    fn seed_ticket(conn: &Connection, date: &str, total: f64, status: &str) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('T', ?1, ?2, 1, 'Completed', ?3, 'Gasto', 'Manual')",
            rusqlite::params![date, total, status],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn seed_provider(conn: &Connection, id: i64, name: &str) -> i64 {
        conn.execute(
            "INSERT INTO providers (id, name, is_active) VALUES (?1, ?2, 1)",
            rusqlite::params![id, name],
        )
        .unwrap();
        id
    }

    /// specs/057: variante de `seed_ticket` que permite fijar `provider_id` — necesaria para los
    /// tests de `get_duplicate_count` (duplicado = mismo proveedor+fecha+importe).
    fn seed_ticket_with_provider(
        conn: &Connection,
        date: &str,
        total: f64,
        status: &str,
        provider_id: i64,
    ) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method, provider_id) \
             VALUES ('T', ?1, ?2, 1, 'Completed', ?3, 'Gasto', 'Manual', ?4)",
            rusqlite::params![date, total, status, provider_id],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn resumen_vacio_sin_datos_es_valido_sc001() {
        let conn = conn_with_schema();
        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-01-01".into(),
                to_date: "2026-01-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.total_spent, 0.0);
        assert!(summary.category_breakdown.is_empty());
        assert_eq!(summary.change_percentage, None);
    }

    #[test]
    fn total_spent_solo_cuenta_tickets_validos() {
        let conn = conn_with_schema();
        seed_ticket(&conn, "2026-08-10", 100.0, "Valid");
        seed_ticket(&conn, "2026-08-11", 50.0, "Pending");

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.total_spent, 100.0);
        assert_eq!(summary.pending_count, 1);
    }

    #[test]
    fn change_percentage_null_si_periodo_anterior_es_cero_o_no_existe_fr002() {
        let conn = conn_with_schema();
        seed_ticket(&conn, "2026-08-10", 100.0, "Valid");
        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.change_percentage, None); // sin datos en julio
    }

    #[test]
    fn change_percentage_se_calcula_con_periodo_anterior_valido_fr002() {
        let conn = conn_with_schema();
        seed_ticket(&conn, "2026-07-15", 100.0, "Valid"); // periodo anterior (mismo nº de días)
        seed_ticket(&conn, "2026-08-15", 150.0, "Valid");
        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.previous_period_total, Some(100.0));
        assert_eq!(summary.change_percentage, Some(50.0));
    }

    #[test]
    fn member_splits_balance_es_aportacion_menos_gasto_fr003() {
        let conn = conn_with_schema();
        let ticket_id = seed_ticket(&conn, "2026-08-10", 100.0, "Valid");
        conn.execute("INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) VALUES (?1, 1, 100, 100)", [ticket_id]).unwrap();
        conn.execute("INSERT INTO contribution_splits (ticket_id, member_id, percentage, amount) VALUES (?1, 1, 100, 100)", [ticket_id]).unwrap();

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        let ana = summary
            .member_splits
            .iter()
            .find(|m| m.member_id == 1)
            .unwrap();
        assert_eq!(ana.expense, 100.0);
        assert_eq!(ana.contribution, 100.0);
        assert_eq!(ana.balance, 0.0);

        let bruno = summary
            .member_splits
            .iter()
            .find(|m| m.member_id == 2)
            .unwrap();
        assert_eq!(bruno.balance, 0.0); // sin movimientos, aparece igualmente (LEFT JOIN)
    }

    #[test]
    fn category_breakdown_agrega_por_categoria_de_articulo_generico() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO categories (id, name) VALUES (1, 'Alimentación')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name, category_id) VALUES (1, 'Leche', 1)",
            [],
        )
        .unwrap();
        let ticket_id = seed_ticket(&conn, "2026-08-10", 10.0, "Valid");
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 1, 10.0, 10.0, 0.1)",
            [ticket_id],
        )
        .unwrap();

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.category_breakdown.len(), 1);
        assert_eq!(summary.category_breakdown[0].category_name, "Alimentación");
        assert_eq!(summary.category_breakdown[0].percentage, 100.0);
    }

    #[test]
    fn top_products_y_provider_breakdown_y_temporal_evolution() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO providers (id, name, is_active) VALUES (1, 'Mercadona', 1)",
            [],
        )
        .unwrap();
        let ticket_id = seed_ticket(&conn, "2026-08-10", 20.0, "Valid");
        conn.execute(
            "UPDATE tickets SET provider_id = 1 WHERE id = ?1",
            [ticket_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'x', 'Pan', 2, 10.0, 20.0, 0.1)",
            [ticket_id],
        )
        .unwrap();

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.top_products[0].product_name, "Pan");
        assert_eq!(summary.top_products[0].quantity, 2);
        assert_eq!(summary.provider_breakdown[0].provider_name, "Mercadona");
        assert_eq!(summary.temporal_evolution[0].date, "2026-08");
    }

    #[test]
    fn valid_count_y_total_count_con_mezcla_de_estados() {
        let conn = conn_with_schema();
        seed_ticket(&conn, "2026-08-10", 100.0, "Valid");
        seed_ticket(&conn, "2026-08-11", 50.0, "Pending");
        seed_ticket(&conn, "2026-08-12", 30.0, "Invalid");

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.valid_count, 1);
        assert_eq!(summary.total_count, 3);
    }

    #[test]
    fn duplicate_count_dos_tickets_mismo_proveedor_fecha_e_importe() {
        let conn = conn_with_schema();
        seed_provider(&conn, 1, "Mercadona");
        seed_ticket_with_provider(&conn, "2026-08-10", 42.5, "Pending", 1);
        seed_ticket_with_provider(&conn, "2026-08-10", 42.5, "Pending", 1);

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.duplicate_count, 2);
    }

    #[test]
    fn duplicate_count_mismo_proveedor_y_fecha_pero_importe_distinto_no_cuenta() {
        let conn = conn_with_schema();
        seed_provider(&conn, 1, "Mercadona");
        seed_ticket_with_provider(&conn, "2026-08-10", 42.5, "Pending", 1);
        seed_ticket_with_provider(&conn, "2026-08-10", 30.0, "Pending", 1);

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.duplicate_count, 0);
    }

    #[test]
    fn duplicate_count_sin_provider_id_nunca_cuenta_aunque_coincida_fecha_e_importe() {
        let conn = conn_with_schema();
        // Sin provider_id — misma fecha e importe, pero no hay base de comparación fiable.
        seed_ticket(&conn, "2026-08-10", 42.5, "Pending");
        seed_ticket(&conn, "2026-08-10", 42.5, "Pending");

        let summary = get_summary(
            &conn,
            &DashboardQuery {
                from_date: "2026-08-01".into(),
                to_date: "2026-08-31".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.duplicate_count, 0);
    }
}
