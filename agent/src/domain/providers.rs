//! Proveedores y ubicaciones (`specs/020-agent-providers-locations`) — catálogo abierto de tipos
//! + CRUD, mismo patrón que `domain::tickets`/`domain::members`.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProviderResponse {
    pub id: i64,
    pub name: String,
    pub r#type: Option<String>,
    pub aliases: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderRequest {
    pub name: String,
    pub r#type: Option<String>,
    pub aliases: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocationResponse {
    pub id: i64,
    pub provider_id: i64,
    pub name: String,
    pub address: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub nif: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub r#type: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationRequest {
    pub provider_id: i64,
    pub name: String,
    pub address: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub nif: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub r#type: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LocationFilter {
    pub provider_id: Option<i64>,
}

fn default_true() -> bool {
    true
}

/// Resuelve un tipo de establecimiento contra el catálogo abierto (FR-001, research.md R1):
/// coincidencia insensible a mayúsculas devuelve la grafía canónica ya almacenada; si no hay
/// coincidencia, se añade tal cual se recibió. `None`/vacío no toca el catálogo.
pub fn resolve_type(conn: &Connection, raw: Option<&str>) -> Result<Option<String>, DomainError> {
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    let existing: Option<String> = conn
        .query_row(
            "SELECT name FROM provider_types WHERE name = ?1 COLLATE NOCASE",
            [raw],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(name) = existing {
        return Ok(Some(name));
    }

    conn.execute("INSERT INTO provider_types (name) VALUES (?1)", [raw])?;
    Ok(Some(raw.to_string()))
}

const PROVIDER_COLUMNS: &str = "id, name, type, aliases, is_active";

fn map_provider_row(row: &Row) -> rusqlite::Result<ProviderResponse> {
    let is_active: i64 = row.get(4)?;
    Ok(ProviderResponse {
        id: row.get(0)?,
        name: row.get(1)?,
        r#type: row.get(2)?,
        aliases: row.get(3)?,
        is_active: is_active != 0,
    })
}

fn get_provider_header(
    conn: &Connection,
    id: i64,
) -> Result<Option<ProviderResponse>, DomainError> {
    conn.query_row(
        &format!("SELECT {PROVIDER_COLUMNS} FROM providers WHERE id = ?1"),
        [id],
        map_provider_row,
    )
    .optional()
    .map_err(DomainError::from)
}

pub fn list_providers(conn: &Connection) -> Result<Vec<ProviderResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {PROVIDER_COLUMNS} FROM providers ORDER BY name"
    ))?;
    let rows = stmt.query_map([], map_provider_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

pub fn get_provider(conn: &Connection, id: i64) -> Result<ProviderResponse, DomainError> {
    get_provider_header(conn, id)?.ok_or(DomainError::NotFound)
}

/// Enlace automático de proveedor detectado por IA (`specs/031-agent-ticket-capture-vision`
/// FR-007) — mismos 3 niveles y mismo orden que `ProviderRepository.FindByNameOrAliasAsync` en
/// .NET: 1) nombre exacto (case-insensitive), 2) alias (lista separada por comas), 3) subcadena
/// del nombre (para resultados de OCR parciales). Solo entre proveedores activos.
pub fn find_by_name_or_alias(
    conn: &Connection,
    name: &str,
) -> Result<Option<ProviderResponse>, DomainError> {
    let normalized = name.trim();
    if normalized.is_empty() {
        return Ok(None);
    }

    let active = list_providers(conn)?
        .into_iter()
        .filter(|p| p.is_active)
        .collect::<Vec<_>>();

    if let Some(exact) = active
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(normalized))
    {
        return Ok(Some(exact.clone()));
    }

    if let Some(by_alias) = active.iter().find(|p| {
        p.aliases.as_deref().is_some_and(|aliases| {
            aliases
                .split(',')
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .any(|a| a.eq_ignore_ascii_case(normalized))
        })
    }) {
        return Ok(Some(by_alias.clone()));
    }

    let lower = normalized.to_lowercase();
    Ok(active
        .into_iter()
        .find(|p| p.name.to_lowercase().contains(&lower)))
}

/// Coincidencia exacta de nombre (case-sensitive, sin alias/subcadena) — distinta de
/// `find_by_name_or_alias`: la usa `create_from_ticket` (`specs/032-agent-telegram-bot`,
/// `ProviderUseCases.CreateFromTicketAsync` en .NET) para no duplicar un proveedor si dos tickets
/// seguidos detectan el mismo nombre exacto antes de que el primero se enlace.
fn get_by_exact_name(
    conn: &Connection,
    name: &str,
) -> Result<Option<ProviderResponse>, DomainError> {
    conn.query_row(
        &format!("SELECT {PROVIDER_COLUMNS} FROM providers WHERE name = ?1"),
        [name],
        map_provider_row,
    )
    .optional()
    .map_err(DomainError::from)
}

