//! Resto de la semilla inicial (`specs/027-agent-seed-data` FR-002/FR-003): miembros de ejemplo,
//! categorías, proveedores, locales, artículos genéricos (con enriquecimiento idempotente) y
//! equivalencias. Mismo modelo que `SeedDataService` del backend .NET, incluido el orden de
//! ejecución (research.md R1: el seed de miembros de ejemplo nunca encuentra la tabla `members`
//! vacía en un arranque real, porque `seed_admin_if_empty` ya insertó el admin — comportamiento
//! preservado, no corregido, ver spec.md Assumptions).

use rusqlite::Connection;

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

/// Orquesta el resto de la semilla, en el mismo orden que `SeedDataService.InitializeAsync`
/// (.NET) tras el admin. Cada paso es independientemente idempotente (FR-002/SC-002).
pub fn seed_data_if_empty(conn: &Connection) -> anyhow::Result<()> {
    seed_members_if_empty(conn)?;
    seed_categories_if_empty(conn)?;
    seed_providers_if_empty(conn)?;
    seed_locations_if_empty(conn)?;
    seed_generic_articles(conn)?;
    seed_article_equivalences_if_empty(conn)?;
    seed_mcp_prompts_if_empty(conn)?;
    Ok(())
}

fn seed_members_if_empty(conn: &Connection) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(()); // research.md R1: en la práctica siempre > 0 (el admin ya se sembró)
    }
    let sample_members = [
        ("Pareja", "Adult", "all", 2000.0),
        ("Hijo1", "Child", "view", 0.0),
        ("Hijo2", "Child", "view", 0.0),
    ];
    for (name, member_type, permissions, monthly_income) in sample_members {
        conn.execute(
            "INSERT INTO members (name, type, is_active, permissions, monthly_income) VALUES (?1, ?2, 1, ?3, ?4)",
            rusqlite::params![name, member_type, permissions, monthly_income],
        )?;
    }
    Ok(())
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

fn seed_providers_if_empty(conn: &Connection) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM providers", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }
    for name in PROVIDERS {
        conn.execute(
            "INSERT INTO providers (name, is_active) VALUES (?1, 1)",
            [name],
        )?;
    }
    tracing::info!(count = PROVIDERS.len(), "Proveedores base sembrados");
    Ok(())
}

fn seed_locations_if_empty(conn: &Connection) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM locations", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }
    for (provider_name, location_name, address) in LOCATIONS {
        let provider_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM providers WHERE name = ?1",
                [provider_name],
                |r| r.get(0),
            )
            .ok();
        if let Some(provider_id) = provider_id {
            conn.execute(
                "INSERT INTO locations (provider_id, name, address, is_active) VALUES (?1, ?2, ?3, 1)",
                rusqlite::params![provider_id, location_name, address],
            )?;
        }
    }
    tracing::info!(count = LOCATIONS.len(), "Locales base sembrados");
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

    #[test]
    fn primer_arranque_siembra_todo_sc001() {
        let conn = conn_with_migrations();
        storage::seed_admin_if_empty(&conn, "admin123").unwrap();
        seed_data_if_empty(&conn).unwrap();

        assert_eq!(count(&conn, "categories"), 10);
        assert_eq!(count(&conn, "providers"), 6);
        assert_eq!(count(&conn, "locations"), 7);
        assert_eq!(count(&conn, "generic_articles"), 8);
        assert_eq!(count(&conn, "article_equivalences"), 3);
        assert_eq!(count(&conn, "mcp_prompts"), 2);
    }

    #[test]
    fn miembros_de_ejemplo_no_se_siembran_tras_el_admin_hallazgo_r1() {
        let conn = conn_with_migrations();
        storage::seed_admin_if_empty(&conn, "admin123").unwrap(); // ya deja 1 fila en members
        seed_data_if_empty(&conn).unwrap();

        // Mismo comportamiento observado en .NET (research.md R1): solo queda el admin.
        assert_eq!(count(&conn, "members"), 1);
    }

    #[test]
    fn reinicio_no_duplica_nada_sc002() {
        let conn = conn_with_migrations();
        storage::seed_admin_if_empty(&conn, "admin123").unwrap();
        seed_data_if_empty(&conn).unwrap();
        seed_data_if_empty(&conn).unwrap(); // "reinicio"

        assert_eq!(count(&conn, "categories"), 10);
        assert_eq!(count(&conn, "providers"), 6);
        assert_eq!(count(&conn, "generic_articles"), 8);
        assert_eq!(count(&conn, "article_equivalences"), 3);
        assert_eq!(count(&conn, "mcp_prompts"), 2);
    }

    #[test]
    fn locations_se_vinculan_al_provider_correcto() {
        let conn = conn_with_migrations();
        seed_providers_if_empty(&conn).unwrap();
        seed_locations_if_empty(&conn).unwrap();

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
