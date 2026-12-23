//! Semillas de datos (`specs/027-agent-seed-data`, `odd/tasks/065-seed-options.md`):
//!
//! - **Base** (`seed_base_if_empty`): categorías, artículos genéricos (con enriquecimiento
//!   idempotente), equivalencias y prompts MCP de fábrica. Se carga solo en el primer arranque y
//!   bajo demanda; cada paso es independientemente idempotente.
//! - **Demo** (`seed_demo`): miembros de ejemplo, bancos y cuentas, proveedores, locales y
//!   tickets de ejemplo con líneas y reparto. Solo bajo demanda y protegida por la clave
//!   `demo_loaded` de `agent_meta`.
//! - **Reinicio** (`reset_keep_admin`): borra todos los datos salvo el administrador.

use rusqlite::Connection;
use std::collections::BTreeMap;

/// Recuento de filas insertadas por tabla.
pub type InsertedCounts = BTreeMap<&'static str, i64>;

/// Clave de `agent_meta` que marca la semilla de demostración como cargada.
pub const DEMO_LOADED_KEY: &str = "demo_loaded";

/// La semilla de demostración ya está cargada (se traduce a 409 en la capa de dominio).
#[derive(Debug)]
pub struct DemoAlreadyLoaded;

impl std::fmt::Display for DemoAlreadyLoaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Los datos de ejemplo ya están cargados")
    }
}

impl std::error::Error for DemoAlreadyLoaded {}

const BASE_TABLES: &[&str] = &[
    "categories",
    "generic_articles",
    "article_equivalences",
    "mcp_prompts",
];
const DEMO_TABLES: &[&str] = &[
    "members",
    "banks",
    "bank_accounts",
    "bank_account_members",
    "providers",
    "locations",
    "tickets",
    "ticket_lines",
    "expense_splits",
    "contribution_splits",
    "bank_statement_imports",
    "bank_statement_records",
];

/// Tablas de datos que vacía `reset_keep_admin`, en orden hijo → padre (foreign_keys=ON y sin
/// ON DELETE CASCADE). `members` y `member_keycloak_links` se vacían salvo el administrador.
/// Se conservan `settings`, `agent_meta` (salvo `demo_loaded`) y `schema_migrations`.
const RESET_TABLES: &[&str] = &[
    "credit_card_settlement_items",
    "credit_card_settlements",
    "reconciliation_group_items",
    "reconciliation_groups",
    "internal_transfers",
    "bank_reconciliations",
    "ticket_line_attributions",
    "ticket_lines",
    "expense_splits",
    "contribution_splits",
    "tickets",
    "family_contributions",
    "bank_statement_records",
    "bank_statement_imports",
    "bank_account_members",
    "bank_accounts",
    "banks",
    "locations",
    "providers",
    "provider_types",
    "periodic_expense_expense_splits",
    "periodic_expense_contribution_splits",
    "periodic_expenses",
    "article_equivalences",
    "generic_articles",
    "categories",
    "mcp_prompts",
    "member_keycloak_links",
    "members",
];

const CATEGORIES: &[&str] = &[
    "Alimentación",
    "Hogar",
    "Transporte",
    "Salud",
    "Ocio",
    "Educación",
    "Ropa",
    "Higiene",
    "Mascotas",
    "Otros",
];
const PROVIDERS: &[&str] = &["Mercadona", "Consum", "Carrefour", "Lidl", "Dia", "Aldi"];
const LOCATIONS: &[(&str, &str, &str)] = &[
    ("Mercadona", "Mercadona Terrassa", "C/XXXXXXXX"),
    ("Mercadona", "Mercadona Sabadell", "C/XXXXXXXX"),
    ("Carrefour", "Carrefour Terrassa", "C/XXXXXXXX"),
    ("Consum", "Consum Terrassa", "C/XXXXXXXX"),
    ("Lidl", "Lidl Terrassa", "C/XXXXXXXX"),
    ("Dia", "Dia Sabadell", "C/XXXXXXXX"),
    ("Aldi", "Aldi Terrassa", "C/XXXXXXXX"),
];
/// (nombre, categoría, código, IVA, palabras clave) — origen siempre `Predefinido`.
const GENERIC_ARTICLES: &[(&str, &str, &str, f64, &str)] = &[
    (
        "Leche entera",
        "Alimentación",
        "LECHE",
        4.0,
        "leche,semidesnatada,entera,lactea",
    ),
    (
        "Pan de molde",
        "Alimentación",
        "PAN",
        4.0,
        "pan,molde,barriga",
    ),
    (
        "Aceite de oliva",
        "Alimentación",
        "ACEITE",
        10.0,
        "aceite,oliva,girasol",
    ),
    ("Arroz", "Alimentación", "ARROZ", 4.0, "arroz,basmati"),
    (
        "Pasta",
        "Alimentación",
        "PASTA",
        4.0,
        "pasta,espagueti,macarrones",
    ),
    (
        "Detergente",
        "Hogar",
        "DETERG",
        21.0,
        "detergente,lavadora,colada",
    ),
    (
        "Papel higiénico",
        "Hogar",
        "PAPEL",
        10.0,
        "papel,higienico,celulosa",
    ),
    (
        "Gasolina",
        "Transporte",
        "GASOL",
        21.0,
        "gasolina,diesel,combustible",
    ),
];
const EQUIVALENCES: &[(&str, &str)] = &[
    ("Leche entera Hacendado 1L", "Leche entera"),
    ("Leche semidesnatada 1L", "Leche entera"),
    ("Pan de molde integral", "Pan de molde"),
];

