//! `specs/042-personal-price-index`: evolución de precios e IPC personal — distingue evolución
//! del gasto (importe total) de evolución de precio (precio unitario normalizado), y agrega un
//! índice tipo Laspeyres de la cesta realmente consumida. Mismo espíritu que
//! `domain::reports`/`domain::recurring_expenses` (specs/026/041): solo lectura, sin tabla propia
//! salvo el periodo base del índice (2 claves en `settings`, ya existente), recalculado en cada
//! consulta a partir de los tickets reales — ver research.md para las decisiones de diseño.

use crate::domain::reports;
use crate::domain::settings;
use crate::domain::tickets::DomainError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// research.md Decisión 1: familia de unidad de una línea, derivada directamente del vocabulario
/// fijo y cerrado que ya usa `ticket_lines.unit` (`vision_processing.rs`: `"U."|"Kg"|"g"|"L"|
/// "ml"|"m"`) — sin ninguna columna de catálogo nueva.
#[derive(Debug, PartialEq, Eq, Hash, Clone, Copy)]
pub enum UnitFamily {
    Mass,
    Volume,
    Length,
    Count,
}

impl UnitFamily {
    /// Nombre de la unidad canónica de esta familia — la que se muestra al usuario.
    pub fn canonical_unit(self) -> &'static str {
        match self {
            UnitFamily::Mass => "Kg",
            UnitFamily::Volume => "L",
            UnitFamily::Length => "m",
            UnitFamily::Count => "U.",
        }
    }
}

/// Resultado puro de normalizar cantidad+unidad+importe de una línea (research.md Decisión 1) —
/// sin contexto de ticket/proveedor, eso lo añade `fetch_normalized_lines` alrededor de esto.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct UnitConversion {
    pub unit_family: UnitFamily,
    pub normalized_quantity: f64,
    pub unit_price_normalized: f64,
}

/// FR-003: `None` si `unit` no es uno de los reconocidos, está ausente, o `quantity <= 0` — nunca
/// se inventa un precio unitario aproximado. Factores de conversión de research.md Decisión 1:
/// `g→Kg` y `ml→L` dividen entre 1000; `Kg`/`L`/`m`/`U.` ya son su propia unidad canónica.
pub fn normalize_line(
    quantity: f64,
    unit: Option<&str>,
    line_total: f64,
) -> Option<UnitConversion> {
    if quantity <= 0.0 {
        return None;
    }
    let (unit_family, factor) = match unit? {
        "Kg" => (UnitFamily::Mass, 1.0),
        "g" => (UnitFamily::Mass, 1.0 / 1000.0),
        "L" => (UnitFamily::Volume, 1.0),
        "ml" => (UnitFamily::Volume, 1.0 / 1000.0),
        "m" => (UnitFamily::Length, 1.0),
        "U." => (UnitFamily::Count, 1.0),
        _ => return None,
    };
    let normalized_quantity = quantity * factor;
    Some(UnitConversion {
        unit_family,
        normalized_quantity,
        unit_price_normalized: line_total / normalized_quantity,
    })
}

/// Línea normalizada con su contexto de ticket — lo que consumen el resto de funciones de este
/// módulo (evolución, descomposición, comparación de establecimientos).
#[derive(Debug, Clone)]
pub struct NormalizedLine {
    pub ticket_id: i64,
    pub ticket_date: String,
    pub provider_id: Option<i64>,
    pub location_id: Option<i64>,
    pub unit_family: UnitFamily,
    pub normalized_quantity: f64,
    pub unit_price_normalized: f64,
}

/// Consulta base reutilizada por evolución (T004), descomposición (T008) y comparación de
/// establecimientos (T018) — líneas de un artículo genérico en un rango de fechas, ya separadas
/// entre normalizables y excluidas (FR-003). Mismo criterio `validation_status = 'Valid'` que el
/// resto de `domain::reports`.
type RawLineRow = (
    f64,
    Option<String>,
    f64,
    i64,
    String,
    Option<i64>,
    Option<i64>,
);