/// Da de alta un proveedor+ubicación a partir de los campos `Detected*` de un ticket ya procesado
/// por IA (`specs/031-agent-ticket-capture-vision` FR-007) — mismo flujo que
/// `ProviderUseCases.CreateFromTicketAsync`: si el ticket ya tiene proveedor, lo devuelve tal
/// cual (idempotente); si no tiene nombre detectado, error de validación; si ya existe un
/// proveedor con ese nombre exacto, reutiliza en vez de duplicar.
pub fn create_from_ticket(
    conn: &Connection,
    ticket_id: i64,
) -> Result<ProviderResponse, DomainError> {
    let ticket =
        crate::domain::tickets::get_header(conn, ticket_id)?.ok_or(DomainError::NotFound)?;

    if let Some(provider_id) = ticket.provider_id {
        return get_provider(conn, provider_id);
    }

    let name = ticket
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            DomainError::Validation(format!(
                "Ticket {ticket_id} has no detected provider name to create a provider from."
            ))
        })?;

    let provider = match get_by_exact_name(conn, name)? {
        Some(existing) => existing,
        None => create_provider(
            conn,
            ProviderRequest {
                name: name.to_string(),
                r#type: ticket.detected_provider_type.clone(),
                aliases: None,
                is_active: true,
            },
        )?,
    };

    let location = create_location(
        conn,
        LocationRequest {
            provider_id: provider.id,
            name: name.to_string(),
            address: ticket.detected_address.clone(),
            city: ticket.detected_city.clone(),
            postal_code: ticket.detected_postal_code.clone(),
            nif: ticket.detected_nif.clone(),
            phone: ticket.detected_phone.clone(),
            email: ticket.detected_email.clone(),
            website: ticket.detected_website.clone(),
            r#type: ticket.detected_provider_type.clone(),
            is_active: true,
        },
    )?;

    crate::domain::tickets::link_provider_and_clear_detected(
        conn,
        ticket_id,
        provider.id,
        location.id,
    )?;

    Ok(provider)
}

pub fn create_provider(
    conn: &Connection,
    request: ProviderRequest,
) -> Result<ProviderResponse, DomainError> {
    let resolved_type = resolve_type(conn, request.r#type.as_deref())?;
    conn.execute(
        "INSERT INTO providers (name, type, aliases, is_active) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            request.name,
            resolved_type,
            request.aliases,
            request.is_active as i64
        ],
    )?;
    get_provider(conn, conn.last_insert_rowid())
}