/// Semilla base: categorías, artículos genéricos, equivalencias y prompts MCP. Cada paso es
/// independientemente idempotente (FR-002/SC-002); todo en una sola transacción.
pub fn seed_base_if_empty(conn: &Connection) -> anyhow::Result<()> {
    let tx = conn.unchecked_transaction()?;
    seed_categories_if_empty(&tx)?;
    seed_generic_articles(&tx)?;
    seed_article_equivalences_if_empty(&tx)?;
    seed_mcp_prompts_if_empty(&tx)?;
    tx.commit()?;
    Ok(())
}

/// `true` si las cuatro tablas de la semilla base tienen datos.
pub fn is_base_loaded(conn: &Connection) -> rusqlite::Result<bool> {
    for table in BASE_TABLES {
        if table_count(conn, table)? == 0 {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn is_demo_loaded(conn: &Connection) -> rusqlite::Result<bool> {
    let found: i64 = conn.query_row(
        "SELECT COUNT(*) FROM agent_meta WHERE key = ?1",
        [DEMO_LOADED_KEY],
        |r| r.get(0),
    )?;
    Ok(found > 0)
}

fn table_count(conn: &Connection, table: &str) -> rusqlite::Result<i64> {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
}

fn count_tables(
    conn: &Connection,
    tables: &[&'static str],
) -> rusqlite::Result<BTreeMap<&'static str, i64>> {
    tables
        .iter()
        .map(|t| Ok((*t, table_count(conn, t)?)))
        .collect()
}

fn diff_counts(
    before: &BTreeMap<&'static str, i64>,
    after: &BTreeMap<&'static str, i64>,
) -> InsertedCounts {
    after
        .iter()
        .map(|(table, n)| (*table, n - before.get(table).copied().unwrap_or(0)))
        .collect()
}

/// Como `seed_base_if_empty`, devolviendo las filas insertadas por tabla.
pub fn seed_base_counted(conn: &Connection) -> anyhow::Result<InsertedCounts> {
    let before = count_tables(conn, BASE_TABLES)?;
    seed_base_if_empty(conn)?;
    Ok(diff_counts(&before, &count_tables(conn, BASE_TABLES)?))
}

fn seed_categories_if_empty(conn: &Connection) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }
    for name in CATEGORIES {
        conn.execute(
            "INSERT INTO categories (name, is_active) VALUES (?1, 1)",
            [name],
        )?;
    }
    tracing::info!(count = CATEGORIES.len(), "Categorías base sembradas");
    Ok(())
}

// --- Semilla de demostración ---------------------------------------------------------------

/// (texto original, artículo genérico, categoría, cantidad, precio unitario, IVA %).
type DemoLine = (&'static str, &'static str, &'static str, f64, f64, f64);

struct DemoTicket {
    days_ago: u32,
    location: &'static str,
    on_card: bool,
    lines: &'static [DemoLine],
}

const DEMO_TICKETS: &[DemoTicket] = &[
    DemoTicket {
        days_ago: 2,
        location: "Mercadona Terrassa",
        on_card: false,
        lines: &[
            (
                "LECHE ENTERA HACENDADO 1L",
                "Leche entera",
                "Alimentación",
                6.0,
                0.89,
                4.0,
            ),
            (
                "PAN MOLDE INTEGRAL",
                "Pan de molde",
                "Alimentación",
                1.0,
                1.45,
                4.0,
            ),
            (
                "DETERGENTE LIQUIDO 40D",
                "Detergente",
                "Hogar",
                1.0,
                7.95,
                21.0,
            ),
        ],
    },
    DemoTicket {
        days_ago: 5,
        location: "Carrefour Terrassa",
        on_card: true,
        lines: &[
            ("GASOLINA 95", "Gasolina", "Transporte", 38.5, 1.559, 21.0),
            ("LAVADO COCHE", "Lavado", "Transporte", 1.0, 4.5, 21.0),
        ],
    },
    DemoTicket {
        days_ago: 9,
        location: "Lidl Terrassa",
        on_card: false,
        lines: &[
            ("ARROZ REDONDO 1KG", "Arroz", "Alimentación", 2.0, 1.29, 4.0),
            (
                "PASTA ESPAGUETI 500G",
                "Pasta",
                "Alimentación",
                3.0,
                0.79,
                4.0,
            ),
            (
                "ACEITE OLIVA VIRGEN 1L",
                "Aceite de oliva",
                "Alimentación",
                1.0,
                8.99,
                10.0,
            ),
        ],
    },
    DemoTicket {
        days_ago: 14,
        location: "Consum Terrassa",
        on_card: true,
        lines: &[
            (
                "PAPEL HIGIENICO 12 R",
                "Papel higiénico",
                "Hogar",
                1.0,
                4.85,
                10.0,
            ),
            (
                "LECHE SEMIDESNATADA 1L",
                "Leche entera",
                "Alimentación",
                6.0,
                0.95,
                4.0,
            ),
        ],
    },
    DemoTicket {
        days_ago: 19,
        location: "Dia Sabadell",
        on_card: false,
        lines: &[
            (
                "CROQUETAS JAMON",
                "Croquetas",
                "Alimentación",
                2.0,
                2.35,
                10.0,
            ),
            ("YOGUR NATURAL X8", "Yogur", "Alimentación", 1.0, 1.99, 10.0),
            ("CHAMPU 400ML", "Champú", "Higiene", 1.0, 2.49, 21.0),
        ],
    },
    DemoTicket {
        days_ago: 24,
        location: "Mercadona Sabadell",
        on_card: true,
        lines: &[
            ("POLLO ENTERO", "Pollo", "Alimentación", 1.0, 6.35, 10.0),
            ("PATATAS 3KG", "Patatas", "Alimentación", 1.0, 2.89, 4.0),
            ("PAN BARRA", "Pan", "Alimentación", 2.0, 0.55, 4.0),
        ],
    },
    DemoTicket {
        days_ago: 31,
        location: "Aldi Terrassa",
        on_card: false,
        lines: &[
            (
                "PASTA MACARRONES 1KG",
                "Pasta",
                "Alimentación",
                2.0,
                1.15,
                4.0,
            ),
            ("PIENSO PERRO 3KG", "Pienso", "Mascotas", 1.0, 7.49, 10.0),
        ],
    },
    DemoTicket {
        days_ago: 38,
        location: "Carrefour Terrassa",
        on_card: true,
        lines: &[
            ("GASOLINA 95", "Gasolina", "Transporte", 41.2, 1.589, 21.0),
            ("CAFE SOLUBLE", "Café", "Alimentación", 1.0, 3.95, 10.0),
        ],
    },
    DemoTicket {
        days_ago: 46,
        location: "Mercadona Terrassa",
        on_card: false,
        lines: &[
            (
                "LECHE ENTERA HACENDADO 1L",
                "Leche entera",
                "Alimentación",
                6.0,
                0.87,
                4.0,
            ),
            (
                "DETERGENTE LIQUIDO 40D",
                "Detergente",
                "Hogar",
                1.0,
                7.95,
                21.0,
            ),
            ("ARROZ BASMATI 1KG", "Arroz", "Alimentación", 1.0, 2.35, 4.0),
        ],
    },
    DemoTicket {
        days_ago: 53,
        location: "Lidl Terrassa",
        on_card: true,
        lines: &[
            ("CUADERNO A4 X3", "Cuaderno", "Educación", 1.0, 3.99, 21.0),
            ("BOLIGRAFOS X10", "Bolígrafos", "Educación", 1.0, 2.29, 21.0),
        ],
    },
    DemoTicket {
        days_ago: 61,
        location: "Consum Terrassa",
        on_card: false,
        lines: &[
            (
                "ACEITE OLIVA VIRGEN 1L",
                "Aceite de oliva",
                "Alimentación",
                2.0,
                9.45,
                10.0,
            ),
            (
                "PAN MOLDE INTEGRAL",
                "Pan de molde",
                "Alimentación",
                2.0,
                1.49,
                4.0,
            ),
        ],
    },
    DemoTicket {
        days_ago: 70,
        location: "Dia Sabadell",
        on_card: true,
        lines: &[
            (
                "PAPEL HIGIENICO 24 R",
                "Papel higiénico",
                "Hogar",
                1.0,
                8.95,
                10.0,
            ),
            ("JABON MANOS", "Jabón", "Higiene", 2.0, 1.35, 21.0),
            (
                "LECHE SEMIDESNATADA 1L",
                "Leche entera",
                "Alimentación",
                6.0,
                0.93,
                4.0,
            ),
        ],
    },
    DemoTicket {
        days_ago: 78,
        location: "Aldi Terrassa",
        on_card: false,
        lines: &[
            ("FRUTA SURTIDA", "Fruta", "Alimentación", 3.2, 2.19, 4.0),
            ("VERDURA SURTIDA", "Verdura", "Alimentación", 2.4, 1.89, 4.0),
        ],
    },
    DemoTicket {
        days_ago: 85,
        location: "Mercadona Sabadell",
        on_card: true,
        lines: &[
            (
                "PASTA ESPAGUETI 500G",
                "Pasta",
                "Alimentación",
                4.0,
                0.85,
                4.0,
            ),
            ("ARROZ REDONDO 1KG", "Arroz", "Alimentación", 2.0, 1.35, 4.0),
            ("CREMA SOLAR", "Crema solar", "Salud", 1.0, 9.9, 21.0),
        ],
    },
];

/// Reparto de ejemplo por ticket (índice cíclico): (porcentajes de gasto, porcentajes de aportación)
/// sobre [admin, pareja, hijo1, hijo2].
const SPLIT_PATTERNS: &[([f64; 4], [f64; 4])] = &[
    ([50.0, 50.0, 0.0, 0.0], [100.0, 0.0, 0.0, 0.0]),
    ([40.0, 40.0, 10.0, 10.0], [0.0, 100.0, 0.0, 0.0]),
    ([100.0, 0.0, 0.0, 0.0], [60.0, 40.0, 0.0, 0.0]),
];

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn find_or_insert_member(
    conn: &Connection,
    name: &str,
    member_type: &str,
    permissions: &str,
    monthly_income: f64,
) -> anyhow::Result<i64> {
    if let Ok(id) = conn.query_row("SELECT id FROM members WHERE name = ?1", [name], |r| {
        r.get(0)
    }) {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO members (name, type, is_active, permissions, monthly_income) VALUES (?1, ?2, 1, ?3, ?4)",
        rusqlite::params![name, member_type, permissions, monthly_income],
    )?;
    Ok(conn.last_insert_rowid())
}

fn insert_bank_with_account(
    conn: &Connection,
    bank_name: &str,
    alias: &str,
    account_number: &str,
    account_type: &str,
    is_family_account: bool,
    member_ids: &[i64],
) -> anyhow::Result<i64> {
    conn.execute(
        "INSERT INTO banks (name, is_active) VALUES (?1, 1)",
        [bank_name],
    )?;
    let bank_id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bank_accounts (bank_id, account_number, alias, currency, is_active, initial_balance, initial_balance_date, account_type, is_family_account) \
         VALUES (?1, ?2, ?3, 'EUR', 1, ?4, date('now', '-100 days'), ?5, ?6)",
        rusqlite::params![
            bank_id,
            account_number,
            alias,
            if account_type == "Checking" { 3500.0 } else { 0.0 },
            account_type,
            is_family_account
        ],
    )?;
    let account_id = conn.last_insert_rowid();
    for member_id in member_ids {
        conn.execute(
            "INSERT INTO bank_account_members (bank_account_id, member_id) VALUES (?1, ?2)",
            rusqlite::params![account_id, member_id],
        )?;
    }
    Ok(account_id)
}

fn find_or_insert_provider(conn: &Connection, name: &str) -> anyhow::Result<i64> {
    if let Ok(id) = conn.query_row("SELECT id FROM providers WHERE name = ?1", [name], |r| {
        r.get(0)
    }) {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO providers (name, is_active) VALUES (?1, 1)",
        [name],
    )?;
    Ok(conn.last_insert_rowid())
}

fn find_or_insert_location(
    conn: &Connection,
    provider_id: i64,
    name: &str,
    address: &str,
) -> anyhow::Result<i64> {
    if let Ok(id) = conn.query_row(
        "SELECT id FROM locations WHERE provider_id = ?1 AND name = ?2",
        rusqlite::params![provider_id, name],
        |r| r.get(0),
    ) {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO locations (provider_id, name, address, is_active) VALUES (?1, ?2, ?3, 1)",
        rusqlite::params![provider_id, name, address],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Reparte `total` según `percentages`; el último importe absorbe el redondeo para que la suma
/// coincida exactamente con el total.
fn insert_splits(
    conn: &Connection,
    table: &str,
    ticket_id: i64,
    total: f64,
    member_ids: &[i64; 4],
    percentages: &[f64; 4],
) -> anyhow::Result<()> {
    let active: Vec<usize> = (0..4).filter(|i| percentages[*i] > 0.0).collect();
    let mut assigned = 0.0;
    for (position, i) in active.iter().enumerate() {
        let amount = if position + 1 == active.len() {
            round2(total - assigned)
        } else {
            round2(total * percentages[*i] / 100.0)
        };
        assigned += amount;
        conn.execute(
            &format!(
                "INSERT INTO {table} (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)"
            ),
            rusqlite::params![ticket_id, member_ids[*i], percentages[*i], amount],
        )?;
    }
    Ok(())
}

/// Semilla de demostración: miembros, bancos, proveedores, locales y tickets de ejemplo. Una sola
/// transacción; la segunda carga devuelve `DemoAlreadyLoaded` sin tocar nada.
pub fn seed_demo(conn: &Connection) -> anyhow::Result<InsertedCounts> {
    let tx = conn.unchecked_transaction()?;
    if is_demo_loaded(&tx)? {
        return Err(DemoAlreadyLoaded.into());
    }
    let admin_id: i64 = tx
        .query_row(
            "SELECT id FROM members WHERE role = 'Admin' ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .map_err(|_| anyhow::anyhow!("No existe un miembro administrador"))?;
    let before = count_tables(&tx, DEMO_TABLES)?;

    let partner_id = find_or_insert_member(&tx, "Pareja", "Adult", "all", 2000.0)?;
    let child1_id = find_or_insert_member(&tx, "Hijo1", "Child", "view", 0.0)?;
    let child2_id = find_or_insert_member(&tx, "Hijo2", "Child", "view", 0.0)?;
    let split_members = [admin_id, partner_id, child1_id, child2_id];

    let checking_id = insert_bank_with_account(
        &tx,
        "Banco Ejemplo",
        "Cuenta familiar",
        "ES00 0000 0000 0000 0000 0001",
        "Checking",
        true,
        &[admin_id, partner_id],
    )?;
    let card_id = insert_bank_with_account(
        &tx,
        "Tarjetas Ejemplo",
        "Tarjeta de crédito",
        "**** **** **** 0002",
        "CreditCard",
        false,
        &[admin_id],
    )?;

    for provider in PROVIDERS {
        find_or_insert_provider(&tx, provider)?;
    }
    for (provider_name, location_name, address) in LOCATIONS {
        let provider_id = find_or_insert_provider(&tx, provider_name)?;
        find_or_insert_location(&tx, provider_id, location_name, address)?;
    }

    // Movimientos bancarios (sin conciliar) para los primeros tickets pagados desde la cuenta.
    tx.execute(
        "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count, imported_by_member_id) \
         VALUES (?1, 'extracto_demo.csv', date('now'), 'Parsed', 0, ?2)",
        rusqlite::params![checking_id, admin_id],
    )?;
    let import_id = tx.last_insert_rowid();
    let mut movements = 0;

    for (index, ticket) in DEMO_TICKETS.iter().enumerate() {
        let (provider_id, location_id): (i64, i64) = {
            let provider_name = LOCATIONS
                .iter()
                .find(|(_, location, _)| *location == ticket.location)
                .map(|(provider, _, _)| *provider)
                .ok_or_else(|| anyhow::anyhow!("Local de demostración desconocido"))?;
            let provider_id = find_or_insert_provider(&tx, provider_name)?;
            (
                provider_id,
                find_or_insert_location(&tx, provider_id, ticket.location, "")?,
            )
        };
        let ticket_date: String = tx.query_row(
            "SELECT date('now', ?1)",
            [format!("-{} days", ticket.days_ago)],
            |r| r.get(0),
        )?;

        let line_totals: Vec<f64> = ticket
            .lines
            .iter()
            .map(|(_, _, _, quantity, price, _)| round2(quantity * price))
            .collect();
        let total = round2(line_totals.iter().sum());
        let tax_base = round2(
            ticket
                .lines
                .iter()
                .zip(&line_totals)
                .map(|((_, _, _, _, _, vat), line_total)| line_total / (1.0 + vat / 100.0))
                .sum(),
        );
        let payment_account = if ticket.on_card { card_id } else { checking_id };

        tx.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, \
             provider_id, location_id, ticket_number, tax_base, vat_total, type, entry_method, payment_account_id) \
             VALUES (?1, ?2, ?3, ?4, 'Completed', 'Valid', ?5, ?6, ?7, ?8, ?9, 'Gasto', 'Manual', ?10)",
            rusqlite::params![
                format!("Compra en {}", ticket.location),
                ticket_date,
                total,
                admin_id,
                provider_id,
                location_id,
                format!("DEMO-{:04}", index + 1),
                tax_base,
                round2(total - tax_base),
                payment_account
            ],
        )?;
        let ticket_id = tx.last_insert_rowid();

        for ((text, generic, category, quantity, price, vat), line_total) in
            ticket.lines.iter().zip(&line_totals)
        {
            let line_base = round2(line_total / (1.0 + vat / 100.0));
            tx.execute(
                "INSERT INTO ticket_lines (ticket_id, original_text, specific_article, generic_article, category, quantity, unit, unit_price, \
                 line_total, vat_rate, has_vat_breakdown, tax_base, vat_amount, requires_review, classification_source) \
                 VALUES (?1, ?2, ?2, ?3, ?4, ?5, 'ud', ?6, ?7, ?8, 1, ?9, ?10, 0, 'Manual')",
                rusqlite::params![
                    ticket_id,
                    text,
                    generic,
                    category,
                    quantity,
                    price,
                    line_total,
                    vat,
                    line_base,
                    round2(line_total - line_base)
                ],
            )?;
        }

        let (expense_pct, contribution_pct) = &SPLIT_PATTERNS[index % SPLIT_PATTERNS.len()];
        insert_splits(
            &tx,
            "expense_splits",
            ticket_id,
            total,
            &split_members,
            expense_pct,
        )?;
        insert_splits(
            &tx,
            "contribution_splits",
            ticket_id,
            total,
            &split_members,
            contribution_pct,
        )?;

        if !ticket.on_card && movements < 6 {
            tx.execute(
                "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, value_date, description, amount, status, movement_type, lifecycle_status) \
                 VALUES (?1, ?2, ?2, ?3, ?4, 'Pending', 'Expense', 'Confirmed')",
                rusqlite::params![
                    import_id,
                    ticket_date,
                    format!("COMPRA {}", ticket.location.to_uppercase()),
                    -total
                ],
            )?;
            movements += 1;
        }
    }
    tx.execute(
        "UPDATE bank_statement_imports SET record_count = ?1 WHERE id = ?2",
        rusqlite::params![movements, import_id],
    )?;

    tx.execute(
        "INSERT OR REPLACE INTO agent_meta (key, value) VALUES (?1, '1')",
        [DEMO_LOADED_KEY],
    )?;
    let after = count_tables(&tx, DEMO_TABLES)?;
    tx.commit()?;
    Ok(diff_counts(&before, &after))
}

/// Borra todos los datos salvo el administrador (y sus vínculos Keycloak), `settings`,
/// `agent_meta` (excepto `demo_loaded`) y `schema_migrations`. Una sola transacción.
pub fn reset_keep_admin(conn: &Connection) -> anyhow::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for table in RESET_TABLES {
        match *table {
            "member_keycloak_links" => tx.execute(
                "DELETE FROM member_keycloak_links WHERE member_id NOT IN (SELECT id FROM members WHERE role = 'Admin')",
                [],
            )?,
            "members" => tx.execute("DELETE FROM members WHERE role != 'Admin'", [])?,
            other => tx.execute(&format!("DELETE FROM {other}"), [])?,
        };
    }
    // Reinicia los contadores AUTOINCREMENT de las tablas vaciadas por completo.
    for table in RESET_TABLES
        .iter()
        .filter(|t| !matches!(**t, "members" | "member_keycloak_links"))
    {
        tx.execute("DELETE FROM sqlite_sequence WHERE name = ?1", [table])?;
    }
    tx.execute("DELETE FROM agent_meta WHERE key = ?1", [DEMO_LOADED_KEY])?;
    tx.commit()?;
    Ok(())
}

/// FR-003: si la tabla está vacía, crea todos los artículos con sus datos fiscales; si ya
/// existen por nombre, completa solo los campos vacíos (research.md R2), sin duplicar ni tocar el
/// resto de sus datos.
fn seed_generic_articles(conn: &Connection) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM generic_articles", [], |r| r.get(0))?;

    if count == 0 {
        for (name, category_name, code, vat_rate, keywords) in GENERIC_ARTICLES {
            let category_id: Option<i64> = conn
                .query_row(
                    "SELECT id FROM categories WHERE name = ?1",
                    [category_name],
                    |r| r.get(0),
                )
                .ok();
            conn.execute(
                "INSERT INTO generic_articles (name, category_id, origin, is_active, code, vat_rate, keywords) \
                 VALUES (?1, ?2, 'Predefinido', 1, ?3, ?4, ?5)",
                rusqlite::params![name, category_id, code, vat_rate, keywords],
            )?;
        }
        tracing::info!(
            count = GENERIC_ARTICLES.len(),
            "Artículos genéricos base sembrados"
        );
        return Ok(());
    }

    /// (id, code, vat_rate, keywords) — fila existente antes de enriquecer.
    type ExistingArticleRow = (i64, Option<String>, Option<f64>, Option<String>);

    for (name, _category_name, code, vat_rate, keywords) in GENERIC_ARTICLES {
        let existing: Option<ExistingArticleRow> = conn
            .query_row(
                "SELECT id, code, vat_rate, keywords FROM generic_articles WHERE name = ?1",
                [name],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .ok();
        let Some((id, existing_code, existing_vat, existing_keywords)) = existing else {
            continue; // no está en el catálogo de esta instalación — no se crea aquí (solo enriquece)
        };

        let new_code = existing_code
            .filter(|s| !s.is_empty())
            .or(Some(code.to_string()));
        let new_vat = existing_vat.or(Some(*vat_rate));
        let new_keywords = existing_keywords
            .filter(|s| !s.is_empty())
            .or(Some(keywords.to_string()));

        conn.execute(
            "UPDATE generic_articles SET code = ?1, vat_rate = ?2, keywords = ?3 WHERE id = ?4",
            rusqlite::params![new_code, new_vat, new_keywords, id],
        )?;
    }
    Ok(())
}

fn seed_article_equivalences_if_empty(conn: &Connection) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM article_equivalences", [], |r| {
        r.get(0)
    })?;
    if count > 0 {
        return Ok(());
    }
    for (specific_text, article_name) in EQUIVALENCES {
        let generic_article_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM generic_articles WHERE name = ?1",
                [article_name],
                |r| r.get(0),
            )
            .ok();
        if let Some(generic_article_id) = generic_article_id {
            conn.execute(
                "INSERT INTO article_equivalences (specific_text, generic_article_id) VALUES (?1, ?2)",
                rusqlite::params![specific_text, generic_article_id],
            )?;
        }
    }
    tracing::info!(count = EQUIVALENCES.len(), "Equivalencias base sembradas");
    Ok(())
}