pub fn fetch_normalized_lines(
    conn: &Connection,
    generic_article_id: i64,
    from: &str,
    to: &str,
) -> Result<(Vec<NormalizedLine>, i64), DomainError> {
    let mut stmt = conn.prepare(
        "SELECT tl.quantity, tl.unit, tl.line_total, t.id, t.ticket_date, t.provider_id, t.location_id \
         FROM ticket_lines tl \
         JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = 'Valid' \
         JOIN generic_articles ga ON ga.name = tl.generic_article \
         WHERE ga.id = ?1 AND t.ticket_date >= ?2 AND t.ticket_date <= ?3",
    )?;
    let rows: Vec<RawLineRow> = stmt
        .query_map(rusqlite::params![generic_article_id, from, to], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;

    let mut valid = Vec::new();
    let mut excluded_count = 0i64;
    for (quantity, unit, line_total, ticket_id, ticket_date, provider_id, location_id) in rows {
        match normalize_line(quantity, unit.as_deref(), line_total) {
            Some(conv) => valid.push(NormalizedLine {
                ticket_id,
                ticket_date,
                provider_id,
                location_id,
                unit_family: conv.unit_family,
                normalized_quantity: conv.normalized_quantity,
                unit_price_normalized: conv.unit_price_normalized,
            }),
            None => excluded_count += 1,
        }
    }
    Ok((valid, excluded_count))
}

/// specs/042-personal-price-index (US1, FR-004): un punto de la evolución de precio de un
/// artículo — el precio unitario normalizado de una compra concreta, no su importe de línea.
#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PricePoint {
    pub ticket_id: i64,
    pub date: String,
    pub unit_price_normalized: f64,
    pub unit_family: String,
    pub provider_id: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ArticlePriceEvolution {
    pub generic_article_id: i64,
    pub points: Vec<PricePoint>,
    pub min_price: Option<f64>,
    pub avg_price: Option<f64>,
    pub max_price: Option<f64>,
    pub last_price: Option<f64>,
    /// FR-003: nº de líneas de ese artículo en el rango que no se pudieron normalizar.
    pub excluded_lines_count: i64,
}

/// specs/042-personal-price-index (US1, FR-002/FR-004): evolución del precio unitario
/// normalizado de un artículo genérico, con mínimo/media/máximo/último — `None` en los 4 si no
/// hay ninguna línea normalizable (nunca `0.0`, que se confundiría con un precio real).
pub fn article_price_evolution(
    conn: &Connection,
    generic_article_id: i64,
    from: &str,
    to: &str,
) -> Result<ArticlePriceEvolution, DomainError> {
    let (mut lines, excluded_lines_count) =
        fetch_normalized_lines(conn, generic_article_id, from, to)?;
    lines.sort_by(|a, b| {
        a.ticket_date
            .cmp(&b.ticket_date)
            .then(a.ticket_id.cmp(&b.ticket_id))
    });

    let points: Vec<PricePoint> = lines
        .iter()
        .map(|l| PricePoint {
            ticket_id: l.ticket_id,
            date: l.ticket_date.clone(),
            unit_price_normalized: l.unit_price_normalized,
            unit_family: l.unit_family.canonical_unit().to_string(),
            provider_id: l.provider_id,
        })
        .collect();

    let prices: Vec<f64> = lines.iter().map(|l| l.unit_price_normalized).collect();
    let (min_price, avg_price, max_price, last_price) = if prices.is_empty() {
        (None, None, None, None)
    } else {
        let min = prices.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = prices.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let avg = prices.iter().sum::<f64>() / prices.len() as f64;
        (Some(min), Some(avg), Some(max), prices.last().copied())
    };

    Ok(ArticlePriceEvolution {
        generic_article_id,
        points,
        min_price,
        avg_price,
        max_price,
        last_price,
        excluded_lines_count,
    })
}

/// specs/042-personal-price-index (US2, FR-005/FR-006): cuánto del cambio de gasto de un
/// artículo entre dos periodos se explica por precio y cuánto por cantidad (research.md
/// Decisión 2, método del punto medio).
#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ArticleSpendDecomposition {
    pub generic_article_id: i64,
    pub spend_period_1: f64,
    pub spend_period_2: f64,
    pub price_effect: f64,
    pub quantity_effect: f64,
    /// true si el artículo solo tiene datos normalizables válidos en uno de los dos periodos (o
    /// en ninguno) — no hay cantidad/precio comparable, todo el cambio es "cambio de hábitos".
    pub habits_only: bool,
}

fn total_spend(lines: &[NormalizedLine]) -> f64 {
    lines
        .iter()
        .map(|l| l.unit_price_normalized * l.normalized_quantity)
        .sum()
}

/// Edge Cases: dos variantes del mismo artículo con unidades de medida distintas (a veces por
/// peso, a veces por unidad) no deben mezclarse en un único precio/cantidad incoherente — la
/// familia dominante es la que acumula más gasto en ese periodo.
fn dominant_family(lines: &[NormalizedLine]) -> Option<UnitFamily> {
    let mut totals: std::collections::HashMap<UnitFamily, f64> = std::collections::HashMap::new();
    for l in lines {
        *totals.entry(l.unit_family).or_insert(0.0) +=
            l.unit_price_normalized * l.normalized_quantity;
    }
    totals
        .into_iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(family, _)| family)
}

/// specs/042-personal-price-index (US2, T008): descompone el cambio de gasto de un artículo
/// entre dos periodos (research.md Decisión 2) — `spend_period_1`/`spend_period_2` son el gasto
/// total real (todas las líneas normalizables, cualquier familia); `price_effect`/
/// `quantity_effect` solo se calculan cuando ambos periodos comparten una familia de unidad
/// dominante (si no, `habits_only`).
pub fn decompose_article_spend(
    conn: &Connection,
    generic_article_id: i64,
    period1: (&str, &str),
    period2: (&str, &str),
) -> Result<ArticleSpendDecomposition, DomainError> {
    let (lines1, _) = fetch_normalized_lines(conn, generic_article_id, period1.0, period1.1)?;
    let (lines2, _) = fetch_normalized_lines(conn, generic_article_id, period2.0, period2.1)?;

    let spend_period_1 = total_spend(&lines1);
    let spend_period_2 = total_spend(&lines2);

    let (price_effect, quantity_effect, habits_only) =
        match (dominant_family(&lines1), dominant_family(&lines2)) {
            (Some(f1), Some(f2)) if f1 == f2 => {
                let qty1: f64 = lines1
                    .iter()
                    .filter(|l| l.unit_family == f1)
                    .map(|l| l.normalized_quantity)
                    .sum();
                let qty2: f64 = lines2
                    .iter()
                    .filter(|l| l.unit_family == f1)
                    .map(|l| l.normalized_quantity)
                    .sum();
                if qty1 <= 0.0 || qty2 <= 0.0 {
                    (0.0, 0.0, true)
                } else {
                    let spend1: f64 = lines1
                        .iter()
                        .filter(|l| l.unit_family == f1)
                        .map(|l| l.unit_price_normalized * l.normalized_quantity)
                        .sum();
                    let spend2: f64 = lines2
                        .iter()
                        .filter(|l| l.unit_family == f1)
                        .map(|l| l.unit_price_normalized * l.normalized_quantity)
                        .sum();
                    let p0 = spend1 / qty1;
                    let p1 = spend2 / qty2;
                    // research.md Decisión 2: método del punto medio, exacto y simétrico.
                    let price_effect = (p1 - p0) * (qty1 + qty2) / 2.0;
                    let quantity_effect = (qty2 - qty1) * (p0 + p1) / 2.0;
                    (price_effect, quantity_effect, false)
                }
            }
            _ => (0.0, 0.0, true),
        };

    Ok(ArticleSpendDecomposition {
        generic_article_id,
        spend_period_1,
        spend_period_2,
        price_effect,
        quantity_effect,
        habits_only,
    })
}

