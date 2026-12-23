//! Catálogo de productos (`specs/021-agent-product-catalog`): categorías, artículos genéricos
//! (extiende la tabla mínima creada en `specs/018` para la normalización de línea de ticket) y
//! consulta/borrado de equivalencias. Mismo patrón que los módulos de dominio anteriores.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

// --- Categorías ------------------------------------------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CategoryResponse {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub parent_category_id: Option<i64>,
    pub parent_category_name: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRequest {
    pub name: String,
    pub description: Option<String>,
    pub parent_category_id: Option<i64>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

/// (id, name, description, parent_category_id, is_active) — fila cruda antes de resolver el
/// nombre de la categoría padre.
type CategoryRow = (i64, String, Option<String>, Option<i64>, bool);

fn map_category_row(row: &Row) -> rusqlite::Result<CategoryRow> {
    let is_active: i64 = row.get(4)?;
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        is_active != 0,
    ))
}

fn to_category_response(
    conn: &Connection,
    (id, name, description, parent_category_id, is_active): CategoryRow,
) -> Result<CategoryResponse, DomainError> {
    let parent_category_name = match parent_category_id {
        Some(pid) => conn
            .query_row("SELECT name FROM categories WHERE id = ?1", [pid], |row| {
                row.get(0)
            })
            .optional()?,
        None => None,
    };
    Ok(CategoryResponse {
        id,
        name,
        description,
        parent_category_id,
        parent_category_name,
        is_active,
    })
}

const CATEGORY_COLUMNS: &str = "id, name, description, parent_category_id, is_active";

fn get_category_header(
    conn: &Connection,
    id: i64,
) -> Result<Option<CategoryResponse>, DomainError> {
    let row = conn
        .query_row(
            &format!("SELECT {CATEGORY_COLUMNS} FROM categories WHERE id = ?1"),
            [id],
            map_category_row,
        )
        .optional()?;
    row.map(|r| to_category_response(conn, r)).transpose()
}

pub fn list_categories(conn: &Connection) -> Result<Vec<CategoryResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {CATEGORY_COLUMNS} FROM categories ORDER BY name"
    ))?;
    let rows = stmt
        .query_map([], map_category_row)?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|r| to_category_response(conn, r))
        .collect()
}

pub fn get_category(conn: &Connection, id: i64) -> Result<CategoryResponse, DomainError> {
    get_category_header(conn, id)?.ok_or(DomainError::NotFound)
}

pub fn create_category(
    conn: &Connection,
    request: CategoryRequest,
) -> Result<CategoryResponse, DomainError> {
    conn.execute(
        "INSERT INTO categories (name, description, parent_category_id, is_active) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![request.name, request.description, request.parent_category_id, request.is_active as i64],
    )?;
    get_category(conn, conn.last_insert_rowid())
}

pub fn update_category(
    conn: &Connection,
    id: i64,
    request: CategoryRequest,
) -> Result<CategoryResponse, DomainError> {
    if get_category_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "UPDATE categories SET name = ?1, description = ?2, parent_category_id = ?3, is_active = ?4 WHERE id = ?5",
        rusqlite::params![request.name, request.description, request.parent_category_id, request.is_active as i64, id],
    )?;
    get_category(conn, id)
}

pub fn delete_category(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_category_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute("DELETE FROM categories WHERE id = ?1", [id])?;
    Ok(())
}

// --- Artículos genéricos ------------------------------------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GenericArticleResponse {
    pub id: i64,
    pub name: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub equivalence_count: i64,
    pub origin: String,
    pub is_active: bool,
    pub code: Option<String>,
    pub vat_rate: Option<f64>,
    pub keywords: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenericArticleRequest {
    pub name: String,
    pub category_id: Option<i64>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    pub code: Option<String>,
    pub vat_rate: Option<f64>,
    pub keywords: Option<String>,
    pub description: Option<String>,
}

/// Origen no reconocido → `Manual` (FR-002, research.md R3).
fn resolve_origin(raw: Option<&str>) -> &'static str {
    match raw {
        Some(s) if s.eq_ignore_ascii_case("predefinido") => "Predefinido",
        Some(s) if s.eq_ignore_ascii_case("manual") => "Manual",
        _ => "Manual",
    }
}

/// (id, name, category_id, origin, is_active, code, vat_rate, keywords, description) — fila
/// cruda antes de resolver el nombre de categoría y el contador de equivalencias.
type GenericArticleRow = (
    i64,
    String,
    Option<i64>,
    String,
    i64,
    Option<String>,
    Option<f64>,
    Option<String>,
    Option<String>,
);

