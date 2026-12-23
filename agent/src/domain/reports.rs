//! Informes y exportación CSV (`specs/026-agent-reports`) — 5 tipos de informe de solo lectura,
//! reutilizando el mismo patrón de agregación que `domain::dashboard`. Mismo modelo de negocio
//! que `ReportUseCases`/`ReportRepository` del backend .NET.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `specs/041-common-report-filters` (US1, FR-001): filtro común a cualquier informe — un campo
/// no aplicable al informe solicitado se ignora sin error (FR-005), cada función de informe solo
/// usa los campos que le corresponden.
#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReportFilter {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    /// Renombrado de `article_id` (specs/026) — `#[serde(alias)]` conserva compatibilidad con
    /// cualquier cliente que todavía envíe `articleId` con ese nombre original de campo (el
    /// nombre JSON de la propia clave no cambia, solo el nombre Rust interno).
    #[serde(alias = "articleId")]
    pub generic_article_id: Option<i64>,
    pub group_by: Option<String>,
    pub movement_type: Option<String>,
    pub payer_member_id: Option<i64>,
    pub income_recipient_member_id: Option<i64>,
    pub expense_beneficiary_member_id: Option<i64>,
    pub category_id: Option<i64>,
    pub product_text: Option<String>,
    pub provider_id: Option<i64>,
    pub location_id: Option<i64>,
    pub establishment_type: Option<String>,
    pub account_id: Option<i64>,
    pub origin: Option<String>,
    pub validation_status: Option<String>,
    pub reconciliation_status: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ChartDataPoint {
    pub label: String,
    pub value: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ChartSeries {
    pub name: String,
    pub points: Vec<ChartDataPoint>,
}

/// Fila de tabla como pares ordenados (research.md R1) — preserva el orden de columnas para que
/// la exportación CSV use la misma cabecera que la tabla en pantalla.
#[derive(Debug, Clone)]
pub struct ReportRow(pub Vec<(String, Value)>);

impl Serialize for ReportRow {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReportResponse {
    pub report_type: String,
    pub from_date: String,
    pub to_date: String,
    pub chart_data: Vec<ChartSeries>,
    pub table_data: Vec<ReportRow>,
    /// `specs/041-common-report-filters` (US1, FR-006): explícito en vez de que el frontend
    /// tenga que inferirlo de `table_data.is_empty()` — la combinación de filtros aplicada no
    /// tiene ningún dato, mostrar el aviso correspondiente en vez de una tabla/gráfica vacía sin
    /// explicación.
    pub has_data: bool,
}

/// FR-002: sin fechas especificadas, del día 1 del mes actual a hoy.
fn default_date_range() -> (String, String) {
    let today = time::OffsetDateTime::now_utc().date();
    let first_of_month = time::Date::from_calendar_date(today.year(), today.month(), 1)
        .expect("día 1 siempre es válido");
    (format_iso_date(first_of_month), format_iso_date(today))
}

fn format_iso_date(date: time::Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        date.month() as u8,
        date.day()
    )
}

fn resolve_range(filter: &ReportFilter) -> (String, String) {
    let (default_from, default_to) = default_date_range();
    (
        filter.from_date.clone().unwrap_or(default_from),
        filter.to_date.clone().unwrap_or(default_to),
    )
}

type SqlParam = Box<dyn rusqlite::ToSql>;

/// `specs/041-common-report-filters` (US1, FR-005): un campo de `ReportFilter` no aplicable al
/// informe que lo recibe simplemente no se traduce a ninguna condición SQL — nunca produce un
/// error. Condiciones sobre la tabla `tickets` (alias `t`) — usables en cualquier informe que
/// una `tickets t` en su consulta.
fn ticket_filter_conditions(filter: &ReportFilter) -> (String, Vec<SqlParam>) {
    let mut conditions: Vec<String> = Vec::new();
    let mut params: Vec<SqlParam> = Vec::new();

    if let Some(v) = &filter.movement_type {
        conditions.push("t.type = ?".to_string());
        params.push(Box::new(v.clone()));
    }
    if let Some(v) = filter.provider_id {
        conditions.push("t.provider_id = ?".to_string());
        params.push(Box::new(v));
    }
    if let Some(v) = filter.location_id {
        conditions.push("t.location_id = ?".to_string());
        params.push(Box::new(v));
    }
    if let Some(v) = filter.account_id {
        conditions.push("t.payment_account_id = ?".to_string());
        params.push(Box::new(v));
    }
    if let Some(v) = &filter.origin {
        conditions.push("t.entry_method = ?".to_string());
        params.push(Box::new(v.clone()));
    }
    if let Some(v) = &filter.establishment_type {
        // Subconsulta en vez de JOIN — `providers` no está unida en todas las consultas que
        // reutilizan esta función, y esta condición no la necesita.
        conditions.push("t.provider_id IN (SELECT id FROM providers WHERE type = ?)".to_string());
        params.push(Box::new(v.clone()));
    }
    if let Some(v) = filter.payer_member_id {
        conditions
            .push("EXISTS (SELECT 1 FROM expense_splits es2 WHERE es2.ticket_id = t.id AND es2.member_id = ?)".to_string());
        params.push(Box::new(v));
    }
    if let Some(v) = filter.income_recipient_member_id {
        conditions.push(
            "EXISTS (SELECT 1 FROM contribution_splits cs2 WHERE cs2.ticket_id = t.id AND cs2.member_id = ?)"
                .to_string(),
        );
        params.push(Box::new(v));
    }
    if let Some(v) = filter.expense_beneficiary_member_id {
        // specs/040: prioriza la atribución de línea si existe; si el ticket no tiene ninguna
        // línea atribuida, cae al reparto general de `expense_splits` — mismo espíritu que
        // `accumulate_attributed_expense`, sin reproducir aquí su cálculo exacto de importes
        // (esto es un filtro de pertenencia, no un cálculo de cuánto le corresponde).
        conditions.push(
            "(EXISTS (SELECT 1 FROM ticket_line_attributions tla JOIN ticket_lines tl2 ON tl2.id = tla.ticket_line_id \
              WHERE tl2.ticket_id = t.id AND tla.member_id = ?) \
             OR (NOT EXISTS (SELECT 1 FROM ticket_line_attributions tla JOIN ticket_lines tl2 ON tl2.id = tla.ticket_line_id WHERE tl2.ticket_id = t.id) \
                 AND EXISTS (SELECT 1 FROM expense_splits es3 WHERE es3.ticket_id = t.id AND es3.member_id = ?)))"
                .to_string(),
        );
        params.push(Box::new(v));
        params.push(Box::new(v));
    }
    // `validation_status` NO se trata aquí como condición opcional más: cada función de informe
    // ya filtraba por `t.validation_status = 'Valid'` como base fija — este filtro lo hace
    // configurable (por eso ocupa siempre el mismo placeholder posicional en cada consulta, no
    // uno condicional, ver las funciones de abajo).
    match filter.reconciliation_status.as_deref() {
        Some("Reconciled") => conditions.push(
            "EXISTS (SELECT 1 FROM bank_reconciliations br WHERE br.ticket_id = t.id)".to_string(),
        ),
        Some("Unreconciled") => conditions.push(
            "NOT EXISTS (SELECT 1 FROM bank_reconciliations br WHERE br.ticket_id = t.id)"
                .to_string(),
        ),
        _ => {}
    }

    let sql = if conditions.is_empty() {
        String::new()
    } else {
        format!(" AND {}", conditions.join(" AND "))
    };
    (sql, params)
}

/// Mismo espíritu que `ticket_filter_conditions`, más las condiciones que solo tienen sentido a
/// nivel de línea (alias `tl`) — solo usable en informes que ya unen `ticket_lines tl`.
/// `category_names` viene pre-resuelta (subárbol completo, ver `resolve_category_subtree_names`)
/// porque resolverla exige su propia consulta a `categories`, aparte de esta función pura.
fn line_filter_conditions(
    filter: &ReportFilter,
    category_names: Option<&[String]>,
) -> (String, Vec<SqlParam>) {
    let (mut sql, mut params) = ticket_filter_conditions(filter);

    if let Some(v) = &filter.product_text {
        sql.push_str(" AND tl.original_text LIKE ?");
        params.push(Box::new(format!("%{v}%")));
    }
    if let Some(names) = category_names {
        if names.is_empty() {
            // FR-006: el `category_id` filtrado no tiene ningún nombre en su subárbol (borrado o
            // inexistente) — la condición debe dar 0 filas, no ignorarse en silencio.
            sql.push_str(" AND 0");
        } else {
            let placeholders = names.iter().map(|_| "?").collect::<Vec<_>>().join(",");
            sql.push_str(&format!(" AND tl.category IN ({placeholders})"));
            for name in names {
                params.push(Box::new(name.clone()));
            }
        }
    }
    (sql, params)
}

/// `specs/041-common-report-filters` (US1, research.md Decisión 2): `ticket_lines.category` es
/// texto libre, no una FK — resuelve el subárbol completo de nombres a partir de
/// `categories.parent_category_id` para poder filtrar por nombre.
fn resolve_category_subtree_names(
    conn: &Connection,
    category_id: i64,
) -> Result<Vec<String>, DomainError> {
    let mut names = Vec::new();
    let mut frontier = vec![category_id];
    while let Some(id) = frontier.pop() {
        let name: Option<String> = conn
            .query_row("SELECT name FROM categories WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(name) = name else { continue };
        names.push(name);

        let mut stmt = conn.prepare("SELECT id FROM categories WHERE parent_category_id = ?1")?;
        let children: Vec<i64> = stmt
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        frontier.extend(children);
    }
    Ok(names)
}

fn aportacion_vs_gasto(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let (extra_sql, extra_params_1) = ticket_filter_conditions(filter);
    let (_, extra_params_2) = ticket_filter_conditions(filter); // misma condición, params propios
    let sql = format!(
        "SELECT m.id, m.name, \
                COALESCE((SELECT SUM(cs.amount) FROM contribution_splits cs JOIN tickets t ON t.id = cs.ticket_id \
                           WHERE cs.member_id = m.id AND t.validation_status = ? AND t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql}), 0) AS aportacion, \
                COALESCE((SELECT SUM(es.amount) FROM expense_splits es JOIN tickets t ON t.id = es.ticket_id \
                           WHERE es.member_id = m.id AND t.validation_status = ? AND t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql}), 0) AS gasto \
         FROM members m WHERE m.is_active = 1 ORDER BY m.name"
    );
    let mut params: Vec<SqlParam> = vec![
        Box::new(validation_status.clone()),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    params.extend(extra_params_1);
    params.push(Box::new(validation_status));
    params.push(Box::new(from.to_string()));
    params.push(Box::new(to.to_string()));
    params.extend(extra_params_2);

    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(i64, String, f64, f64)> = stmt
        .query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![
        ChartSeries {
            name: "Aportación".into(),
            points: rows
                .iter()
                .map(|(_, name, ap, _)| ChartDataPoint {
                    label: name.clone(),
                    value: *ap,
                })
                .collect(),
        },
        ChartSeries {
            name: "Gasto".into(),
            points: rows
                .iter()
                .map(|(_, name, _, g)| ChartDataPoint {
                    label: name.clone(),
                    value: *g,
                })
                .collect(),
        },
    ];
    let table = rows
        .into_iter()
        .map(|(_, name, aportacion, gasto)| {
            ReportRow(vec![
                ("Miembro".into(), Value::from(name)),
                ("Aportación".into(), json_num(aportacion)),
                ("Gasto".into(), json_num(gasto)),
                ("Balance".into(), json_num(aportacion - gasto)),
            ])
        })
        .collect();
    Ok((chart, table))
}

/// SQLite strftime: %Y-%m-%d (día), %Y-W%W (semana), %Y-%m (mes, por defecto), %Y (año —
/// specs/041-common-report-filters añade esta opción a `TemporalGroupBy`, usada también por
/// `evolucion_categoria`, T012).
fn temporal_date_format(group_by: &str) -> &'static str {
    match group_by {
        "Day" => "%Y-%m-%d",
        "Week" => "%Y-W%W",
        "Year" => "%Y",
        _ => "%Y-%m",
    }
}

fn evolucion_temporal(
    conn: &Connection,
    from: &str,
    to: &str,
    group_by: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let date_format = temporal_date_format(group_by);
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let (extra_sql, extra_params) = ticket_filter_conditions(filter);
    let sql = format!(
        "SELECT strftime('{date_format}', t.ticket_date) AS period, SUM(t.total), COUNT(*) \
         FROM tickets t WHERE t.validation_status = ? AND t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql} \
         GROUP BY period ORDER BY period"
    );
    let mut params: Vec<SqlParam> = vec![
        Box::new(validation_status),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    params.extend(extra_params);
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(String, f64, i64)> = stmt
        .query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![ChartSeries {
        name: "Gasto Total".into(),
        points: rows
            .iter()
            .map(|(p, t, _)| ChartDataPoint {
                label: p.clone(),
                value: *t,
            })
            .collect(),
    }];
    let table = rows
        .into_iter()
        .map(|(period, total, count)| {
            ReportRow(vec![
                ("Periodo".into(), Value::from(period)),
                ("Gasto Total".into(), json_num(total)),
                ("Tickets".into(), Value::from(count)),
            ])
        })
        .collect();
    Ok((chart, table))
}

fn top_productos(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let category_names = match filter.category_id {
        Some(id) => Some(resolve_category_subtree_names(conn, id)?),
        None => None,
    };
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let (extra_sql, extra_params) = line_filter_conditions(filter, category_names.as_deref());
    let sql = format!(
        "SELECT tl.generic_article, SUM(tl.line_total), CAST(SUM(tl.quantity) AS INTEGER) \
         FROM ticket_lines tl JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = ? \
         WHERE t.ticket_date >= ? AND t.ticket_date <= ? AND tl.generic_article IS NOT NULL{extra_sql} \
         GROUP BY tl.generic_article ORDER BY SUM(tl.line_total) DESC LIMIT 20"
    );
    let mut params: Vec<SqlParam> = vec![
        Box::new(validation_status),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    params.extend(extra_params);
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(String, f64, i64)> = stmt
        .query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![ChartSeries {
        name: "Importe Total".into(),
        points: rows
            .iter()
            .map(|(n, a, _)| ChartDataPoint {
                label: n.clone(),
                value: *a,
            })
            .collect(),
    }];
    let table = rows
        .into_iter()
        .map(|(name, amount, qty)| {
            ReportRow(vec![
                ("Producto".into(), Value::from(name)),
                ("Importe Total".into(), json_num(amount)),
                ("Cantidad".into(), Value::from(qty)),
            ])
        })
        .collect();
    Ok((chart, table))
}

fn top_categorias(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let category_names = match filter.category_id {
        Some(id) => Some(resolve_category_subtree_names(conn, id)?),
        None => None,
    };
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let (extra_sql, extra_params) = line_filter_conditions(filter, category_names.as_deref());
    let sql = format!(
        "SELECT c.id, c.name, COALESCE(SUM(tl.line_total), 0), COUNT(*) \
         FROM ticket_lines tl JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = ? \
         JOIN generic_articles ga ON ga.name = tl.generic_article JOIN categories c ON c.id = ga.category_id \
         WHERE t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql} \
         GROUP BY c.id, c.name ORDER BY SUM(tl.line_total) DESC LIMIT 20"
    );
    let mut params: Vec<SqlParam> = vec![
        Box::new(validation_status),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    params.extend(extra_params);
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(i64, String, f64, i64)> = stmt
        .query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![ChartSeries {
        name: "Importe Total".into(),
        points: rows
            .iter()
            .map(|(_, n, a, _)| ChartDataPoint {
                label: n.clone(),
                value: *a,
            })
            .collect(),
    }];
    let table = rows
        .into_iter()
        .map(|(_, name, amount, lines)| {
            ReportRow(vec![
                ("Categoría".into(), Value::from(name)),
                ("Importe Total".into(), json_num(amount)),
                ("Líneas".into(), Value::from(lines)),
            ])
        })
        .collect();
    Ok((chart, table))
}

fn consumo_articulo(
    conn: &Connection,
    from: &str,
    to: &str,
    generic_article_id: Option<i64>,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let category_names = match filter.category_id {
        Some(id) => Some(resolve_category_subtree_names(conn, id)?),
        None => None,
    };
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let (extra_sql, extra_params) = line_filter_conditions(filter, category_names.as_deref());
    let sql = format!(
        "SELECT tl.generic_article, COALESCE(c.name, 'Sin categoría'), SUM(tl.line_total), SUM(tl.quantity), COUNT(DISTINCT tl.ticket_id) \
         FROM ticket_lines tl JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = ? \
         LEFT JOIN generic_articles ga ON ga.name = tl.generic_article LEFT JOIN categories c ON c.id = ga.category_id \
         WHERE t.ticket_date >= ? AND t.ticket_date <= ? AND (? IS NULL OR ga.id = ?){extra_sql} \
         GROUP BY tl.generic_article, c.name ORDER BY SUM(tl.line_total) DESC"
    );
    let mut params: Vec<SqlParam> = vec![
        Box::new(validation_status),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
        Box::new(generic_article_id),
        Box::new(generic_article_id),
    ];
    params.extend(extra_params);
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(Option<String>, String, f64, f64, i64)> = stmt
        .query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![ChartSeries {
        name: "Importe Total".into(),
        points: rows
            .iter()
            .map(|(n, _, a, _, _)| ChartDataPoint {
                label: n.clone().unwrap_or_default(),
                value: *a,
            })
            .collect(),
    }];
    let table = rows
        .into_iter()
        .map(|(name, category, amount, qty, tickets)| {
            ReportRow(vec![
                ("Artículo".into(), Value::from(name.unwrap_or_default())),
                ("Categoría".into(), Value::from(category)),
                ("Importe Total".into(), json_num(amount)),
                ("Cantidad".into(), json_num(qty)),
                ("Tickets".into(), Value::from(tickets)),
            ])
        })
        .collect();
    Ok((chart, table))
}

/// specs/041-common-report-filters (US3, T012, FR-012): evolución temporal del gasto de una
/// categoría (y su subárbol, resolve_category_subtree_names/Decisión 2) — mismo patrón que
/// `evolucion_temporal`, pero a nivel de línea (`ticket_lines`, alias `tl`) para poder filtrar por
/// `tl.category`.
fn evolucion_categoria(
    conn: &Connection,
    from: &str,
    to: &str,
    group_by: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let category_id = filter.category_id.ok_or_else(|| {
        DomainError::Validation("EvolucionCategoria requiere categoryId".to_string())
    })?;
    let category_names = resolve_category_subtree_names(conn, category_id)?;
    let date_format = temporal_date_format(group_by);
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let (extra_sql, extra_params) = line_filter_conditions(filter, Some(&category_names));
    let sql = format!(
        "SELECT strftime('{date_format}', t.ticket_date) AS period, COALESCE(SUM(tl.line_total), 0), COUNT(DISTINCT tl.ticket_id) \
         FROM ticket_lines tl JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = ? \
         WHERE t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql} \
         GROUP BY period ORDER BY period"
    );
    let mut params: Vec<SqlParam> = vec![
        Box::new(validation_status),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    params.extend(extra_params);
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(String, f64, i64)> = stmt
        .query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![ChartSeries {
        name: "Gasto Total".into(),
        points: rows
            .iter()
            .map(|(p, t, _)| ChartDataPoint {
                label: p.clone(),
                value: *t,
            })
            .collect(),
    }];
    let table = rows
        .into_iter()
        .map(|(period, total, count)| {
            ReportRow(vec![
                ("Periodo".into(), Value::from(period)),
                ("Gasto Total".into(), json_num(total)),
                ("Tickets".into(), Value::from(count)),
            ])
        })
        .collect();
    Ok((chart, table))
}

/// specs/041-common-report-filters (US3, T013, FR-013): precio medio por unidad de un artículo
/// genérico, agrupado por establecimiento (ubicación si el ticket la tiene, si no el proveedor —
/// research.md Decisión 6).
fn comparacion_precio_articulo(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let generic_article_id = filter.generic_article_id.ok_or_else(|| {
        DomainError::Validation("ComparacionPrecioArticulo requiere genericArticleId".to_string())
    })?;
    let category_names = match filter.category_id {
        Some(id) => Some(resolve_category_subtree_names(conn, id)?),
        None => None,
    };
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let (extra_sql, extra_params) = line_filter_conditions(filter, category_names.as_deref());
    let sql = format!(
        "SELECT COALESCE(loc.name, prov.name, 'Sin establecimiento'), \
                SUM(tl.line_total) / NULLIF(SUM(tl.quantity), 0), SUM(tl.quantity), COUNT(DISTINCT tl.ticket_id) \
         FROM ticket_lines tl JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = ? \
         JOIN generic_articles ga ON ga.name = tl.generic_article AND ga.id = ? \
         LEFT JOIN providers prov ON prov.id = t.provider_id \
         LEFT JOIN locations loc ON loc.id = t.location_id \
         WHERE t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql} \
         GROUP BY COALESCE(loc.id, -prov.id) ORDER BY 2"
    );
    let mut params: Vec<SqlParam> = vec![
        Box::new(validation_status),
        Box::new(generic_article_id),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    params.extend(extra_params);
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(String, Option<f64>, f64, i64)> = stmt
        .query_map(
            rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![ChartSeries {
        name: "Precio Medio".into(),
        points: rows
            .iter()
            .map(|(n, p, _, _)| ChartDataPoint {
                label: n.clone(),
                value: p.unwrap_or(0.0),
            })
            .collect(),
    }];
    let table = rows
        .into_iter()
        .map(|(establecimiento, precio_medio, cantidad, tickets)| {
            ReportRow(vec![
                ("Establecimiento".into(), Value::from(establecimiento)),
                (
                    "Precio Medio".into(),
                    precio_medio.map(json_num).unwrap_or(Value::Null),
                ),
                ("Cantidad".into(), json_num(cantidad)),
                ("Tickets".into(), Value::from(tickets)),
            ])
        })
        .collect();
    Ok((chart, table))
}

/// specs/041-common-report-filters (US3, T014, FR-014): gasto total, nº de compras, importe medio
/// y desglose por categoría/artículo de un proveedor concreto. Los totales se calculan a nivel de
/// ticket (una compra con varias líneas cuenta una sola vez); el desglose, a nivel de línea —
/// mismas condiciones de `filter` que el resto de informes (`provider_id` ya viaja en el filtro
/// común, no hace falta duplicar su lógica).
fn informe_proveedor(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    if filter.provider_id.is_none() {
        return Err(DomainError::Validation(
            "InformeProveedor requiere providerId".to_string(),
        ));
    }
    let category_names = match filter.category_id {
        Some(id) => Some(resolve_category_subtree_names(conn, id)?),
        None => None,
    };
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());

    let (extra_sql_t, extra_params_t) = ticket_filter_conditions(filter);
    let totals_sql = format!(
        "SELECT COALESCE(SUM(t.total), 0), COUNT(*) FROM tickets t \
         WHERE t.validation_status = ? AND t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql_t}"
    );
    let mut totals_params: Vec<SqlParam> = vec![
        Box::new(validation_status.clone()),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    totals_params.extend(extra_params_t);
    let (gasto_total, num_compras): (f64, i64) = conn.query_row(
        &totals_sql,
        rusqlite::params_from_iter(totals_params.iter().map(|p| p.as_ref())),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let importe_medio = if num_compras > 0 {
        gasto_total / num_compras as f64
    } else {
        0.0
    };

    let (extra_sql_l, extra_params_l) = line_filter_conditions(filter, category_names.as_deref());
    let breakdown_sql = format!(
        "SELECT COALESCE(c.name, 'Sin categoría'), tl.generic_article, SUM(tl.line_total), SUM(tl.quantity) \
         FROM ticket_lines tl JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = ? \
         LEFT JOIN generic_articles ga ON ga.name = tl.generic_article LEFT JOIN categories c ON c.id = ga.category_id \
         WHERE t.ticket_date >= ? AND t.ticket_date <= ? AND tl.generic_article IS NOT NULL{extra_sql_l} \
         GROUP BY c.name, tl.generic_article ORDER BY SUM(tl.line_total) DESC"
    );
    let mut breakdown_params: Vec<SqlParam> = vec![
        Box::new(validation_status),
        Box::new(from.to_string()),
        Box::new(to.to_string()),
    ];
    breakdown_params.extend(extra_params_l);
    let mut stmt = conn.prepare(&breakdown_sql)?;
    let rows: Vec<(String, String, f64, f64)> = stmt
        .query_map(
            rusqlite::params_from_iter(breakdown_params.iter().map(|p| p.as_ref())),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?
        .collect::<Result<_, _>>()?;

    let chart = vec![
        ChartSeries {
            name: "Resumen".into(),
            points: vec![
                ChartDataPoint {
                    label: "Gasto Total".into(),
                    value: gasto_total,
                },
                ChartDataPoint {
                    label: "Nº Compras".into(),
                    value: num_compras as f64,
                },
                ChartDataPoint {
                    label: "Importe Medio".into(),
                    value: importe_medio,
                },
            ],
        },
        ChartSeries {
            name: "Importe Total".into(),
            points: rows
                .iter()
                .map(|(_, art, amount, _)| ChartDataPoint {
                    label: art.clone(),
                    value: *amount,
                })
                .collect(),
        },
    ];
    let table = rows
        .into_iter()
        .map(|(category, article, amount, qty)| {
            ReportRow(vec![
                ("Categoría".into(), Value::from(category)),
                ("Artículo".into(), Value::from(article)),
                ("Importe Total".into(), json_num(amount)),
                ("Cantidad".into(), json_num(qty)),
            ])
        })
        .collect();
    Ok((chart, table))
}

/// FR-014/FR-015 (US3, T012): gasto atribuido de un ticket de gasto — para cada línea con alguna
/// atribución individual, cada miembro atribuido recibe `proportion * line_total`; el reparto
/// general de `expense_splits` **nunca** se aplica sobre el total completo del ticket si hay
/// líneas atribuidas, solo sobre `ticket.total − SUM(line_total de líneas atribuidas)`
/// (research.md R6) — así la suma de lo repartido sigue cubriendo el 100% del ticket exacto.
fn accumulate_attributed_expense(
    conn: &Connection,
    ticket_id: i64,
    ticket_total: f64,
    gasto_by_member: &mut std::collections::HashMap<i64, f64>,
) -> Result<(), DomainError> {
    let mut line_stmt =
        conn.prepare("SELECT id, line_total FROM ticket_lines WHERE ticket_id = ?1")?;
    let lines: Vec<(i64, f64)> = line_stmt
        .query_map([ticket_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;

    let mut attributed_lines_total = 0.0;
    for (line_id, line_total) in &lines {
        let mut attr_stmt = conn.prepare(
            "SELECT member_id, proportion FROM ticket_line_attributions WHERE ticket_line_id = ?1",
        )?;
        let attributions: Vec<(i64, f64)> = attr_stmt
            .query_map([line_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        if attributions.is_empty() {
            continue;
        }
        attributed_lines_total += line_total;
        for (member_id, proportion) in attributions {
            *gasto_by_member.entry(member_id).or_insert(0.0) += proportion * line_total;
        }
    }

    let remaining = ticket_total - attributed_lines_total;
    let mut split_stmt =
        conn.prepare("SELECT member_id, percentage FROM expense_splits WHERE ticket_id = ?1")?;
    let splits: Vec<(i64, f64)> = split_stmt
        .query_map([ticket_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (member_id, percentage) in splits {
        *gasto_by_member.entry(member_id).or_insert(0.0) += percentage / 100.0 * remaining;
    }

    Ok(())
}

/// `specs/040-family-contributions` US1 (FR-002 a FR-006): compara aportación real y gasto
/// atribuido por miembro **sin ningún campo de balance/saldo** — a diferencia de
/// `aportacion_vs_gasto` (`specs/026`), que sí calcula `Aportación − Gasto` a partir de
/// `contribution_splits` (ingresos). Aquí "aportación" es exclusivamente
/// `family_contributions.amount` (`status = 'Confirmed'`, incluye reintegros negativos, R5) —
/// "participación en ingresos" se muestra aparte, sin contarla como aportación salvo que además
/// tenga su propia fila en `family_contributions` (FR-010).
fn family_contributions(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let mut stmt = conn.prepare(
        "SELECT m.id, m.name, \
                COALESCE((SELECT SUM(fc.amount) FROM family_contributions fc \
                           WHERE fc.member_id = m.id AND fc.status = 'Confirmed' \
                           AND fc.contribution_date >= ?1 AND fc.contribution_date <= ?2), 0) AS aportacion, \
                COALESCE((SELECT SUM(cs.amount) FROM contribution_splits cs JOIN tickets t ON t.id = cs.ticket_id \
                           WHERE cs.member_id = m.id AND t.type = 'Ingreso' AND t.validation_status = 'Valid' \
                           AND t.ticket_date >= ?1 AND t.ticket_date <= ?2), 0) AS ingresos \
         FROM members m WHERE m.is_active = 1 ORDER BY m.name",
    )?;
    let member_rows: Vec<(i64, String, f64, f64)> = stmt
        .query_map(rusqlite::params![from, to], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<Result<_, _>>()?;

    let mut gasto_by_member: std::collections::HashMap<i64, f64> = std::collections::HashMap::new();
    let mut ticket_stmt = conn.prepare(
        "SELECT id, total FROM tickets WHERE type = 'Gasto' AND validation_status = 'Valid' \
         AND ticket_date >= ?1 AND ticket_date <= ?2",
    )?;
    let gasto_tickets: Vec<(i64, f64)> = ticket_stmt
        .query_map(rusqlite::params![from, to], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<Result<_, _>>()?;
    for (ticket_id, total) in gasto_tickets {
        accumulate_attributed_expense(conn, ticket_id, total, &mut gasto_by_member)?;
    }

    let rows: Vec<(i64, String, f64, f64, f64)> = member_rows
        .into_iter()
        .map(|(id, name, aportacion, ingresos)| {
            let gasto = gasto_by_member.get(&id).copied().unwrap_or(0.0);
            (id, name, aportacion, ingresos, gasto)
        })
        .collect();

    // FR-017: un miembro en cero (o todos) no debe producir NaN — 0% en vez de dividir por cero.
    let total_aportacion: f64 = rows.iter().map(|(_, _, a, _, _)| a).sum();
    let total_gasto: f64 = rows.iter().map(|(_, _, _, _, g)| g).sum();
    let pct = |value: f64, total: f64| {
        if total == 0.0 {
            0.0
        } else {
            value / total * 100.0
        }
    };

    let chart = vec![
        ChartSeries {
            name: "Aportación".into(),
            points: rows
                .iter()
                .map(|(_, name, aportacion, _, _)| ChartDataPoint {
                    label: name.clone(),
                    value: *aportacion,
                })
                .collect(),
        },
        ChartSeries {
            name: "Gasto Atribuido".into(),
            points: rows
                .iter()
                .map(|(_, name, _, _, gasto)| ChartDataPoint {
                    label: name.clone(),
                    value: *gasto,
                })
                .collect(),
        },
    ];
    let table = rows
        .into_iter()
        .map(|(_, name, aportacion, ingresos, gasto)| {
            ReportRow(vec![
                ("Miembro".into(), Value::from(name)),
                ("Aportación".into(), json_num(aportacion)),
                (
                    "% Aportación".into(),
                    json_num(pct(aportacion, total_aportacion)),
                ),
                ("Participación en Ingresos".into(), json_num(ingresos)),
                ("Gasto Atribuido".into(), json_num(gasto)),
                (
                    "% Gasto Atribuido".into(),
                    json_num(pct(gasto, total_gasto)),
                ),
            ])
        })
        .collect();
    Ok((chart, table))
}

/// specs/041-common-report-filters (US2, FR-009/FR-011): ingresos, gastos y nº de tickets del
/// periodo — `movement_type` no aplica a este informe (ya separa por tipo en la propia consulta),
/// se ignora explícitamente para no chocar con FR-005 si el usuario lo deja puesto desde otro
/// informe. FR-011 se cumple por construcción (research.md Decisión 4): una transferencia interna
/// o la liquidación de una tarjeta nunca llegan a ser un `Ticket`.
fn sum_income_expense_and_count(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<(f64, f64, i64), DomainError> {
    let validation_status = filter
        .validation_status
        .clone()
        .unwrap_or_else(|| "Valid".to_string());
    let mut scoped = filter.clone();
    scoped.movement_type = None;
    let (extra_sql_1, extra_params_1) = ticket_filter_conditions(&scoped);
    let (extra_sql_2, extra_params_2) = ticket_filter_conditions(&scoped);
    let (extra_sql_3, extra_params_3) = ticket_filter_conditions(&scoped);

    let sql = format!(
        "SELECT \
           COALESCE((SELECT SUM(t.total) FROM tickets t WHERE t.type = 'Ingreso' AND t.validation_status = ? AND t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql_1}), 0), \
           COALESCE((SELECT SUM(t.total) FROM tickets t WHERE t.type = 'Gasto' AND t.validation_status = ? AND t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql_2}), 0), \
           (SELECT COUNT(*) FROM tickets t WHERE t.validation_status = ? AND t.ticket_date >= ? AND t.ticket_date <= ?{extra_sql_3})"
    );

    let mut params: Vec<SqlParam> = Vec::new();
    for extra in [extra_params_1, extra_params_2, extra_params_3] {
        params.push(Box::new(validation_status.clone()));
        params.push(Box::new(from.to_string()));
        params.push(Box::new(to.to_string()));
        params.extend(extra);
    }

    conn.query_row(
        &sql,
        rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .map_err(DomainError::from)
}

/// `None` si el periodo comparado (anterior/interanual) no tiene ningún ticket (FR-010, Edge
/// Cases) — para no mostrar una variación de 0%/infinito engañosa.
fn comparison_period(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<Option<(f64, f64)>, DomainError> {
    let (income, expense, count) = sum_income_expense_and_count(conn, from, to, filter)?;
    Ok(if count == 0 {
        None
    } else {
        Some((income, expense))
    })
}

/// `pub(crate)` — reutilizada por `domain::recurring_expenses` (US4) para no duplicar el mismo
/// parseo manual de fecha ISO.
pub(crate) fn parse_iso_date(s: &str) -> Result<time::Date, DomainError> {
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
    time::Date::from_calendar_date(year, month, day)
        .map_err(|_| DomainError::Validation(format!("Fecha inválida: {s}")))
}

/// `None` si el año desplazado no tiene ese mismo día (29 de febrero de un año no bisiesto).
fn shift_year(date: time::Date, delta: i32) -> Option<time::Date> {
    date.replace_year(date.year() + delta).ok()
}

fn push_comparison(row: &mut Vec<(String, Value)>, label: &str, data: Option<(f64, f64)>) {
    let (income, expense, net) = match data {
        Some((i, e)) => (json_num(i), json_num(e), json_num(i - e)),
        None => (Value::Null, Value::Null, Value::Null),
    };
    row.push((format!("Ingresos ({label})"), income));
    row.push((format!("Gastos ({label})"), expense));
    row.push((format!("Ahorro Neto ({label})"), net));
}

fn comparison_chart_series(name: &str, data: Option<(f64, f64)>) -> Option<ChartSeries> {
    data.map(|(income, expense)| ChartSeries {
        name: name.into(),
        points: vec![
            ChartDataPoint {
                label: "Ingresos".into(),
                value: income,
            },
            ChartDataPoint {
                label: "Gastos".into(),
                value: expense,
            },
            ChartDataPoint {
                label: "Ahorro Neto".into(),
                value: income - expense,
            },
        ],
    })
}

fn ingresos_gastos_ahorro(
    conn: &Connection,
    from: &str,
    to: &str,
    filter: &ReportFilter,
) -> Result<(Vec<ChartSeries>, Vec<ReportRow>), DomainError> {
    let (income, expense, _) = sum_income_expense_and_count(conn, from, to, filter)?;
    let net = income - expense;
    let rate = if income > 0.0 {
        Some(net / income)
    } else {
        None
    };

    let from_date = parse_iso_date(from)?;
    let to_date = parse_iso_date(to)?;
    let days = (to_date - from_date).whole_days() + 1;
    let prev_to = from_date - time::Duration::days(1);
    let prev_from = prev_to - time::Duration::days(days - 1);
    let previous = comparison_period(
        conn,
        &format_iso_date(prev_from),
        &format_iso_date(prev_to),
        filter,
    )?;

    let year_ago = match (shift_year(from_date, -1), shift_year(to_date, -1)) {
        (Some(yf), Some(yt)) => {
            comparison_period(conn, &format_iso_date(yf), &format_iso_date(yt), filter)?
        }
        _ => None,
    };

    let mut row = vec![
        ("Ingresos".into(), json_num(income)),
        ("Gastos".into(), json_num(expense)),
        ("Ahorro Neto".into(), json_num(net)),
        ("% Ahorro".into(), rate.map(json_num).unwrap_or(Value::Null)),
    ];
    push_comparison(&mut row, "Periodo Anterior", previous);
    push_comparison(&mut row, "Interanual", year_ago);

    let mut chart = vec![ChartSeries {
        name: "Actual".into(),
        points: vec![
            ChartDataPoint {
                label: "Ingresos".into(),
                value: income,
            },
            ChartDataPoint {
                label: "Gastos".into(),
                value: expense,
            },
            ChartDataPoint {
                label: "Ahorro Neto".into(),
                value: net,
            },
        ],
    }];
    chart.extend(comparison_chart_series("Periodo Anterior", previous));
    chart.extend(comparison_chart_series("Interanual", year_ago));

    Ok((chart, vec![ReportRow(row)]))
}

fn json_num(n: f64) -> Value {
    serde_json::Number::from_f64(n)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

/// FR-001: despacha por tipo de informe. FR-002: rango por defecto si no se especifica.
pub fn get_report(
    conn: &Connection,
    report_type: &str,
    filter: &ReportFilter,
) -> Result<ReportResponse, DomainError> {
    let (from, to) = resolve_range(filter);

    let (chart_data, table_data) = match report_type {
        "AportacionVsGasto" => aportacion_vs_gasto(conn, &from, &to, filter)?,
        "EvolucionTemporal" => evolucion_temporal(
            conn,
            &from,
            &to,
            filter.group_by.as_deref().unwrap_or("Month"),
            filter,
        )?,
        "TopProductos" => top_productos(conn, &from, &to, filter)?,
        "TopCategorias" => top_categorias(conn, &from, &to, filter)?,
        "ConsumoArticulo" => consumo_articulo(conn, &from, &to, filter.generic_article_id, filter)?,
        "FamilyContributions" => family_contributions(conn, &from, &to)?,
        "IngresosGastosAhorro" => ingresos_gastos_ahorro(conn, &from, &to, filter)?,
        "EvolucionCategoria" => evolucion_categoria(
            conn,
            &from,
            &to,
            filter.group_by.as_deref().unwrap_or("Month"),
            filter,
        )?,
        "ComparacionPrecioArticulo" => comparacion_precio_articulo(conn, &from, &to, filter)?,
        "InformeProveedor" => informe_proveedor(conn, &from, &to, filter)?,
        other => {
            return Err(DomainError::Validation(format!(
                "Tipo de informe desconocido: {other}"
            )))
        }
    };

    let has_data = !table_data.is_empty();
    Ok(ReportResponse {
        report_type: report_type.to_string(),
        from_date: from,
        to_date: to,
        chart_data,
        table_data,
        has_data,
    })
}

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn value_to_csv_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        // Los importes se guardan como Number(f64) (json_num) — igual que un `decimal` de .NET,
        // sin ceros decimales sobrantes ("50" en vez de "50.0"): `serde_json`, al clasificar todo
        // f64 como número en coma flotante, imprimiría "50.0" si se delegara en `to_string()`.
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 => format!("{f:.0}"),
            Some(f) => format!("{f}"),
            None => n.to_string(),
        },
        other => other.to_string(),
    }
}

/// FR-003: BOM UTF-8 + escapado. FR-004: sin datos, CSV válido pero vacío (solo el BOM).
pub fn export_csv(
    conn: &Connection,
    report_type: &str,
    filter: &ReportFilter,
) -> Result<String, DomainError> {
    let report = get_report(conn, report_type, filter)?;
    let mut csv = String::from('\u{FEFF}');

    if report.table_data.is_empty() {
        return Ok(csv);
    }

    let headers: Vec<&String> = report.table_data[0].0.iter().map(|(k, _)| k).collect();
    csv.push_str(
        &headers
            .iter()
            .map(|h| escape_csv_field(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    csv.push('\n');

    for row in &report.table_data {
        let values: Vec<String> = row
            .0
            .iter()
            .map(|(_, v)| escape_csv_field(&value_to_csv_string(v)))
            .collect();
        csv.push_str(&values.join(","));
        csv.push('\n');
    }

    Ok(csv)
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

    fn seed_valid_ticket(conn: &Connection, date: &str, total: f64) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('T', ?1, ?2, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            rusqlite::params![date, total],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn tipo_desconocido_es_validation_error() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_report(&conn, "Bogus", &ReportFilter::default()),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn aportacion_vs_gasto_incluye_miembros_activos_sin_movimientos() {
        let conn = conn_with_schema();
        let report = get_report(
            &conn,
            "AportacionVsGasto",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(report.table_data.len(), 1);
        assert_eq!(
            report.table_data[0].0[0],
            ("Miembro".to_string(), Value::from("Ana"))
        );
    }

    #[test]
    fn aportacion_vs_gasto_calcula_balance() {
        let conn = conn_with_schema();
        let ticket_id = seed_valid_ticket(&conn, "2026-08-10", 100.0);
        conn.execute("INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) VALUES (?1, 1, 100, 100)", [ticket_id]).unwrap();
        conn.execute("INSERT INTO contribution_splits (ticket_id, member_id, percentage, amount) VALUES (?1, 1, 100, 30)", [ticket_id]).unwrap();

        let report = get_report(
            &conn,
            "AportacionVsGasto",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let balance = &report.table_data[0].0[3];
        assert_eq!(balance.1, json_num(-70.0));
    }

    #[test]
    fn evolucion_temporal_agrupa_por_mes_por_defecto() {
        let conn = conn_with_schema();
        seed_valid_ticket(&conn, "2026-08-10", 50.0);
        seed_valid_ticket(&conn, "2026-08-20", 25.0);

        let report = get_report(
            &conn,
            "EvolucionTemporal",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(report.table_data.len(), 1);
        assert_eq!(
            report.table_data[0].0[0],
            ("Periodo".to_string(), Value::from("2026-08"))
        );
    }

    #[test]
    fn top_productos_y_top_categorias_y_consumo_articulo() {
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
        let ticket_id = seed_valid_ticket(&conn, "2026-08-10", 10.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 2, 5.0, 10.0, 0.1)",
            [ticket_id],
        )
        .unwrap();

        let filter = ReportFilter {
            from_date: Some("2026-08-01".into()),
            to_date: Some("2026-08-31".into()),
            ..Default::default()
        };
        let top_productos = get_report(&conn, "TopProductos", &filter).unwrap();
        assert_eq!(
            top_productos.table_data[0].0[0],
            ("Producto".to_string(), Value::from("Leche"))
        );

        let top_categorias = get_report(&conn, "TopCategorias", &filter).unwrap();
        assert_eq!(
            top_categorias.table_data[0].0[0],
            ("Categoría".to_string(), Value::from("Alimentación"))
        );

        let mut articulo_filter = filter;
        articulo_filter.generic_article_id = Some(1);
        let consumo = get_report(&conn, "ConsumoArticulo", &articulo_filter).unwrap();
        assert_eq!(consumo.table_data.len(), 1);
        assert_eq!(
            consumo.table_data[0].0[0],
            ("Artículo".to_string(), Value::from("Leche"))
        );
    }

    /// `specs/041-common-report-filters` FR-005: un filtro no relacionado con el informe (aquí,
    /// `payerMemberId` en `TopProductos`, que no tiene ningún concepto de "pagador" en su propia
    /// consulta) nunca debe fallar — la condición EXISTS que añade sigue siendo válida SQL sobre
    /// `t.id`, solo que aquí no excluye nada porque el ticket sí tiene ese pagador.
    #[test]
    fn filtro_no_relacionado_con_el_informe_no_falla_fr005() {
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
        let ticket_id = seed_valid_ticket(&conn, "2026-08-10", 10.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 2, 5.0, 10.0, 0.1)",
            [ticket_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) VALUES (?1, 1, 100, 10)",
            [ticket_id],
        )
        .unwrap();

        let report = get_report(
            &conn,
            "TopProductos",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                payer_member_id: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(report.table_data.len(), 1);
    }

    /// FR-001/research.md Decisión 2: el filtro de categoría acota también su subárbol —
    /// `ticket_lines.category` es texto libre, la resolución pasa por `categories`.
    #[test]
    fn filtro_de_categoria_incluye_el_subarbol() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO categories (id, name, parent_category_id) VALUES (1, 'Alimentación', NULL), (2, 'Lácteos', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name, category_id) VALUES (1, 'Leche', 2)",
            [],
        )
        .unwrap();
        let ticket_id = seed_valid_ticket(&conn, "2026-08-10", 10.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, category, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 'Lácteos', 2, 5.0, 10.0, 0.1)",
            [ticket_id],
        )
        .unwrap();

        // Filtrando por la categoría padre ("Alimentación") debe seguir encontrando la línea de
        // la subcategoría ("Lácteos").
        let report = get_report(
            &conn,
            "TopProductos",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                category_id: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(report.table_data.len(), 1);

        // Una categoría sin ninguna línea que la use → sin datos, no un error.
        conn.execute(
            "INSERT INTO categories (id, name) VALUES (3, 'Transporte')",
            [],
        )
        .unwrap();
        let sin_datos = get_report(
            &conn,
            "TopProductos",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                category_id: Some(3),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!sin_datos.has_data);
    }

    /// FR-006: `has_data` distingue explícitamente "sin datos" de una respuesta con filas.
    #[test]
    fn has_data_refleja_si_el_informe_tiene_filas() {
        let conn = conn_with_schema();
        seed_valid_ticket(&conn, "2026-08-10", 50.0);

        let con_datos = get_report(
            &conn,
            "EvolucionTemporal",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(con_datos.has_data);

        let sin_datos = get_report(
            &conn,
            "EvolucionTemporal",
            &ReportFilter {
                from_date: Some("2020-01-01".into()),
                to_date: Some("2020-01-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!sin_datos.has_data);
    }

    #[test]
    fn export_csv_sin_datos_es_solo_el_bom_fr004() {
        let conn = conn_with_schema();
        let csv = export_csv(
            &conn,
            "TopProductos",
            &ReportFilter {
                from_date: Some("2020-01-01".into()),
                to_date: Some("2020-01-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(csv, "\u{FEFF}");
    }

    #[test]
    fn export_csv_con_datos_incluye_bom_cabecera_y_filas_fr003() {
        let conn = conn_with_schema();
        seed_valid_ticket(&conn, "2026-08-10", 50.0);
        let csv = export_csv(
            &conn,
            "EvolucionTemporal",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("Periodo,Gasto Total,Tickets"));
        assert!(csv.contains("2026-08,50,1"));
    }

    #[test]
    fn escape_csv_field_escapa_comas_comillas_y_saltos_de_linea_fr003() {
        assert_eq!(escape_csv_field("sin,comillas"), "\"sin,comillas\"");
        assert_eq!(
            escape_csv_field("con \"comillas\""),
            "\"con \"\"comillas\"\"\""
        );
        assert_eq!(escape_csv_field("con\nsalto"), "\"con\nsalto\"");
        assert_eq!(escape_csv_field("simple"), "simple");
    }

    fn conn_with_two_members() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES \
             (1, 'ana', 'Ana', 1), (2, 'bea', 'Bea', 1)",
            [],
        )
        .unwrap();
        conn
    }

    /// specs/040-family-contributions FR-002/FR-006: solo `family_contributions.status =
    /// 'Confirmed'` cuenta como aportación, y el informe nunca expone un campo de balance/saldo.
    #[test]
    fn family_contributions_solo_cuenta_lo_confirmado_y_no_expone_balance() {
        let conn = conn_with_two_members();
        conn.execute(
            "INSERT INTO family_contributions (member_id, amount, contribution_date, source_type, status) \
             VALUES (1, 300.0, '2026-08-10', 'Transfer', 'Confirmed'), \
                    (2, 999.0, '2026-08-11', 'DirectPayment', 'Proposed')",
            [],
        )
        .unwrap();

        let report = get_report(
            &conn,
            "FamilyContributions",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let ana = report
            .table_data
            .iter()
            .find(|r| r.0[0].1 == "Ana")
            .unwrap();
        assert_eq!(ana.0[1].1, json_num(300.0)); // Aportación
        assert_eq!(ana.0[2].1, json_num(100.0)); // % Aportación (Bea sigue Proposed, no cuenta)
        assert!(report.table_data[0].0.iter().all(|(k, _)| k != "Balance"));
    }

    /// FR-017: si nadie ha aportado nada en el periodo, el % es 0 para todos — nunca NaN.
    #[test]
    fn family_contributions_sin_datos_no_produce_nan_fr017() {
        let conn = conn_with_two_members();
        let report = get_report(
            &conn,
            "FamilyContributions",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();
        for row in &report.table_data {
            assert_eq!(row.0[2].1, json_num(0.0));
        }
    }

    /// specs/040-family-contributions FR-014/FR-015 (T012): con una línea atribuida a un
    /// miembro, el reparto general de `expense_splits` se redistribuye solo sobre el resto del
    /// ticket — nunca sobre el total completo — y la suma cubre el 100% del ticket.
    #[test]
    fn family_contributions_gasto_atribuido_respeta_atribuciones_de_linea_fr014() {
        let conn = conn_with_two_members();
        let ticket_id = seed_valid_ticket(&conn, "2026-08-10", 100.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'línea individual', 1, 40.0, 40.0, 0.0)",
            [ticket_id],
        )
        .unwrap();
        let line_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO ticket_line_attributions (ticket_line_id, member_id, proportion) \
             VALUES (?1, 1, 1.0)",
            [line_id],
        )
        .unwrap();
        // Reparto general igualitario sobre el ticket completo (como si no hubiera atribución).
        conn.execute(
            "INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) \
             VALUES (?1, 1, 50, 50), (?1, 2, 50, 50)",
            [ticket_id],
        )
        .unwrap();

        let report = get_report(
            &conn,
            "FamilyContributions",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let gasto = |name: &str| {
            report
                .table_data
                .iter()
                .find(|r| r.0[0].1 == name)
                .unwrap()
                .0[4]
                .1
                .clone()
        };
        // Ana: 40 (línea atribuida) + 50% de (100-40)=60 → 30 = 70.
        assert_eq!(gasto("Ana"), json_num(70.0));
        // Bea: 50% de 60 = 30 — nunca 50% de los 100 completos.
        assert_eq!(gasto("Bea"), json_num(30.0));
    }

    fn seed_ticket_typed(conn: &Connection, date: &str, total: f64, ticket_type: &str) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('T', ?1, ?2, 1, 'Completed', 'Valid', ?3, 'Manual')",
            rusqlite::params![date, total, ticket_type],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    /// specs/041-common-report-filters (US2, T009): ingresos, gastos, ahorro neto y % ahorro del
    /// periodo, sin comparación disponible cuando no hay datos previos (FR-009/FR-010).
    #[test]
    fn ingresos_gastos_ahorro_calcula_totales_y_marca_comparacion_ausente() {
        let conn = conn_with_schema();
        seed_ticket_typed(&conn, "2026-08-10", 1000.0, "Ingreso");
        seed_ticket_typed(&conn, "2026-08-15", 600.0, "Gasto");

        let report = get_report(
            &conn,
            "IngresosGastosAhorro",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(report.table_data.len(), 1);
        let row = &report.table_data[0].0;
        assert_eq!(row[0], ("Ingresos".to_string(), json_num(1000.0)));
        assert_eq!(row[1], ("Gastos".to_string(), json_num(600.0)));
        assert_eq!(row[2], ("Ahorro Neto".to_string(), json_num(400.0)));
        assert_eq!(row[3], ("% Ahorro".to_string(), json_num(0.4)));
        // Sin tickets en julio ni en agosto del año anterior → comparación ausente, no 0%/infinito.
        assert_eq!(
            row[4],
            ("Ingresos (Periodo Anterior)".to_string(), Value::Null)
        );
        assert_eq!(row[7], ("Ingresos (Interanual)".to_string(), Value::Null));
    }

    #[test]
    fn ingresos_gastos_ahorro_compara_con_periodo_anterior_disponible() {
        let conn = conn_with_schema();
        seed_ticket_typed(&conn, "2026-07-10", 500.0, "Ingreso");
        seed_ticket_typed(&conn, "2026-07-15", 200.0, "Gasto");
        seed_ticket_typed(&conn, "2026-08-10", 1000.0, "Ingreso");
        seed_ticket_typed(&conn, "2026-08-15", 600.0, "Gasto");

        let report = get_report(
            &conn,
            "IngresosGastosAhorro",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let row = &report.table_data[0].0;
        assert_eq!(
            row[4],
            ("Ingresos (Periodo Anterior)".to_string(), json_num(500.0))
        );
        assert_eq!(
            row[5],
            ("Gastos (Periodo Anterior)".to_string(), json_num(200.0))
        );
        assert_eq!(
            row[6],
            (
                "Ahorro Neto (Periodo Anterior)".to_string(),
                json_num(300.0)
            )
        );
    }

    /// FR-011/research.md Decisión 4: una transferencia interna o la liquidación de una tarjeta
    /// nunca llegan a ser un `Ticket` (`bank_import.rs::confirm_one`) — sumar sobre `tickets` ya
    /// las excluye por construcción, sin necesitar ningún filtro adicional aquí. Este test cubre
    /// la mitad que sí le corresponde a este informe: solo cuenta tickets `Valid` por defecto.
    #[test]
    fn ingresos_gastos_ahorro_solo_cuenta_tickets_validos_por_defecto() {
        let conn = conn_with_schema();
        seed_ticket_typed(&conn, "2026-08-10", 1000.0, "Ingreso");
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('Pendiente', '2026-08-12', 300.0, 1, 'Completed', 'Pending', 'Ingreso', 'Manual')",
            [],
        )
        .unwrap();

        let report = get_report(
            &conn,
            "IngresosGastosAhorro",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let row = &report.table_data[0].0;
        assert_eq!(row[0], ("Ingresos".to_string(), json_num(1000.0)));
    }

    /// specs/041-common-report-filters (US3, T012): evolución temporal del gasto de una
    /// categoría — incluye su subárbol (una compra registrada bajo una subcategoría cuenta para
    /// la categoría padre filtrada).
    #[test]
    fn evolucion_categoria_agrupa_por_mes_e_incluye_subarbol() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO categories (id, name, parent_category_id) VALUES (1, 'Alimentación', NULL), (2, 'Lácteos', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name, category_id) VALUES (1, 'Leche', 2)",
            [],
        )
        .unwrap();
        let ticket_id = seed_valid_ticket(&conn, "2026-08-10", 10.0);
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, category, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 'Lácteos', 2, 5.0, 10.0, 0.1)",
            [ticket_id],
        )
        .unwrap();

        let report = get_report(
            &conn,
            "EvolucionCategoria",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                category_id: Some(1), // filtra por "Alimentación", la línea está en "Lácteos"
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(report.table_data.len(), 1);
        assert_eq!(
            report.table_data[0].0,
            vec![
                ("Periodo".to_string(), Value::from("2026-08")),
                ("Gasto Total".to_string(), json_num(10.0)),
                ("Tickets".to_string(), Value::from(1)),
            ]
        );
    }

    #[test]
    fn evolucion_categoria_sin_category_id_es_validation_error() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_report(
                &conn,
                "EvolucionCategoria",
                &ReportFilter {
                    from_date: Some("2026-08-01".into()),
                    to_date: Some("2026-08-31".into()),
                    ..Default::default()
                },
            ),
            Err(DomainError::Validation(_))
        ));
    }

    /// specs/041-common-report-filters (US3, T013): precio medio del mismo artículo comparado
    /// entre dos establecimientos.
    #[test]
    fn comparacion_precio_articulo_agrupa_por_establecimiento() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO providers (id, name) VALUES (1, 'Mercadona'), (2, 'Carrefour')",
            [],
        )
        .unwrap();

        let ticket_1 = seed_valid_ticket(&conn, "2026-08-10", 5.0);
        conn.execute(
            "UPDATE tickets SET provider_id = 1 WHERE id = ?1",
            [ticket_1],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 1, 1.0, 1.0, 0.1)",
            [ticket_1],
        )
        .unwrap();

        let ticket_2 = seed_valid_ticket(&conn, "2026-08-11", 12.0);
        conn.execute(
            "UPDATE tickets SET provider_id = 2 WHERE id = ?1",
            [ticket_2],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 1, 1.2, 1.2, 0.1)",
            [ticket_2],
        )
        .unwrap();

        let report = get_report(
            &conn,
            "ComparacionPrecioArticulo",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                generic_article_id: Some(1),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(report.table_data.len(), 2);
        let precio = |name: &str| {
            report
                .table_data
                .iter()
                .find(|r| r.0[0].1 == name)
                .unwrap()
                .0[1]
                .1
                .clone()
        };
        assert_eq!(precio("Mercadona"), json_num(1.0));
        assert_eq!(precio("Carrefour"), json_num(1.2));
    }

    /// specs/041-common-report-filters (US3, T014): gasto total, nº de compras, importe medio y
    /// desglose por categoría/artículo de un proveedor.
    #[test]
    fn informe_proveedor_calcula_totales_y_desglose() {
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
        conn.execute(
            "INSERT INTO providers (id, name) VALUES (1, 'Mercadona')",
            [],
        )
        .unwrap();

        let ticket_1 = seed_valid_ticket(&conn, "2026-08-10", 10.0);
        conn.execute(
            "UPDATE tickets SET provider_id = 1 WHERE id = ?1",
            [ticket_1],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 2, 5.0, 10.0, 0.1)",
            [ticket_1],
        )
        .unwrap();

        let ticket_2 = seed_valid_ticket(&conn, "2026-08-15", 20.0);
        conn.execute(
            "UPDATE tickets SET provider_id = 1 WHERE id = ?1",
            [ticket_2],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit_price, line_total, vat_rate) \
             VALUES (?1, 'leche', 'Leche', 4, 5.0, 20.0, 0.1)",
            [ticket_2],
        )
        .unwrap();

        let report = get_report(
            &conn,
            "InformeProveedor",
            &ReportFilter {
                from_date: Some("2026-08-01".into()),
                to_date: Some("2026-08-31".into()),
                provider_id: Some(1),
                ..Default::default()
            },
        )
        .unwrap();

        let resumen = &report.chart_data[0];
        assert_eq!(resumen.name, "Resumen");
        assert_eq!(resumen.points[0].value, 30.0); // Gasto Total
        assert_eq!(resumen.points[1].value, 2.0); // Nº Compras
        assert_eq!(resumen.points[2].value, 15.0); // Importe Medio

        assert_eq!(report.table_data.len(), 1);
        assert_eq!(
            report.table_data[0].0,
            vec![
                ("Categoría".to_string(), Value::from("Alimentación")),
                ("Artículo".to_string(), Value::from("Leche")),
                ("Importe Total".to_string(), json_num(30.0)),
                ("Cantidad".to_string(), json_num(6.0)),
            ]
        );
    }

    #[test]
    fn informe_proveedor_sin_provider_id_es_validation_error() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_report(
                &conn,
                "InformeProveedor",
                &ReportFilter {
                    from_date: Some("2026-08-01".into()),
                    to_date: Some("2026-08-31".into()),
                    ..Default::default()
                },
            ),
            Err(DomainError::Validation(_))
        ));
    }
}