/// Mismo algoritmo que `reports::resolve_category_subtree_names` (specs/041) pero devolviendo
/// los propios `id` en vez de nombres — `generic_articles.category_id` es una FK real (a
/// diferencia de `ticket_lines.category`, texto libre), así que aquí hace falta el id, no el
/// nombre. Se duplica la pequeña recorrida BFS en vez de forzar una vuelta id→nombre→id contra la
/// función existente (con nombres duplicados entre categorías distintas sería una vuelta con
/// pérdida) — mismo espíritu del Principio VII, cambio mínimo sin acoplar dos formas distintas.
fn resolve_category_subtree_ids(
    conn: &Connection,
    category_id: i64,
) -> Result<Vec<i64>, DomainError> {
    use rusqlite::OptionalExtension;
    let mut ids = Vec::new();
    let mut frontier = vec![category_id];
    while let Some(id) = frontier.pop() {
        let exists: Option<i64> = conn
            .query_row("SELECT id FROM categories WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(id) = exists else { continue };
        ids.push(id);

        let mut stmt = conn.prepare("SELECT id FROM categories WHERE parent_category_id = ?1")?;
        let children: Vec<i64> = stmt
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        frontier.extend(children);
    }
    Ok(ids)
}

/// specs/042-personal-price-index (US2, T009, escenario 3): descompone el cambio de gasto de una
/// categoría (y su subárbol) entre dos periodos, agregando T008 sobre cada artículo genérico de
/// esa categoría. El gasto de artículos `habits_only` (nuevo o discontinuado en alguno de los dos
/// periodos) se suma aparte, a `habits_effect` — nunca se reparte entre precio y cantidad.
#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CategorySpendDecomposition {
    pub category_id: i64,
    pub spend_period_1: f64,
    pub spend_period_2: f64,
    pub price_effect: f64,
    pub quantity_effect: f64,
    pub habits_effect: f64,
    pub articles: Vec<ArticleSpendDecomposition>,
}

pub fn decompose_category_spend(
    conn: &Connection,
    category_id: i64,
    period1: (&str, &str),
    period2: (&str, &str),
) -> Result<CategorySpendDecomposition, DomainError> {
    let category_ids = resolve_category_subtree_ids(conn, category_id)?;
    let placeholders = category_ids
        .iter()
        .map(|_| "?")
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!("SELECT id FROM generic_articles WHERE category_id IN ({placeholders})");
    let mut stmt = conn.prepare(&sql)?;
    let generic_article_ids: Vec<i64> = stmt
        .query_map(rusqlite::params_from_iter(category_ids.iter()), |row| {
            row.get(0)
        })?
        .collect::<Result<_, _>>()?;

    let mut spend_period_1 = 0.0;
    let mut spend_period_2 = 0.0;
    let mut price_effect = 0.0;
    let mut quantity_effect = 0.0;
    let mut habits_effect = 0.0;
    let mut articles = Vec::new();

    for generic_article_id in generic_article_ids {
        let d = decompose_article_spend(conn, generic_article_id, period1, period2)?;
        spend_period_1 += d.spend_period_1;
        spend_period_2 += d.spend_period_2;
        if d.habits_only {
            habits_effect += d.spend_period_2 - d.spend_period_1;
        } else {
            price_effect += d.price_effect;
            quantity_effect += d.quantity_effect;
        }
        articles.push(d);
    }

    Ok(CategorySpendDecomposition {
        category_id,
        spend_period_1,
        spend_period_2,
        price_effect,
        quantity_effect,
        habits_effect,
        articles,
    })
}

const SETTINGS_KEY_BASE_FROM: &str = "PriceIndex:BaseFromDate";
const SETTINGS_KEY_BASE_TO: &str = "PriceIndex:BaseToDate";

/// specs/042-personal-price-index (US3, research.md Decisión 3): periodo base fijo del IPC
/// personal — 2 claves en la tabla `settings` ya existente (Principio VI), no una tabla nueva.
#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct PriceIndexSettings {
    pub base_from_date: Option<String>,
    pub base_to_date: Option<String>,
}

/// `None` en ambos campos si el periodo base todavía no se ha configurado (FR-007a).
pub fn get_price_index_settings(conn: &Connection) -> Result<PriceIndexSettings, DomainError> {
    Ok(PriceIndexSettings {
        base_from_date: settings::get_one(conn, SETTINGS_KEY_BASE_FROM)?,
        base_to_date: settings::get_one(conn, SETTINGS_KEY_BASE_TO)?,
    })
}

pub fn set_price_index_settings(
    conn: &Connection,
    new_settings: PriceIndexSettings,
) -> Result<PriceIndexSettings, DomainError> {
    let mut items = Vec::new();
    if let Some(v) = &new_settings.base_from_date {
        items.push(settings::SettingItem {
            key: SETTINGS_KEY_BASE_FROM.to_string(),
            value: v.clone(),
            updated_at: None,
        });
    }
    if let Some(v) = &new_settings.base_to_date {
        items.push(settings::SettingItem {
            key: SETTINGS_KEY_BASE_TO.to_string(),
            value: v.clone(),
            updated_at: None,
        });
    }
    settings::set_many(conn, settings::SettingsPayload { settings: items })?;
    get_price_index_settings(conn)
}

/// Una posición de la cesta base — artículo, familia de unidad dominante en el periodo base, y
/// su cantidad/precio de referencia (`q_i,0`/`p_i,0`, research.md Decisión 3).
struct BasketPosition {
    generic_article_id: i64,
    label: String,
    category_id: Option<i64>,
    unit_family: UnitFamily,
    base_quantity: f64,
    base_price: f64,
}