fn get_generic_article_header(
    conn: &Connection,
    id: i64,
) -> Result<Option<GenericArticleResponse>, DomainError> {
    let row: Option<GenericArticleRow> = conn
        .query_row(
            "SELECT id, name, category_id, origin, is_active, code, vat_rate, keywords, description \
             FROM generic_articles WHERE id = ?1",
            [id],
            |row| {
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
                ))
            },
        )
        .optional()?;

    let Some((id, name, category_id, origin, is_active, code, vat_rate, keywords, description)) =
        row
    else {
        return Ok(None);
    };

    let category_name = match category_id {
        Some(cid) => conn
            .query_row("SELECT name FROM categories WHERE id = ?1", [cid], |r| {
                r.get(0)
            })
            .optional()?,
        None => None,
    };
    let equivalence_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM article_equivalences WHERE generic_article_id = ?1",
        [id],
        |r| r.get(0),
    )?;

    Ok(Some(GenericArticleResponse {
        id,
        name,
        category_id,
        category_name,
        equivalence_count,
        origin,
        is_active: is_active != 0,
        code,
        vat_rate,
        keywords,
        description,
    }))
}

pub fn list_generic_articles(
    conn: &Connection,
) -> Result<Vec<GenericArticleResponse>, DomainError> {
    let ids: Vec<i64> = {
        let mut stmt = conn.prepare("SELECT id FROM generic_articles ORDER BY name")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    ids.into_iter()
        .map(|id| {
            get_generic_article_header(conn, id).map(|r| r.expect("id venía de la propia tabla"))
        })
        .collect()
}

pub fn get_generic_article(
    conn: &Connection,
    id: i64,
) -> Result<GenericArticleResponse, DomainError> {
    get_generic_article_header(conn, id)?.ok_or(DomainError::NotFound)
}

/// Rechaza nombre duplicado (FR-001, research.md R2).
pub fn create_generic_article(
    conn: &Connection,
    request: GenericArticleRequest,
) -> Result<GenericArticleResponse, DomainError> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM generic_articles WHERE name = ?1",
            [&request.name],
            |r| r.get(0),
        )
        .optional()?;
    if existing.is_some() {
        return Err(DomainError::Conflict(format!(
            "Ya existe un artículo genérico con el nombre '{}'.",
            request.name
        )));
    }

    let origin = resolve_origin(request.origin.as_deref());
    conn.execute(
        "INSERT INTO generic_articles (name, category_id, origin, is_active, code, vat_rate, keywords, description) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            request.name,
            request.category_id,
            origin,
            request.is_active as i64,
            request.code,
            request.vat_rate,
            request.keywords,
            request.description,
        ],
    )?;
    get_generic_article(conn, conn.last_insert_rowid())
}

pub fn update_generic_article(
    conn: &Connection,
    id: i64,
    request: GenericArticleRequest,
) -> Result<GenericArticleResponse, DomainError> {
    if get_generic_article_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "UPDATE generic_articles SET name = ?1, category_id = ?2, is_active = ?3, code = ?4, \
         vat_rate = ?5, keywords = ?6, description = ?7 WHERE id = ?8",
        rusqlite::params![
            request.name,
            request.category_id,
            request.is_active as i64,
            request.code,
            request.vat_rate,
            request.keywords,
            request.description,
            id,
        ],
    )?;
    get_generic_article(conn, id)
}

pub fn delete_generic_article(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_generic_article_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute("DELETE FROM generic_articles WHERE id = ?1", [id])?;
    Ok(())
}