pub fn update_provider(
    conn: &Connection,
    id: i64,
    request: ProviderRequest,
) -> Result<ProviderResponse, DomainError> {
    if get_provider_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    let resolved_type = resolve_type(conn, request.r#type.as_deref())?;
    conn.execute(
        "UPDATE providers SET name = ?1, type = ?2, aliases = ?3, is_active = ?4 WHERE id = ?5",
        rusqlite::params![
            request.name,
            resolved_type,
            request.aliases,
            request.is_active as i64,
            id
        ],
    )?;
    get_provider(conn, id)
}

/// Rechaza el borrado si el proveedor tiene ubicaciones o tickets asociados (FR-002, research.md R2).
pub fn delete_provider(conn: &Connection, id: i64) -> Result<(), DomainError> {
    let provider = get_provider_header(conn, id)?.ok_or(DomainError::NotFound)?;

    let location_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM locations WHERE provider_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    let ticket_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tickets WHERE provider_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    if location_count > 0 || ticket_count > 0 {
        return Err(DomainError::Conflict(format!(
            "No se puede eliminar «{}»: tiene {location_count} ubicación(es) y {ticket_count} ticket(s) asociados. Desactívalo en su lugar.",
            provider.name
        )));
    }

    conn.execute("DELETE FROM providers WHERE id = ?1", [id])?;
    Ok(())
}

const LOCATION_COLUMNS: &str = "id, provider_id, name, address, city, postal_code, nif, phone, \
    email, website, type, is_active";

fn map_location_row(row: &Row) -> rusqlite::Result<LocationResponse> {
    let is_active: i64 = row.get(11)?;
    Ok(LocationResponse {
        id: row.get(0)?,
        provider_id: row.get(1)?,
        name: row.get(2)?,
        address: row.get(3)?,
        city: row.get(4)?,
        postal_code: row.get(5)?,
        nif: row.get(6)?,
        phone: row.get(7)?,
        email: row.get(8)?,
        website: row.get(9)?,
        r#type: row.get(10)?,
        is_active: is_active != 0,
    })
}

fn get_location_header(
    conn: &Connection,
    id: i64,
) -> Result<Option<LocationResponse>, DomainError> {
    conn.query_row(
        &format!("SELECT {LOCATION_COLUMNS} FROM locations WHERE id = ?1"),
        [id],
        map_location_row,
    )
    .optional()
    .map_err(DomainError::from)
}

pub fn list_locations(
    conn: &Connection,
    filter: &LocationFilter,
) -> Result<Vec<LocationResponse>, DomainError> {
    if let Some(provider_id) = filter.provider_id {
        let mut stmt = conn.prepare(&format!(
            "SELECT {LOCATION_COLUMNS} FROM locations WHERE provider_id = ?1 ORDER BY name"
        ))?;
        let rows = stmt.query_map([provider_id], map_location_row)?;
        return rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(DomainError::from);
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT {LOCATION_COLUMNS} FROM locations ORDER BY name"
    ))?;
    let rows = stmt.query_map([], map_location_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

pub fn get_location(conn: &Connection, id: i64) -> Result<LocationResponse, DomainError> {
    get_location_header(conn, id)?.ok_or(DomainError::NotFound)
}

pub fn create_location(
    conn: &Connection,
    request: LocationRequest,
) -> Result<LocationResponse, DomainError> {
    let resolved_type = resolve_type(conn, request.r#type.as_deref())?;
    conn.execute(
        "INSERT INTO locations (provider_id, name, address, city, postal_code, nif, phone, \
         email, website, type, is_active) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        rusqlite::params![
            request.provider_id,
            request.name,
            request.address,
            request.city,
            request.postal_code,
            request.nif,
            request.phone,
            request.email,
            request.website,
            resolved_type,
            request.is_active as i64,
        ],
    )?;
    get_location(conn, conn.last_insert_rowid())
}

pub fn update_location(
    conn: &Connection,
    id: i64,
    request: LocationRequest,
) -> Result<LocationResponse, DomainError> {
    if get_location_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    let resolved_type = resolve_type(conn, request.r#type.as_deref())?;
    conn.execute(
        "UPDATE locations SET name = ?1, address = ?2, city = ?3, postal_code = ?4, nif = ?5, \
         phone = ?6, email = ?7, website = ?8, type = ?9, is_active = ?10 WHERE id = ?11",
        rusqlite::params![
            request.name,
            request.address,
            request.city,
            request.postal_code,
            request.nif,
            request.phone,
            request.email,
            request.website,
            resolved_type,
            request.is_active as i64,
            id,
        ],
    )?;
    get_location(conn, id)
}

pub fn delete_location(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_location_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute("DELETE FROM locations WHERE id = ?1", [id])?;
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

    fn provider_request(name: &str, r#type: Option<&str>) -> ProviderRequest {
        ProviderRequest {
            name: name.to_string(),
            r#type: r#type.map(str::to_string),
            aliases: None,
            is_active: true,
        }
    }

    #[test]
    fn resolve_type_crea_entrada_nueva() {
        let conn = conn_with_schema();
        let resolved = resolve_type(&conn, Some("Supermercado")).unwrap();
        assert_eq!(resolved.as_deref(), Some("Supermercado"));
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM provider_types", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn resolve_type_reutiliza_grafia_canonica_insensible_a_mayusculas() {
        let conn = conn_with_schema();
        resolve_type(&conn, Some("Supermercado")).unwrap();
        let resolved = resolve_type(&conn, Some("supermercado")).unwrap();
        assert_eq!(resolved.as_deref(), Some("Supermercado")); // grafía original, no la nueva
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM provider_types", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1); // sin duplicar
    }

    #[test]
    fn resolve_type_none_no_toca_el_catalogo() {
        let conn = conn_with_schema();
        assert_eq!(resolve_type(&conn, None).unwrap(), None);
        assert_eq!(resolve_type(&conn, Some("  ")).unwrap(), None);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM provider_types", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn crea_y_consulta_proveedor() {
        let conn = conn_with_schema();
        let created =
            create_provider(&conn, provider_request("Mercadona", Some("Supermercado"))).unwrap();
        assert_eq!(get_provider(&conn, created.id).unwrap().name, "Mercadona");
    }

    #[test]
    fn get_provider_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            get_provider(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn update_provider_persiste_cambios() {
        let conn = conn_with_schema();
        let created = create_provider(&conn, provider_request("Mercadona", None)).unwrap();
        let updated =
            update_provider(&conn, created.id, provider_request("Mercadona SA", None)).unwrap();
        assert_eq!(updated.name, "Mercadona SA");
    }

    #[test]
    fn delete_provider_sin_dependientes_funciona() {
        let conn = conn_with_schema();
        let created = create_provider(&conn, provider_request("Sin deps", None)).unwrap();
        delete_provider(&conn, created.id).unwrap();
        assert!(matches!(
            get_provider(&conn, created.id),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn delete_provider_con_ubicacion_se_rechaza_fr002() {
        let conn = conn_with_schema();
        let provider = create_provider(&conn, provider_request("Con ubicación", None)).unwrap();
        create_location(
            &conn,
            LocationRequest {
                provider_id: provider.id,
                name: "Local 1".into(),
                address: None,
                city: None,
                postal_code: None,
                nif: None,
                phone: None,
                email: None,
                website: None,
                r#type: None,
                is_active: true,
            },
        )
        .unwrap();

        let err = delete_provider(&conn, provider.id).unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
    }

    #[test]
    fn delete_provider_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            delete_provider(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn list_locations_filtra_por_provider_id() {
        let conn = conn_with_schema();
        let p1 = create_provider(&conn, provider_request("P1", None)).unwrap();
        let p2 = create_provider(&conn, provider_request("P2", None)).unwrap();
        for (provider_id, name) in [(p1.id, "L1"), (p2.id, "L2")] {
            create_location(
                &conn,
                LocationRequest {
                    provider_id,
                    name: name.into(),
                    address: None,
                    city: None,
                    postal_code: None,
                    nif: None,
                    phone: None,
                    email: None,
                    website: None,
                    r#type: None,
                    is_active: true,
                },
            )
            .unwrap();
        }

        let filtered = list_locations(
            &conn,
            &LocationFilter {
                provider_id: Some(p1.id),
            },
        )
        .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "L1");

        let all = list_locations(&conn, &LocationFilter::default()).unwrap();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn delete_location_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            delete_location(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }

    /// Inserta un ticket "procesado por IA" (specs/031) sin proveedor enlazado, con campos
    /// `Detected*` — el mismo estado en el que un ticket queda cuando el establecimiento
    /// detectado no coincide con ningún proveedor del catálogo.
    fn seed_unlinked_ticket(conn: &Connection, description: Option<&str>) -> i64 {
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, received_date, \
             registered_by_member_id, processing_status, validation_status, type, entry_method, \
             detected_provider_type, detected_address, detected_city) \
             VALUES (?1, '2026-08-25', 0, CURRENT_TIMESTAMP, 1, 'Completed', 'Pending', 'Gasto', \
             'Telegram', 'Supermercado', 'Calle Test 1', 'Valencia')",
            [description.unwrap_or("")],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn create_from_ticket_ticket_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            create_from_ticket(&conn, 999),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn create_from_ticket_ya_enlazado_es_idempotente_fr007() {
        let conn = conn_with_schema();
        let provider = create_provider(&conn, provider_request("Mercadona", None)).unwrap();
        let ticket_id = seed_unlinked_ticket(&conn, Some("Mercadona"));
        conn.execute(
            "UPDATE tickets SET provider_id = ?1 WHERE id = ?2",
            rusqlite::params![provider.id, ticket_id],
        )
        .unwrap();

        let result = create_from_ticket(&conn, ticket_id).unwrap();
        assert_eq!(result.id, provider.id);
        // No ha creado un segundo proveedor.
        assert_eq!(list_providers(&conn).unwrap().len(), 1);
    }

    #[test]
    fn create_from_ticket_sin_nombre_detectado_da_error_de_validacion() {
        let conn = conn_with_schema();
        let ticket_id = seed_unlinked_ticket(&conn, None);
        assert!(matches!(
            create_from_ticket(&conn, ticket_id),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn create_from_ticket_crea_provider_y_location_y_limpia_detected_fr007() {
        let conn = conn_with_schema();
        let ticket_id = seed_unlinked_ticket(&conn, Some("Mercadona Nuevo"));

        let provider = create_from_ticket(&conn, ticket_id).unwrap();
        assert_eq!(provider.name, "Mercadona Nuevo");
        assert_eq!(provider.r#type.as_deref(), Some("Supermercado"));

        let locations = list_locations(
            &conn,
            &LocationFilter {
                provider_id: Some(provider.id),
            },
        )
        .unwrap();
        assert_eq!(locations.len(), 1);
        assert_eq!(locations[0].city.as_deref(), Some("Valencia"));

        let ticket = crate::domain::tickets::get_header(&conn, ticket_id)
            .unwrap()
            .unwrap();
        assert_eq!(ticket.provider_id, Some(provider.id));
        assert_eq!(ticket.location_id, Some(locations[0].id));
        assert!(ticket.detected_provider_type.is_none());
        assert!(ticket.detected_address.is_none());
    }

    #[test]
    fn create_from_ticket_reutiliza_provider_existente_con_mismo_nombre_exacto() {
        let conn = conn_with_schema();
        let existing = create_provider(&conn, provider_request("Carrefour", None)).unwrap();
        let ticket_id = seed_unlinked_ticket(&conn, Some("Carrefour"));

        let result = create_from_ticket(&conn, ticket_id).unwrap();
        assert_eq!(result.id, existing.id);
        assert_eq!(list_providers(&conn).unwrap().len(), 1); // no duplica
    }
}