fn fetch_base_basket(
    conn: &Connection,
    base_from: &str,
    base_to: &str,
) -> Result<Vec<BasketPosition>, DomainError> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT ga.id, ga.name, ga.category_id \
         FROM ticket_lines tl \
         JOIN tickets t ON t.id = tl.ticket_id AND t.validation_status = 'Valid' \
         JOIN generic_articles ga ON ga.name = tl.generic_article \
         WHERE t.ticket_date >= ?1 AND t.ticket_date <= ?2",
    )?;
    let articles: Vec<(i64, String, Option<i64>)> = stmt
        .query_map(rusqlite::params![base_from, base_to], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<Result<_, _>>()?;

    let mut basket = Vec::new();
    for (generic_article_id, label, category_id) in articles {
        let (lines, _) = fetch_normalized_lines(conn, generic_article_id, base_from, base_to)?;
        let Some(unit_family) = dominant_family(&lines) else {
            continue;
        };
        let base_quantity: f64 = lines
            .iter()
            .filter(|l| l.unit_family == unit_family)
            .map(|l| l.normalized_quantity)
            .sum();
        let spend: f64 = lines
            .iter()
            .filter(|l| l.unit_family == unit_family)
            .map(|l| l.unit_price_normalized * l.normalized_quantity)
            .sum();
        if base_quantity > 0.0 {
            basket.push(BasketPosition {
                generic_article_id,
                label,
                category_id,
                unit_family,
                base_quantity,
                base_price: spend / base_quantity,
            });
        }
    }
    Ok(basket)
}

fn day_after(date: &str) -> Result<String, DomainError> {
    let d = reports::parse_iso_date(date)?;
    let next = d + time::Duration::days(1);
    Ok(format!(
        "{:04}-{:02}-{:02}",
        next.year(),
        next.month() as u8,
        next.day()
    ))
}