// --- Equivalencias (tabla ya existente desde specs/018) ------------------------------------------

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EquivalenceResponse {
    pub id: i64,
    pub specific_text: String,
    pub generic_article_id: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEquivalenceRequest {
    pub specific_text: String,
    pub generic_article_id: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EquivalenceFilter {
    pub generic_article_id: Option<i64>,
}

fn map_equivalence_row(row: &Row) -> rusqlite::Result<EquivalenceResponse> {
    Ok(EquivalenceResponse {
        id: row.get(0)?,
        specific_text: row.get(1)?,
        generic_article_id: row.get(2)?,
    })
}

pub fn list_equivalences(
    conn: &Connection,
    filter: &EquivalenceFilter,
) -> Result<Vec<EquivalenceResponse>, DomainError> {
    if let Some(generic_article_id) = filter.generic_article_id {
        let mut stmt = conn.prepare(
            "SELECT id, specific_text, generic_article_id FROM article_equivalences \
             WHERE generic_article_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([generic_article_id], map_equivalence_row)?;
        return rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(DomainError::from);
    }
    let mut stmt = conn.prepare(
        "SELECT id, specific_text, generic_article_id FROM article_equivalences ORDER BY id",
    )?;
    let rows = stmt.query_map([], map_equivalence_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

pub fn create_equivalence(
    conn: &Connection,
    request: CreateEquivalenceRequest,
) -> Result<EquivalenceResponse, DomainError> {
    conn.execute(
        "INSERT INTO article_equivalences (specific_text, generic_article_id) VALUES (?1, ?2)",
        rusqlite::params![request.specific_text, request.generic_article_id],
    )?;
    let id = conn.last_insert_rowid();
    conn.query_row(
        "SELECT id, specific_text, generic_article_id FROM article_equivalences WHERE id = ?1",
        [id],
        map_equivalence_row,
    )
    .map_err(DomainError::from)
}

pub fn delete_equivalence(conn: &Connection, id: i64) -> Result<(), DomainError> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM article_equivalences WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute("DELETE FROM article_equivalences WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn
    }

    fn category_request(name: &str) -> CategoryRequest {
        CategoryRequest {
            name: name.to_string(),
            description: None,
            parent_category_id: None,
            is_active: true,
        }
    }

    fn article_request(name: &str, origin: Option<&str>) -> GenericArticleRequest {
        GenericArticleRequest {
            name: name.to_string(),
            category_id: None,
            origin: origin.map(str::to_string),
            is_active: true,
            code: None,
            vat_rate: None,
            keywords: None,
            description: None,
        }
    }

    #[test]
    fn crea_y_actualiza_categoria() {
        let conn = conn_with_schema();
        let created = create_category(&conn, category_request("Alimentación")).unwrap();
        let updated =
            update_category(&conn, created.id, category_request("Alimentación fresca")).unwrap();
        assert_eq!(updated.name, "Alimentación fresca");
    }

    #[test]
    fn get_category_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_category(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn category_con_padre_resuelve_nombre_del_padre() {
        let conn = conn_with_schema();
        let parent = create_category(&conn, category_request("Alimentación")).unwrap();
        let mut child = category_request("Lácteos");
        child.parent_category_id = Some(parent.id);
        let created = create_category(&conn, child).unwrap();
        assert_eq!(
            created.parent_category_name.as_deref(),
            Some("Alimentación")
        );
    }

    #[test]
    fn crea_articulo_generico_sin_origin_usa_manual_fr002() {
        let conn = conn_with_schema();
        let created = create_generic_article(&conn, article_request("Leche", None)).unwrap();
        assert_eq!(created.origin, "Manual");
        assert_eq!(created.equivalence_count, 0);
    }

    #[test]
    fn crea_articulo_generico_con_origen_no_reconocido_usa_manual_fr002() {
        let conn = conn_with_schema();
        let created = create_generic_article(&conn, article_request("Pan", Some("Bogus"))).unwrap();
        assert_eq!(created.origin, "Manual");
    }

    #[test]
    fn crea_articulo_generico_con_origen_predefinido_lo_preserva() {
        let conn = conn_with_schema();
        let created =
            create_generic_article(&conn, article_request("Agua", Some("Predefinido"))).unwrap();
        assert_eq!(created.origin, "Predefinido");
    }

    #[test]
    fn crea_articulo_generico_duplicado_se_rechaza_fr001() {
        let conn = conn_with_schema();
        create_generic_article(&conn, article_request("Leche", None)).unwrap();
        let err = create_generic_article(&conn, article_request("Leche", None)).unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
    }

    #[test]
    fn get_generic_article_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_generic_article(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn equivalence_count_refleja_equivalencias_creadas() {
        let conn = conn_with_schema();
        let article = create_generic_article(&conn, article_request("Leche", None)).unwrap();
        create_equivalence(
            &conn,
            CreateEquivalenceRequest {
                specific_text: "leche pascual 1l".into(),
                generic_article_id: article.id,
            },
        )
        .unwrap();
        let refreshed = get_generic_article(&conn, article.id).unwrap();
        assert_eq!(refreshed.equivalence_count, 1);
    }

    #[test]
    fn list_equivalences_filtra_por_generic_article_id() {
        let conn = conn_with_schema();
        let a1 = create_generic_article(&conn, article_request("Leche", None)).unwrap();
        let a2 = create_generic_article(&conn, article_request("Pan", None)).unwrap();
        create_equivalence(
            &conn,
            CreateEquivalenceRequest {
                specific_text: "leche x".into(),
                generic_article_id: a1.id,
            },
        )
        .unwrap();
        create_equivalence(
            &conn,
            CreateEquivalenceRequest {
                specific_text: "pan y".into(),
                generic_article_id: a2.id,
            },
        )
        .unwrap();

        let filtered = list_equivalences(
            &conn,
            &EquivalenceFilter {
                generic_article_id: Some(a1.id),
            },
        )
        .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].specific_text, "leche x");

        let all = list_equivalences(&conn, &EquivalenceFilter::default()).unwrap();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn delete_equivalence_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            delete_equivalence(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn delete_equivalence_existente_funciona() {
        let conn = conn_with_schema();
        let article = create_generic_article(&conn, article_request("Leche", None)).unwrap();
        let equiv = create_equivalence(
            &conn,
            CreateEquivalenceRequest {
                specific_text: "leche x".into(),
                generic_article_id: article.id,
            },
        )
        .unwrap();
        delete_equivalence(&conn, equiv.id).unwrap();
        let remaining = list_equivalences(&conn, &EquivalenceFilter::default()).unwrap();
        assert!(remaining.is_empty());
    }
}
