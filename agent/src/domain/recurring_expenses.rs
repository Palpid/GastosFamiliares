//! `specs/041-common-report-filters` (US4, FR-015/FR-016/FR-017): detección de gastos
//! recurrentes — vista de solo lectura calculada bajo demanda (research.md Decisión 5), sin tabla
//! propia ni job en segundo plano; se recalcula en cada consulta, mismo espíritu que
//! `domain::reports` (solo lectura, sin estado propio). Ninguna función de este módulo escribe en
//! ningún ticket — "confirmar" o "descartar" una propuesta es, en esta ronda, solo interacción de
//! UI (FR-017).

use crate::domain::reports::parse_iso_date;
use crate::domain::tickets::DomainError;
use rusqlite::Connection;
use serde::Serialize;

/// Clarifications: 3 apariciones consecutivas bastan para proponer un gasto como recurrente.
const MIN_OCCURRENCES: usize = 3;
/// Periodicidades reconocidas: semanal, mensual, anual.
const PERIODICITY_BUCKETS: [i64; 3] = [7, 30, 365];
/// Tolerancia sobre la periodicidad detectada (research.md Decisión 5).
const PERIODICITY_TOLERANCE_DAYS: i64 = 3;
/// Umbral de variación de importe (Edge Cases: factura de luz variable vs. cambio de precio).
const AMOUNT_VARIATION_THRESHOLD: f64 = 0.10;

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RecurringOccurrence {
    pub ticket_id: i64,
    pub date: String,
    pub amount: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
pub enum RecurringStatus {
    Active,
    PriceChanged,
    MissingExpected,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RecurringExpenseProposal {
    /// `provider:<id>` o `article:<nombre>` — de qué se agrupó (research.md Decisión 5, paso 1).
    pub group_key: String,
    pub label: String,
    pub occurrences: Vec<RecurringOccurrence>,
    pub periodicity_days: i64,
    pub variable_amount: bool,
    pub status: RecurringStatus,
}

struct RawOccurrence {
    ticket_id: i64,
    date: time::Date,
    date_str: String,
    amount: f64,
}

fn match_periodicity(days: i64) -> Option<i64> {
    PERIODICITY_BUCKETS
        .into_iter()
        .find(|bucket| (days - bucket).abs() <= PERIODICITY_TOLERANCE_DAYS)
}

/// FR-015: agrupa gastos por `provider_id` (fallback: primer `generic_article` de sus líneas,
/// research.md Decisión 5 paso 1) y propone como recurrente cualquier grupo con una racha final
/// de ≥3 apariciones de periodicidad aproximadamente constante.
pub fn list_proposals(conn: &Connection) -> Result<Vec<RecurringExpenseProposal>, DomainError> {
    let mut groups: std::collections::BTreeMap<String, (String, Vec<RawOccurrence>)> =
        std::collections::BTreeMap::new();

    let mut stmt = conn.prepare(
        "SELECT t.id, t.ticket_date, t.total, t.provider_id, p.name \
         FROM tickets t LEFT JOIN providers p ON p.id = t.provider_id \
         WHERE t.type = 'Gasto' AND t.validation_status = 'Valid' AND t.provider_id IS NOT NULL \
         ORDER BY t.provider_id, t.ticket_date",
    )?;
    let provider_rows: Vec<(i64, String, f64, i64, Option<String>)> = stmt
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (ticket_id, date_str, amount, provider_id, provider_name) in provider_rows {
        let date = parse_iso_date(&date_str)?;
        let key = format!("provider:{provider_id}");
        let label = provider_name.unwrap_or_else(|| format!("Proveedor #{provider_id}"));
        groups
            .entry(key)
            .or_insert_with(|| (label, Vec::new()))
            .1
            .push(RawOccurrence {
                ticket_id,
                date,
                date_str,
                amount,
            });
    }

    let mut stmt = conn.prepare(
        "SELECT t.id, t.ticket_date, t.total, \
                (SELECT tl.generic_article FROM ticket_lines tl \
                  WHERE tl.ticket_id = t.id AND tl.generic_article IS NOT NULL \
                  ORDER BY tl.id LIMIT 1) \
         FROM tickets t \
         WHERE t.type = 'Gasto' AND t.validation_status = 'Valid' AND t.provider_id IS NULL \
         ORDER BY t.ticket_date",
    )?;
    let article_rows: Vec<(i64, String, f64, Option<String>)> = stmt
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    for (ticket_id, date_str, amount, article) in article_rows {
        let Some(article) = article else { continue };
        let date = parse_iso_date(&date_str)?;
        let key = format!("article:{article}");
        groups
            .entry(key)
            .or_insert_with(|| (article.clone(), Vec::new()))
            .1
            .push(RawOccurrence {
                ticket_id,
                date,
                date_str,
                amount,
            });
    }

    let today = time::OffsetDateTime::now_utc().date();
    let mut proposals: Vec<RecurringExpenseProposal> = groups
        .into_iter()
        .filter_map(|(group_key, (label, mut occurrences))| {
            occurrences.sort_by_key(|o| o.date);
            detect_recurring(&group_key, &label, &occurrences, today)
        })
        .collect();
    // La aparición más reciente es la más relevante para el usuario (posible cambio de precio o
    // ausencia recién detectada) — orden estable, sin depender del orden de iteración del mapa.
    proposals.sort_by(|a, b| {
        let a_last = a.occurrences.last().map(|o| o.date.clone());
        let b_last = b.occurrences.last().map(|o| o.date.clone());
        b_last.cmp(&a_last)
    });
    Ok(proposals)
}

fn detect_recurring(
    group_key: &str,
    label: &str,
    occurrences: &[RawOccurrence],
    today: time::Date,
) -> Option<RecurringExpenseProposal> {
    if occurrences.len() < MIN_OCCURRENCES {
        return None;
    }

    // Racha final (la más reciente) con periodicidad aproximadamente constante — recorre hacia
    // atrás desde la última aparición mientras cada intervalo siga cayendo en el mismo bucket.
    let mut bucket: Option<i64> = None;
    let mut run_len = 1usize;
    for idx in (1..occurrences.len()).rev() {
        let days = (occurrences[idx].date - occurrences[idx - 1].date).whole_days();
        match (bucket, match_periodicity(days)) {
            (None, Some(b)) => {
                bucket = Some(b);
                run_len += 1;
            }
            (Some(b), Some(b2)) if b == b2 => run_len += 1,
            _ => break,
        }
    }
    let periodicity_days = bucket?;
    if run_len < MIN_OCCURRENCES {
        return None;
    }
    let run = &occurrences[occurrences.len() - run_len..];

    let amounts: Vec<f64> = run.iter().map(|o| o.amount).collect();
    let last_amount = *amounts.last().expect("run_len >= MIN_OCCURRENCES > 0");
    let historical = &amounts[..amounts.len() - 1];
    let historical_mean = if historical.is_empty() {
        last_amount
    } else {
        historical.iter().sum::<f64>() / historical.len() as f64
    };
    // Edge Cases: un gasto que siempre ha variado bastante (factura de luz) se marca
    // `variable_amount` en vez de "cambio de precio inesperado" en cada aparición.
    let historical_variability = if historical.len() >= 2 && historical_mean != 0.0 {
        let hmax = historical.iter().cloned().fold(f64::MIN, f64::max);
        let hmin = historical.iter().cloned().fold(f64::MAX, f64::min);
        (hmax - hmin) / historical_mean
    } else {
        0.0
    };
    let variable_amount = historical_variability > AMOUNT_VARIATION_THRESHOLD;
    let last_deviation = if historical_mean != 0.0 {
        (last_amount - historical_mean).abs() / historical_mean
    } else {
        0.0
    };

    let last_date = run.last().expect("run no vacío").date;
    let expected_next = last_date + time::Duration::days(periodicity_days);
    // Clarifications: "ausencia = 1 periodo completo sin aparecer tras la fecha esperada" — no
    // basta con haber superado la fecha esperada, tiene que haber pasado un periodo completo más.
    let missing_expected = today > expected_next + time::Duration::days(periodicity_days);

    let status = if missing_expected {
        RecurringStatus::MissingExpected
    } else if !variable_amount && last_deviation > AMOUNT_VARIATION_THRESHOLD {
        RecurringStatus::PriceChanged
    } else {
        RecurringStatus::Active
    };

    Some(RecurringExpenseProposal {
        group_key: group_key.to_string(),
        label: label.to_string(),
        occurrences: run
            .iter()
            .map(|o| RecurringOccurrence {
                ticket_id: o.ticket_id,
                date: o.date_str.clone(),
                amount: o.amount,
            })
            .collect(),
        periodicity_days,
        variable_amount,
        status,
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
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn
    }

    fn seed_gasto(conn: &Connection, date: &str, total: f64, provider_id: Option<i64>) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method, provider_id) \
             VALUES ('T', ?1, ?2, 1, 'Completed', 'Valid', 'Gasto', 'Manual', ?3)",
            rusqlite::params![date, total, provider_id],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    /// specs/041-common-report-filters (US4, FR-015): 3 apariciones mensuales consecutivas del
    /// mismo importe y proveedor se proponen como recurrentes, sin tocar ningún ticket.
    #[test]
    fn tres_apariciones_mensuales_se_proponen_como_recurrentes() {
        let conn = conn_with_schema();
        conn.execute("INSERT INTO providers (id, name) VALUES (1, 'Netflix')", [])
            .unwrap();
        // Fechas relativas a "hoy" (no fijas) — la última aparición tiene que seguir pareciendo
        // reciente sea cuando sea que corra este test (mismo patrón que
        // `ausencia_de_mas_de_un_periodo_completo_se_marca_missing_expected`, más abajo).
        let today = time::OffsetDateTime::now_utc().date();
        let d = |offset: i64| {
            let date = today - time::Duration::days(offset);
            format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                date.month() as u8,
                date.day()
            )
        };
        seed_gasto(&conn, &d(60), 12.99, Some(1));
        seed_gasto(&conn, &d(30), 12.99, Some(1));
        seed_gasto(&conn, &d(0), 12.99, Some(1));

        let proposals = list_proposals(&conn).unwrap();
        assert_eq!(proposals.len(), 1);
        let p = &proposals[0];
        assert_eq!(p.group_key, "provider:1");
        assert_eq!(p.label, "Netflix");
        assert_eq!(p.periodicity_days, 30);
        assert_eq!(p.occurrences.len(), 3);
        assert!(!p.variable_amount);
        assert_eq!(p.status, RecurringStatus::Active);
    }

    #[test]
    fn dos_apariciones_no_bastan() {
        let conn = conn_with_schema();
        conn.execute("INSERT INTO providers (id, name) VALUES (1, 'Netflix')", [])
            .unwrap();
        seed_gasto(&conn, "2026-07-05", 12.99, Some(1));
        seed_gasto(&conn, "2026-08-05", 12.99, Some(1));

        assert!(list_proposals(&conn).unwrap().is_empty());
    }

    /// FR-016: la última aparición se desvía del histórico estable → `PriceChanged`.
    #[test]
    fn cambio_de_precio_en_la_ultima_aparicion_se_marca_price_changed() {
        let conn = conn_with_schema();
        conn.execute("INSERT INTO providers (id, name) VALUES (1, 'Netflix')", [])
            .unwrap();
        // Fechas relativas a "hoy" — ver nota en `tres_apariciones_mensuales_se_proponen_como_recurrentes`.
        let today = time::OffsetDateTime::now_utc().date();
        let d = |offset: i64| {
            let date = today - time::Duration::days(offset);
            format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                date.month() as u8,
                date.day()
            )
        };
        seed_gasto(&conn, &d(60), 12.99, Some(1));
        seed_gasto(&conn, &d(30), 12.99, Some(1));
        seed_gasto(&conn, &d(0), 15.99, Some(1));

        let proposals = list_proposals(&conn).unwrap();
        assert_eq!(proposals[0].status, RecurringStatus::PriceChanged);
        assert!(!proposals[0].variable_amount);
    }

    /// Edge Cases: un gasto que siempre ha variado bastante (factura de luz) no debe marcarse
    /// como "cambio de precio inesperado" en cada aparición, sino como importe variable.
    #[test]
    fn importe_historicamente_variable_no_es_cambio_de_precio() {
        let conn = conn_with_schema();
        conn.execute("INSERT INTO providers (id, name) VALUES (1, 'Luz')", [])
            .unwrap();
        // Fechas relativas a "hoy" — ver nota en `tres_apariciones_mensuales_se_proponen_como_recurrentes`.
        let today = time::OffsetDateTime::now_utc().date();
        let d = |offset: i64| {
            let date = today - time::Duration::days(offset);
            format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                date.month() as u8,
                date.day()
            )
        };
        seed_gasto(&conn, &d(90), 40.0, Some(1));
        seed_gasto(&conn, &d(60), 90.0, Some(1));
        seed_gasto(&conn, &d(30), 45.0, Some(1));
        seed_gasto(&conn, &d(0), 95.0, Some(1));

        let proposals = list_proposals(&conn).unwrap();
        assert_eq!(proposals.len(), 1);
        assert!(proposals[0].variable_amount);
        assert_eq!(proposals[0].status, RecurringStatus::Active);
    }

    /// FR-016/Clarifications: ausencia = 1 periodo completo sin aparecer tras la fecha esperada.
    #[test]
    fn ausencia_de_mas_de_un_periodo_completo_se_marca_missing_expected() {
        let conn = conn_with_schema();
        conn.execute("INSERT INTO providers (id, name) VALUES (1, 'Netflix')", [])
            .unwrap();
        // Semanal, la última hace más de 2 periodos (14+ días) respecto a "hoy" (fecha real).
        let today = time::OffsetDateTime::now_utc().date();
        let d = |offset: i64| {
            let date = today - time::Duration::days(offset);
            format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                date.month() as u8,
                date.day()
            )
        };
        seed_gasto(&conn, &d(35), 9.99, Some(1));
        seed_gasto(&conn, &d(28), 9.99, Some(1));
        seed_gasto(&conn, &d(21), 9.99, Some(1)); // última: hace 21 días, periodo semanal

        let proposals = list_proposals(&conn).unwrap();
        assert_eq!(proposals[0].periodicity_days, 7);
        assert_eq!(proposals[0].status, RecurringStatus::MissingExpected);
    }

    /// research.md Decisión 5, paso 1 (fallback): sin proveedor, agrupa por el artículo genérico
    /// de la primera línea del ticket.
    #[test]
    fn sin_proveedor_agrupa_por_articulo_generico() {
        let conn = conn_with_schema();
        for date in ["2026-06-10", "2026-07-10", "2026-08-10"] {
            let ticket_id = seed_gasto(&conn, date, 20.0, None);
            conn.execute(
                "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
                 VALUES (?1, 'gimnasio', 'Cuota Gimnasio', 1, 20.0, 20.0, 0.0)",
                [ticket_id],
            )
            .unwrap();
        }

        let proposals = list_proposals(&conn).unwrap();
        assert_eq!(proposals.len(), 1);
        assert_eq!(proposals[0].group_key, "article:Cuota Gimnasio");
        assert_eq!(proposals[0].label, "Cuota Gimnasio");
    }

    /// FR-017: la consulta es de solo lectura — no cambia ningún dato del ticket.
    #[test]
    fn no_modifica_ningun_ticket() {
        let conn = conn_with_schema();
        conn.execute("INSERT INTO providers (id, name) VALUES (1, 'Netflix')", [])
            .unwrap();
        seed_gasto(&conn, "2026-06-05", 12.99, Some(1));
        seed_gasto(&conn, "2026-07-05", 12.99, Some(1));
        seed_gasto(&conn, "2026-08-05", 12.99, Some(1));

        let before: String = conn
            .query_row("SELECT validation_status FROM tickets LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        list_proposals(&conn).unwrap();
        let after: String = conn
            .query_row("SELECT validation_status FROM tickets LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(before, after);
    }
}