/// `specs/043-mcp-standard-prompts` (US3, research.md Decisión 7): 2 prompts de fábrica ya
/// públicos en cualquier instalación nueva, sin ninguna acción manual — utilidad inmediata desde
/// el primer arranque.
fn seed_mcp_prompts_if_empty(conn: &Connection) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM mcp_prompts", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }

    // El `{{argumento}}` queda literal en `content` — lo sustituye `mcp_prompts::resolve_content`
    // en el momento de invocar `prompts/get`, nunca aquí en la semilla (research.md Decisión 4).
    let prompts: &[(&str, &str, &str, &str)] = &[
        (
            "cierre-de-mes",
            "Cierre de mes",
            "mes",
            "Ayúdame a cerrar el mes {{mes}}: revisa primero los tickets pendientes de validar y \
             sugiéreme cómo resolverlos; después consulta gastos_get_report con reportType \
             IngresosGastosAhorro para el mes correspondiente y preséntame un resumen claro de \
             ingresos, gastos y ahorro.",
        ),
        (
            "evaluacion-de-gastos-del-periodo",
            "Evaluación de gastos del periodo",
            "periodo",
            "Evalúa mis gastos del periodo {{periodo}}: usa gastos_get_spend_decomposition para \
             comparar el gasto por categoría o artículo entre dos periodos, y \
             gastos_get_price_evolution para detectar si alguna subida de precio explica el \
             cambio; resume qué ha variado más y por qué.",
        ),
    ];

    for (name, description, arg_name, content) in prompts {
        let arguments = serde_json::json!([{
            "name": arg_name,
            "description": null,
            "required": false,
        }])
        .to_string();
        conn.execute(
            "INSERT INTO mcp_prompts \
             (name, description, content, arguments, is_public, is_factory, factory_content) \
             VALUES (?1, ?2, ?3, ?4, 1, 1, ?3)",
            rusqlite::params![name, description, content, arguments],
        )?;
    }
    tracing::info!(count = prompts.len(), "Prompts MCP de fábrica sembrados");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_migrations() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    fn conn_with_admin() -> Connection {
        let conn = conn_with_migrations();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        storage::seed_admin_if_empty(&conn, "admin123").unwrap();
        conn
    }

    #[test]
    fn primer_arranque_siembra_solo_la_base_sc001() {
        let conn = conn_with_admin();
        seed_base_if_empty(&conn).unwrap();

        assert_eq!(count(&conn, "categories"), 10);
        assert_eq!(count(&conn, "generic_articles"), 8);
        assert_eq!(count(&conn, "article_equivalences"), 3);
        assert_eq!(count(&conn, "mcp_prompts"), 2);
        // Proveedores, locales y miembros de ejemplo solo llegan con la semilla de demostración.
        assert_eq!(count(&conn, "providers"), 0);
        assert_eq!(count(&conn, "locations"), 0);
        assert_eq!(count(&conn, "members"), 1);
        assert_eq!(count(&conn, "tickets"), 0);
    }

    #[test]
    fn reinicio_no_duplica_nada_sc002() {
        let conn = conn_with_admin();
        seed_base_if_empty(&conn).unwrap();
        seed_base_if_empty(&conn).unwrap(); // "reinicio"

        assert_eq!(count(&conn, "categories"), 10);
        assert_eq!(count(&conn, "generic_articles"), 8);
        assert_eq!(count(&conn, "article_equivalences"), 3);
        assert_eq!(count(&conn, "mcp_prompts"), 2);
    }

    #[test]
    fn demo_carga_los_conteos_esperados() {
        let conn = conn_with_admin();
        let inserted = seed_demo(&conn).unwrap();

        assert_eq!(inserted["members"], 3);
        assert_eq!(inserted["banks"], 2);
        assert_eq!(inserted["bank_accounts"], 2);
        assert_eq!(inserted["providers"], 6);
        assert_eq!(inserted["locations"], 7);
        assert_eq!(inserted["tickets"], DEMO_TICKETS.len() as i64);
        assert!((12..=15).contains(&DEMO_TICKETS.len()));
        assert!(inserted["ticket_lines"] >= 2 * inserted["tickets"]);
        assert_eq!(count(&conn, "members"), 4);
        assert_eq!(count(&conn, "tickets"), DEMO_TICKETS.len() as i64);
        assert!(is_demo_loaded(&conn).unwrap());
    }

    #[test]
    fn demo_segunda_carga_es_rechazada_sin_duplicar() {
        let conn = conn_with_admin();
        seed_demo(&conn).unwrap();
        let err = seed_demo(&conn).unwrap_err();

        assert!(err.downcast_ref::<DemoAlreadyLoaded>().is_some());
        assert_eq!(count(&conn, "tickets"), DEMO_TICKETS.len() as i64);
        assert_eq!(count(&conn, "providers"), 6);
    }

    #[test]
    fn demo_tickets_son_coherentes() {
        let conn = conn_with_admin();
        seed_demo(&conn).unwrap();

        let bad_totals: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tickets t WHERE ABS(t.total - \
                 (SELECT SUM(line_total) FROM ticket_lines WHERE ticket_id = t.id)) > 0.005",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bad_totals, 0);

        let bad_lines: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM ticket_lines WHERE ABS(line_total - quantity * unit_price) > 0.006",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bad_lines, 0);

        for table in ["expense_splits", "contribution_splits"] {
            let bad_pct: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM tickets t WHERE ABS((SELECT SUM(percentage) FROM {table} WHERE ticket_id = t.id) - 100) > 0.001"
                    ),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(bad_pct, 0, "{table}");
            let bad_amount: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM tickets t WHERE ABS((SELECT SUM(amount) FROM {table} WHERE ticket_id = t.id) - t.total) > 0.005"
                    ),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(bad_amount, 0, "{table}");
        }

        let unlinked: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tickets WHERE provider_id IS NULL OR location_id IS NULL \
                 OR payment_account_id IS NULL OR processing_status != 'Completed' \
                 OR validation_status != 'Valid' OR type != 'Gasto' OR entry_method != 'Manual'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(unlinked, 0);

        // Fechas relativas a hoy: ninguna en el futuro y todas dentro de ~3 meses.
        let out_of_range: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tickets WHERE ticket_date > date('now') OR ticket_date < date('now', '-100 days')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(out_of_range, 0);
    }

    #[test]
    fn reset_deja_solo_el_admin_y_conserva_configuracion() {
        let conn = conn_with_admin();
        seed_base_if_empty(&conn).unwrap();
        seed_demo(&conn).unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('Backup:RetentionDays', '30')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO agent_meta (key, value) VALUES ('otra_clave', 'v')",
            [],
        )
        .unwrap();
        let admin_id: i64 = conn
            .query_row("SELECT id FROM members WHERE role = 'Admin'", [], |r| {
                r.get(0)
            })
            .unwrap();
        conn.execute(
            "INSERT INTO member_keycloak_links (member_id, keycloak_sub, linked_at) VALUES (?1, 'sub-admin', 'now')",
            [admin_id],
        )
        .unwrap();
        let schema_before = count(&conn, "schema_migrations");

        // foreign_keys=ON (conn_with_admin) → un orden de borrado incorrecto fallaría aquí.
        reset_keep_admin(&conn).unwrap();

        assert_eq!(count(&conn, "members"), 1);
        let (id, username): (i64, String) = conn
            .query_row("SELECT id, username FROM members", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((id, username.as_str()), (admin_id, "admin"));
        assert_eq!(count(&conn, "member_keycloak_links"), 1);
        for table in RESET_TABLES {
            if matches!(*table, "members" | "member_keycloak_links") {
                continue;
            }
            assert_eq!(count(&conn, table), 0, "{table} debería quedar vacía");
        }
        assert_eq!(count(&conn, "settings"), 1);
        assert_eq!(count(&conn, "schema_migrations"), schema_before);
        assert!(!is_demo_loaded(&conn).unwrap());
        let other: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM agent_meta WHERE key = 'otra_clave'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(other, 1);

        // Tras el reinicio la base y la demo se pueden volver a cargar.
        seed_base_if_empty(&conn).unwrap();
        assert_eq!(count(&conn, "categories"), 10);
        seed_demo(&conn).unwrap();
        assert_eq!(count(&conn, "tickets"), DEMO_TICKETS.len() as i64);
    }

    #[test]
    fn reset_reinicia_las_secuencias_de_las_tablas_borradas() {
        let conn = conn_with_admin();
        seed_demo(&conn).unwrap();
        reset_keep_admin(&conn).unwrap();
        seed_base_if_empty(&conn).unwrap();

        let first_id: i64 = conn
            .query_row("SELECT MIN(id) FROM categories", [], |r| r.get(0))
            .unwrap();
        assert_eq!(first_id, 1);
    }

    #[test]
    fn reset_tables_cubre_todas_las_tablas_de_datos() {
        let conn = conn_with_admin();
        let mut stmt = conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap();
        let tables: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let kept = ["settings", "agent_meta", "schema_migrations"];
        for table in &tables {
            assert!(
                kept.contains(&table.as_str()) || RESET_TABLES.contains(&table.as_str()),
                "la tabla {table} no está en RESET_TABLES ni en la lista de conservadas"
            );
        }
        for table in RESET_TABLES {
            assert!(tables.iter().any(|t| t == table), "{table} no existe");
        }
    }

    #[test]
    fn locations_demo_se_vinculan_al_provider_correcto() {
        let conn = conn_with_admin();
        seed_demo(&conn).unwrap();

        let mercadona_id: i64 = conn
            .query_row(
                "SELECT id FROM providers WHERE name = 'Mercadona'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let linked_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM locations WHERE provider_id = ?1",
                [mercadona_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(linked_count, 2); // Terrassa + Sabadell
    }

    #[test]
    fn mcp_prompts_sembrados_son_publicos_de_fabrica_y_conservan_el_placeholder() {
        let conn = conn_with_migrations();
        seed_mcp_prompts_if_empty(&conn).unwrap();

        let mut stmt = conn
            .prepare("SELECT name, content, factory_content, is_public, is_factory FROM mcp_prompts ORDER BY id")
            .unwrap();
        let rows: Vec<(String, String, String, bool, bool)> = stmt
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();

        assert_eq!(rows.len(), 2);
        for (name, content, factory_content, is_public, is_factory) in &rows {
            assert!(is_public, "{name} debería ser público");
            assert!(is_factory, "{name} debería ser de fábrica");
            assert_eq!(content, factory_content);
        }
        assert!(rows[0].1.contains("{{mes}}"));
        assert!(rows[1].1.contains("{{periodo}}"));
    }

    #[test]
    fn mcp_prompts_reinicio_no_duplica_nada() {
        let conn = conn_with_migrations();
        seed_mcp_prompts_if_empty(&conn).unwrap();
        seed_mcp_prompts_if_empty(&conn).unwrap();
        assert_eq!(count(&conn, "mcp_prompts"), 2);
    }

    #[test]
    fn generic_articles_enriquece_campos_vacios_sin_duplicar_fr003() {
        let conn = conn_with_migrations();
        seed_categories_if_empty(&conn).unwrap();
        // Artículo ya existente por nombre, sin campos fiscales (simula una instalación previa a specs/021).
        conn.execute(
            "INSERT INTO generic_articles (name) VALUES ('Leche entera')",
            [],
        )
        .unwrap();

        seed_generic_articles(&conn).unwrap();

        assert_eq!(count(&conn, "generic_articles"), 1); // no duplica
        let (code, vat_rate, keywords): (Option<String>, Option<f64>, Option<String>) = conn
            .query_row(
                "SELECT code, vat_rate, keywords FROM generic_articles WHERE name = 'Leche entera'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(code.as_deref(), Some("LECHE"));
        assert_eq!(vat_rate, Some(4.0));
        assert_eq!(
            keywords.as_deref(),
            Some("leche,semidesnatada,entera,lactea")
        );
    }

    #[test]
    fn generic_articles_no_toca_campos_ya_informados() {
        let conn = conn_with_migrations();
        seed_categories_if_empty(&conn).unwrap();
        conn.execute(
            "INSERT INTO generic_articles (name, code) VALUES ('Leche entera', 'MI-CODIGO-PROPIO')",
            [],
        )
        .unwrap();

        seed_generic_articles(&conn).unwrap();

        let code: String = conn
            .query_row(
                "SELECT code FROM generic_articles WHERE name = 'Leche entera'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(code, "MI-CODIGO-PROPIO"); // no se sobrescribe
    }
}