/// research.md Decisión 4: candidato a sustituto de un artículo de la cesta base — misma
/// `category_id`, sin compras en el periodo base (genuinamente nuevo), con la aparición más
/// próxima en el tiempo tras el fin del periodo base. `(id, nombre, fecha de esa aparición,
/// precio unitario normalizado en esa aparición)` — la fecha y el precio son `t*`/`p_sustituto,t*`
/// del empalme.
fn find_substitute(
    conn: &Connection,
    category_id: i64,
    exclude_ids: &[i64],
    base_from: &str,
    base_to: &str,
    period_to: &str,
) -> Result<Option<(i64, String, String, f64)>, DomainError> {
    let mut stmt = conn.prepare("SELECT id, name FROM generic_articles WHERE category_id = ?1")?;
    let candidates: Vec<(i64, String)> = stmt
        .query_map([category_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;

    let search_from = day_after(base_to)?;
    let mut best: Option<(i64, String, String, f64)> = None;
    for (cand_id, cand_label) in candidates {
        if exclude_ids.contains(&cand_id) {
            continue;
        }
        let (base_lines, _) = fetch_normalized_lines(conn, cand_id, base_from, base_to)?;
        if !base_lines.is_empty() {
            continue;
        }
        let (post_lines, _) = fetch_normalized_lines(conn, cand_id, &search_from, period_to)?;
        let Some(first) = post_lines
            .iter()
            .min_by(|a, b| a.ticket_date.cmp(&b.ticket_date))
        else {
            continue;
        };
        let better = match &best {
            None => true,
            Some((_, _, date, _)) => &first.ticket_date < date,
        };
        if better {
            best = Some((
                cand_id,
                cand_label,
                first.ticket_date.clone(),
                first.unit_price_normalized,
            ));
        }
    }
    Ok(best)
}

/// specs/042-personal-price-index (US3, FR-014/FR-015): una posición de la cesta base sustituida
/// por otro artículo de la misma familia/categoría desde `effectiveDate`.
#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BasketSubstitution {
    pub from_article_id: i64,
    pub to_article_id: i64,
    pub effective_date: String,
}

/// specs/042-personal-price-index (US3, FR-008): cuánto explica un artículo del cambio del
/// índice — `contribution_to_change` es la variación en € de su posición respecto al periodo
/// base (positiva = sube el índice, negativa = lo baja); `Σ contribution_to_change` de todos los
/// contribuyentes reproduce exactamente `numerador - denominador` del índice.
#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct IndexContributor {
    pub generic_article_id: i64,
    pub label: String,
    pub base_weight: f64,
    pub contribution_to_change: f64,
    pub substitution: Option<BasketSubstitution>,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PersonalPriceIndex {
    pub base_from_date: String,
    pub base_to_date: String,
    pub period_from: String,
    pub period_to: String,
    pub index_value: f64,
    pub contributors: Vec<IndexContributor>,
}

/// specs/042-personal-price-index (US3, research.md Decisiones 3 y 4): IPC Laspeyres del periodo
/// que contiene `to_date` (día 1 de ese mes hasta `to_date`), valorando la cesta fija del periodo
/// base a los precios normalizados vigentes.
pub fn compute_personal_ipc(
    conn: &Connection,
    to_date: &str,
) -> Result<PersonalPriceIndex, DomainError> {
    let index_settings = get_price_index_settings(conn)?;
    let (base_from_date, base_to_date) =
        match (index_settings.base_from_date, index_settings.base_to_date) {
            (Some(f), Some(t)) => (f, t),
            _ => {
                return Err(DomainError::Validation(
                    "Configura primero el periodo base del IPC personal".to_string(),
                ))
            }
        };

    let to_date_parsed = reports::parse_iso_date(to_date)?;
    let period_from = format!(
        "{:04}-{:02}-01",
        to_date_parsed.year(),
        to_date_parsed.month() as u8
    );
    let period_to = to_date.to_string();

    let basket = fetch_base_basket(conn, &base_from_date, &base_to_date)?;
    let denominator: f64 = basket.iter().map(|p| p.base_quantity * p.base_price).sum();
    if denominator <= 0.0 {
        return Err(DomainError::Validation(
            "La cesta del periodo base está vacía — no hay compras normalizables en ese rango"
                .to_string(),
        ));
    }
    let basket_ids: Vec<i64> = basket.iter().map(|p| p.generic_article_id).collect();

    let mut numerator = 0.0;
    let mut contributors = Vec::new();

    for position in &basket {
        let base_value = position.base_quantity * position.base_price;
        let base_weight = base_value / denominator * 100.0;

        let (lines_t, _) =
            fetch_normalized_lines(conn, position.generic_article_id, &period_from, &period_to)?;
        let qty_t: f64 = lines_t
            .iter()
            .filter(|l| l.unit_family == position.unit_family)
            .map(|l| l.normalized_quantity)
            .sum();

        let (contribution, substitution) = if qty_t > 0.0 {
            let spend_t: f64 = lines_t
                .iter()
                .filter(|l| l.unit_family == position.unit_family)
                .map(|l| l.unit_price_normalized * l.normalized_quantity)
                .sum();
            (spend_t / qty_t * position.base_quantity, None)
        } else if let Some(category_id) = position.category_id {
            match find_substitute(
                conn,
                category_id,
                &basket_ids,
                &base_from_date,
                &base_to_date,
                &period_to,
            )? {
                Some((sub_id, _sub_label, effective_date, link_price)) if link_price > 0.0 => {
                    let (sub_lines_t, _) =
                        fetch_normalized_lines(conn, sub_id, &period_from, &period_to)?;
                    match dominant_family(&sub_lines_t) {
                        Some(sub_family) => {
                            let sub_qty_t: f64 = sub_lines_t
                                .iter()
                                .filter(|l| l.unit_family == sub_family)
                                .map(|l| l.normalized_quantity)
                                .sum();
                            let sub_spend_t: f64 = sub_lines_t
                                .iter()
                                .filter(|l| l.unit_family == sub_family)
                                .map(|l| l.unit_price_normalized * l.normalized_quantity)
                                .sum();
                            if sub_qty_t > 0.0 {
                                let sub_price_t = sub_spend_t / sub_qty_t;
                                // research.md Decisión 4: empalme — variación relativa del
                                // sustituto desde el punto de sustitución, no su precio absoluto.
                                (
                                    base_value * (sub_price_t / link_price),
                                    Some(BasketSubstitution {
                                        from_article_id: position.generic_article_id,
                                        to_article_id: sub_id,
                                        effective_date,
                                    }),
                                )
                            } else {
                                (0.0, None)
                            }
                        }
                        None => (0.0, None),
                    }
                }
                _ => (0.0, None),
            }
        } else {
            (0.0, None)
        };

        numerator += contribution;
        contributors.push(IndexContributor {
            generic_article_id: position.generic_article_id,
            label: position.label.clone(),
            base_weight,
            contribution_to_change: contribution - base_value,
            substitution,
        });
    }

    contributors.sort_by(|a, b| {
        b.contribution_to_change
            .abs()
            .partial_cmp(&a.contribution_to_change.abs())
            .unwrap()
    });

    Ok(PersonalPriceIndex {
        base_from_date,
        base_to_date,
        period_from,
        period_to,
        index_value: 100.0 * numerator / denominator,
        contributors,
    })
}

/// specs/042-personal-price-index (US4, FR-010): precio de un artículo en un establecimiento
/// concreto — ubicación si el ticket la tiene, si no el proveedor (mismo criterio que
/// `reports::comparacion_precio_articulo` de specs/041, research.md Decisión 5: coexisten, esta
/// versión normaliza de verdad la unidad en vez de dividir el importe de línea sin más).
#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EstablishmentPrice {
    pub label: String,
    pub unit_price_normalized: f64,
    pub unit_family: String,
    pub occurrences: i64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EstablishmentPriceComparison {
    pub generic_article_id: i64,
    pub establishments: Vec<EstablishmentPrice>,
    pub excluded_lines_count: i64,
}

fn establishment_label(
    conn: &Connection,
    provider_id: Option<i64>,
    location_id: Option<i64>,
) -> Result<String, DomainError> {
    use rusqlite::OptionalExtension;
    if let Some(loc_id) = location_id {
        let name: Option<String> = conn
            .query_row("SELECT name FROM locations WHERE id = ?1", [loc_id], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(name) = name {
            return Ok(name);
        }
    }
    if let Some(prov_id) = provider_id {
        let name: Option<String> = conn
            .query_row("SELECT name FROM providers WHERE id = ?1", [prov_id], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(name) = name {
            return Ok(name);
        }
    }
    Ok("Sin establecimiento".to_string())
}

/// Edge Cases: dos variantes del mismo artículo con familias de unidad distintas no se mezclan
/// en un único precio incoherente — se compara solo la familia dominante del artículo en el
/// rango (mismo criterio que `dominant_family` usa en T008/T014).
pub fn compare_establishment_prices(
    conn: &Connection,
    generic_article_id: i64,
    from: &str,
    to: &str,
) -> Result<EstablishmentPriceComparison, DomainError> {
    let (lines, excluded_lines_count) = fetch_normalized_lines(conn, generic_article_id, from, to)?;
    let Some(family) = dominant_family(&lines) else {
        return Ok(EstablishmentPriceComparison {
            generic_article_id,
            establishments: Vec::new(),
            excluded_lines_count,
        });
    };

    let mut groups: std::collections::BTreeMap<(Option<i64>, Option<i64>), Vec<&NormalizedLine>> =
        std::collections::BTreeMap::new();
    for line in lines.iter().filter(|l| l.unit_family == family) {
        groups
            .entry((line.provider_id, line.location_id))
            .or_default()
            .push(line);
    }

    let mut establishments = Vec::new();
    for ((provider_id, location_id), group_lines) in groups {
        let qty: f64 = group_lines.iter().map(|l| l.normalized_quantity).sum();
        if qty <= 0.0 {
            continue;
        }
        let spend: f64 = group_lines
            .iter()
            .map(|l| l.unit_price_normalized * l.normalized_quantity)
            .sum();
        establishments.push(EstablishmentPrice {
            label: establishment_label(conn, provider_id, location_id)?,
            unit_price_normalized: spend / qty,
            unit_family: family.canonical_unit().to_string(),
            occurrences: group_lines.len() as i64,
        });
    }
    establishments.sort_by(|a, b| {
        a.unit_price_normalized
            .partial_cmp(&b.unit_price_normalized)
            .unwrap()
    });

    Ok(EstablishmentPriceComparison {
        generic_article_id,
        establishments,
        excluded_lines_count,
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

    fn seed_ticket_with_line(
        conn: &Connection,
        date: &str,
        line_total: f64,
        quantity: f64,
        unit: Option<&str>,
        generic_article: &str,
        provider_id: Option<i64>,
    ) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method, provider_id) \
             VALUES ('T', ?1, ?2, 1, 'Completed', 'Valid', 'Gasto', 'Manual', ?3)",
            rusqlite::params![date, line_total, provider_id],
        )
        .unwrap();
        let ticket_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit, unit_price, line_total, vat_rate) \
             VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?5, 0.10)",
            rusqlite::params![ticket_id, generic_article, quantity, unit, line_total / quantity.max(1.0)],
        )
        .unwrap();
        // line_total real de la línea (independiente de unit_price*quantity, como en producción).
        conn.execute(
            "UPDATE ticket_lines SET line_total = ?1 WHERE ticket_id = ?2",
            rusqlite::params![line_total, ticket_id],
        )
        .unwrap();
        ticket_id
    }

    #[test]
    fn normalize_line_convierte_cada_familia() {
        // Kg: sin conversión.
        let kg = normalize_line(2.0, Some("Kg"), 10.0).unwrap();
        assert_eq!(kg.unit_family, UnitFamily::Mass);
        assert_eq!(kg.normalized_quantity, 2.0);
        assert_eq!(kg.unit_price_normalized, 5.0);

        // g -> Kg: ÷1000.
        let g = normalize_line(500.0, Some("g"), 2.5).unwrap();
        assert_eq!(g.unit_family, UnitFamily::Mass);
        assert_eq!(g.normalized_quantity, 0.5);
        assert_eq!(g.unit_price_normalized, 5.0);

        // ml -> L: ÷1000.
        let ml = normalize_line(250.0, Some("ml"), 1.0).unwrap();
        assert_eq!(ml.unit_family, UnitFamily::Volume);
        assert_eq!(ml.normalized_quantity, 0.25);
        assert_eq!(ml.unit_price_normalized, 4.0);

        // L: sin conversión.
        let l = normalize_line(1.5, Some("L"), 3.0).unwrap();
        assert_eq!(l.unit_family, UnitFamily::Volume);
        assert_eq!(l.unit_price_normalized, 2.0);

        // m: sin conversión.
        let m = normalize_line(2.0, Some("m"), 4.0).unwrap();
        assert_eq!(m.unit_family, UnitFamily::Length);
        assert_eq!(m.unit_price_normalized, 2.0);

        // U. (recuento/servicio): sin conversión — una sesión, quantity=1.
        let u = normalize_line(1.0, Some("U."), 12.99).unwrap();
        assert_eq!(u.unit_family, UnitFamily::Count);
        assert_eq!(u.unit_price_normalized, 12.99);
    }

    #[test]
    fn normalize_line_rechaza_unidad_desconocida_o_cantidad_invalida() {
        assert!(normalize_line(1.0, Some("docenas"), 10.0).is_none());
        assert!(normalize_line(1.0, None, 10.0).is_none());
        assert!(normalize_line(0.0, Some("Kg"), 10.0).is_none());
        assert!(normalize_line(-1.0, Some("Kg"), 10.0).is_none());
    }

    #[test]
    fn fetch_normalized_lines_separa_validas_de_excluidas() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        seed_ticket_with_line(
            &conn,
            "2026-08-10",
            1.20,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        seed_ticket_with_line(
            &conn,
            "2026-08-15",
            2.30,
            2.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        // Sin unidad reconocida — debe excluirse, no fallar.
        seed_ticket_with_line(&conn, "2026-08-20", 5.0, 1.0, None, "Leche entera", Some(1));

        let (valid, excluded) =
            fetch_normalized_lines(&conn, 1, "2026-08-01", "2026-08-31").unwrap();
        assert_eq!(valid.len(), 2);
        assert_eq!(excluded, 1);
        assert!(valid.iter().all(|l| l.unit_family == UnitFamily::Volume));
    }

    #[test]
    fn fetch_normalized_lines_rango_sin_datos_devuelve_vacio() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        let (valid, excluded) =
            fetch_normalized_lines(&conn, 1, "2026-08-01", "2026-08-31").unwrap();
        assert!(valid.is_empty());
        assert_eq!(excluded, 0);
    }

    /// specs/042-personal-price-index (US1, T004): evolución con precio unitario subiendo,
    /// min/media/máx/último calculados sobre el precio normalizado, no el importe de línea.
    #[test]
    fn article_price_evolution_calcula_min_media_max_ultimo() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        // 1L a 1.00€, luego 2L a 2.40€ (1.20€/L) — sube de precio.
        seed_ticket_with_line(
            &conn,
            "2026-08-01",
            1.00,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        seed_ticket_with_line(
            &conn,
            "2026-08-15",
            2.40,
            2.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );

        let evolution = article_price_evolution(&conn, 1, "2026-08-01", "2026-08-31").unwrap();
        assert_eq!(evolution.points.len(), 2);
        assert_eq!(evolution.min_price, Some(1.00));
        assert_eq!(evolution.max_price, Some(1.20));
        assert_eq!(evolution.avg_price, Some(1.10));
        assert_eq!(evolution.last_price, Some(1.20));
        assert_eq!(evolution.excluded_lines_count, 0);
        assert_eq!(evolution.points[0].unit_family, "L");
    }

    /// FR-003: sin ninguna línea normalizable, los 4 agregados son `None`, nunca `0.0`.
    #[test]
    fn article_price_evolution_sin_datos_validos_devuelve_none() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        seed_ticket_with_line(&conn, "2026-08-01", 5.0, 1.0, None, "Leche entera", Some(1));

        let evolution = article_price_evolution(&conn, 1, "2026-08-01", "2026-08-31").unwrap();
        assert!(evolution.points.is_empty());
        assert_eq!(evolution.min_price, None);
        assert_eq!(evolution.avg_price, None);
        assert_eq!(evolution.max_price, None);
        assert_eq!(evolution.last_price, None);
        assert_eq!(evolution.excluded_lines_count, 1);
    }

    /// specs/042-personal-price-index (US2, T008): doble cantidad al mismo precio unitario — el
    /// gasto sube pero no debe presentarse como subida de precio (FR-006).
    #[test]
    fn decompose_article_spend_doble_cantidad_mismo_precio_es_solo_cantidad() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        // Periodo 1: 1L a 1€/L. Periodo 2: 2L a 1€/L (mismo precio, doble cantidad).
        seed_ticket_with_line(
            &conn,
            "2026-07-10",
            1.0,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        seed_ticket_with_line(
            &conn,
            "2026-08-10",
            2.0,
            2.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );

        let d = decompose_article_spend(
            &conn,
            1,
            ("2026-07-01", "2026-07-31"),
            ("2026-08-01", "2026-08-31"),
        )
        .unwrap();
        assert!(!d.habits_only);
        assert!(
            d.price_effect.abs() < 1e-9,
            "price_effect = {}",
            d.price_effect
        );
        assert!(
            (d.quantity_effect - 1.0).abs() < 1e-9,
            "quantity_effect = {}",
            d.quantity_effect
        );
        assert_eq!(d.spend_period_1, 1.0);
        assert_eq!(d.spend_period_2, 2.0);
    }

    /// FR-005: misma cantidad, precio real distinto — todo el cambio es efecto-precio.
    #[test]
    fn decompose_article_spend_mismo_cantidad_distinto_precio_es_solo_precio() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        seed_ticket_with_line(
            &conn,
            "2026-07-10",
            1.0,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        seed_ticket_with_line(
            &conn,
            "2026-08-10",
            1.2,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );

        let d = decompose_article_spend(
            &conn,
            1,
            ("2026-07-01", "2026-07-31"),
            ("2026-08-01", "2026-08-31"),
        )
        .unwrap();
        assert!(!d.habits_only);
        assert!(
            (d.price_effect - 0.2).abs() < 1e-9,
            "price_effect = {}",
            d.price_effect
        );
        assert!(
            d.quantity_effect.abs() < 1e-9,
            "quantity_effect = {}",
            d.quantity_effect
        );
    }

    /// Edge Cases: un artículo nuevo que solo aparece en el periodo 2 → `habits_only`, no una
    /// variación de precio inventada partiendo de cero.
    #[test]
    fn decompose_article_spend_articulo_nuevo_es_habits_only() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        seed_ticket_with_line(
            &conn,
            "2026-08-10",
            1.2,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );

        let d = decompose_article_spend(
            &conn,
            1,
            ("2026-07-01", "2026-07-31"),
            ("2026-08-01", "2026-08-31"),
        )
        .unwrap();
        assert!(d.habits_only);
        assert_eq!(d.spend_period_1, 0.0);
        assert_eq!(d.spend_period_2, 1.2);
        assert_eq!(d.price_effect, 0.0);
        assert_eq!(d.quantity_effect, 0.0);
    }

    /// specs/042-personal-price-index (US2, T009, escenario 3): categoría con un artículo estable
    /// (mismo precio, cantidad estable) y uno nuevo en el periodo 2 — el gasto del nuevo va a
    /// `habits_effect`, no se mezcla con el efecto-precio del artículo estable.
    #[test]
    fn decompose_category_spend_separa_habits_effect_de_precio_y_cantidad() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO categories (id, name) VALUES (1, 'Alimentación')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name, category_id) VALUES (1, 'Leche entera', 1), (2, 'Pan de molde', 1)",
            [],
        )
        .unwrap();
        // Leche: mismo precio, misma cantidad en ambos periodos (sin efecto).
        seed_ticket_with_line(
            &conn,
            "2026-07-10",
            1.0,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        seed_ticket_with_line(
            &conn,
            "2026-08-10",
            1.0,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        // Pan: nuevo, solo aparece en el periodo 2.
        seed_ticket_with_line(
            &conn,
            "2026-08-15",
            1.80,
            1.0,
            Some("U."),
            "Pan de molde",
            Some(1),
        );

        let d = decompose_category_spend(
            &conn,
            1,
            ("2026-07-01", "2026-07-31"),
            ("2026-08-01", "2026-08-31"),
        )
        .unwrap();
        assert_eq!(d.spend_period_1, 1.0);
        assert_eq!(d.spend_period_2, 2.80);
        assert!(d.price_effect.abs() < 1e-9);
        assert!(d.quantity_effect.abs() < 1e-9);
        assert!((d.habits_effect - 1.80).abs() < 1e-9);
        assert_eq!(d.articles.len(), 2);
    }

    /// specs/042-personal-price-index (US3, T013): sin configurar, ambos campos `None`.
    #[test]
    fn price_index_settings_sin_configurar_devuelve_none() {
        let conn = conn_with_schema();
        let s = get_price_index_settings(&conn).unwrap();
        assert_eq!(s.base_from_date, None);
        assert_eq!(s.base_to_date, None);
    }

    #[test]
    fn price_index_settings_upsert_es_idempotente() {
        let conn = conn_with_schema();
        set_price_index_settings(
            &conn,
            PriceIndexSettings {
                base_from_date: Some("2026-07-01".into()),
                base_to_date: Some("2026-07-31".into()),
            },
        )
        .unwrap();
        let s = set_price_index_settings(
            &conn,
            PriceIndexSettings {
                base_from_date: Some("2026-06-01".into()),
                base_to_date: Some("2026-06-30".into()),
            },
        )
        .unwrap();
        assert_eq!(s.base_from_date, Some("2026-06-01".to_string()));
        assert_eq!(s.base_to_date, Some("2026-06-30".to_string()));
    }

    /// specs/042-personal-price-index (US3, T014): sin ninguna variación de precio real, el
    /// índice del periodo consultado vale exactamente 100 respecto al periodo base.
    #[test]
    fn compute_personal_ipc_sin_cambios_de_precio_es_100() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        set_price_index_settings(
            &conn,
            PriceIndexSettings {
                base_from_date: Some("2026-07-01".into()),
                base_to_date: Some("2026-07-31".into()),
            },
        )
        .unwrap();
        seed_ticket_with_line(
            &conn,
            "2026-07-10",
            1.0,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        seed_ticket_with_line(
            &conn,
            "2026-08-10",
            1.0,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );

        let ipc = compute_personal_ipc(&conn, "2026-08-31").unwrap();
        assert!(
            (ipc.index_value - 100.0).abs() < 1e-9,
            "index = {}",
            ipc.index_value
        );
        assert_eq!(ipc.base_from_date, "2026-07-01");
        assert_eq!(ipc.contributors.len(), 1);
    }

    /// FR-007/FR-008: una subida real de precio se refleja en el índice y en el contribuyente.
    #[test]
    fn compute_personal_ipc_refleja_subida_real_de_precio() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        set_price_index_settings(
            &conn,
            PriceIndexSettings {
                base_from_date: Some("2026-07-01".into()),
                base_to_date: Some("2026-07-31".into()),
            },
        )
        .unwrap();
        seed_ticket_with_line(
            &conn,
            "2026-07-10",
            1.0,
            1.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );
        // Sube a 1.20€/L en agosto.
        seed_ticket_with_line(
            &conn,
            "2026-08-10",
            2.40,
            2.0,
            Some("L"),
            "Leche entera",
            Some(1),
        );

        let ipc = compute_personal_ipc(&conn, "2026-08-31").unwrap();
        assert!(
            (ipc.index_value - 120.0).abs() < 1e-9,
            "index = {}",
            ipc.index_value
        );
        assert!((ipc.contributors[0].contribution_to_change - 0.2).abs() < 1e-9);
    }

    /// research.md Decisión 4: sustitución con empalme — el índice sigue la variación relativa
    /// del sustituto desde su punto de entrada, no salta a su precio absoluto.
    #[test]
    fn compute_personal_ipc_sustitucion_empalma_sin_salto_de_nivel() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO categories (id, name) VALUES (1, 'Bebidas')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name, category_id) VALUES (1, 'Marca A', 1), (2, 'Marca B', 1)",
            [],
        )
        .unwrap();
        set_price_index_settings(
            &conn,
            PriceIndexSettings {
                base_from_date: Some("2026-07-01".into()),
                base_to_date: Some("2026-07-31".into()),
            },
        )
        .unwrap();
        // Base: solo Marca A, 1L a 1€.
        seed_ticket_with_line(&conn, "2026-07-10", 1.0, 1.0, Some("L"), "Marca A", Some(1));
        // Marca A deja de comprarse. Marca B aparece en agosto (precio de enganche 1.0€/L)...
        seed_ticket_with_line(&conn, "2026-08-05", 1.0, 1.0, Some("L"), "Marca B", Some(1));
        // ...y sube a 1.1€/L en septiembre (el periodo que consultamos).
        seed_ticket_with_line(&conn, "2026-09-10", 1.1, 1.0, Some("L"), "Marca B", Some(1));

        let ipc = compute_personal_ipc(&conn, "2026-09-15").unwrap();
        // 1.1/1.0 de variación relativa del sustituto desde su enganche, no el 1.1€ absoluto
        // comparado sin más contra la Marca A original (que hubiera dado el mismo resultado aquí
        // por coincidencia de precios — el test real está en la sustitución quedando señalada).
        assert!(
            (ipc.index_value - 110.0).abs() < 1e-9,
            "index = {}",
            ipc.index_value
        );
        let sub = ipc.contributors[0].substitution.as_ref().unwrap();
        assert_eq!(sub.from_article_id, 1);
        assert_eq!(sub.to_article_id, 2);
        assert_eq!(sub.effective_date, "2026-08-05");
    }

    /// FR-007a: sin periodo base configurado, error explícito, nunca un índice por defecto.
    #[test]
    fn compute_personal_ipc_sin_periodo_base_es_error() {
        let conn = conn_with_schema();
        assert!(matches!(
            compute_personal_ipc(&conn, "2026-08-31"),
            Err(DomainError::Validation(_))
        ));
    }

    /// specs/042-personal-price-index (US4, T018): mismo artículo en 2 establecimientos con
    /// presentaciones de tamaño distinto — el precio ya normalizado por litro es comparable de
    /// verdad (mejora sobre la comparación sin normalizar de specs/041).
    #[test]
    fn compare_establishment_prices_normaliza_presentaciones_de_tamano_distinto() {
        let conn = conn_with_schema();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Refresco')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO providers (id, name) VALUES (1, 'Mercadona'), (2, 'Carrefour')",
            [],
        )
        .unwrap();
        // Mercadona: botella de 2L a 2.00€ (1.00€/L).
        seed_ticket_with_line(
            &conn,
            "2026-08-01",
            2.00,
            2.0,
            Some("L"),
            "Refresco",
            Some(1),
        );
        // Carrefour: pack de 6x330ml (1980ml) a 2.376€ (1.20€/L).
        seed_ticket_with_line(
            &conn,
            "2026-08-05",
            2.376,
            1980.0,
            Some("ml"),
            "Refresco",
            Some(2),
        );

        let comparison =
            compare_establishment_prices(&conn, 1, "2026-08-01", "2026-08-31").unwrap();
        assert_eq!(comparison.establishments.len(), 2);
        let mercadona = comparison
            .establishments
            .iter()
            .find(|e| e.label == "Mercadona")
            .unwrap();
        let carrefour = comparison
            .establishments
            .iter()
            .find(|e| e.label == "Carrefour")
            .unwrap();
        assert!((mercadona.unit_price_normalized - 1.00).abs() < 1e-9);
        assert!((carrefour.unit_price_normalized - 1.20).abs() < 1e-9);
        assert_eq!(mercadona.unit_family, "L");
    }
}
