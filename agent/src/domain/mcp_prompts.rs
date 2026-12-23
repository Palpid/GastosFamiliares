//! Prompts MCP estándar (`specs/043-mcp-standard-prompts`): catálogo de prompts editable desde el
//! backoffice, expuesto vía el primitivo `prompts` del protocolo MCP (`prompts/list`/
//! `prompts/get`) — ver research.md Decisiones 1-2 (`mcp-gateway/bin/mcp-server/src/tools.rs`
//! implementa `list_prompts`/`get_prompt` manuales sobre las rutas HTTP de este módulo).

use crate::domain::tickets::DomainError;
use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PromptArgumentDef {
    pub name: String,
    pub description: Option<String>,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpPrompt {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub content: String,
    pub arguments: Vec<PromptArgumentDef>,
    pub is_public: bool,
    pub is_factory: bool,
    /// data-model.md: solo `true` si `factory_content` existe y difiere de `content` — decide si
    /// el backoffice ofrece "Restaurar" (T011/FR-010a).
    pub has_factory_original: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptInput {
    pub name: String,
    pub description: Option<String>,
    pub content: String,
    pub arguments: Vec<PromptArgumentDef>,
}

/// `GET /api/mcp-prompts/public/{name}` — respuesta ya resuelta (research.md Decisión 4).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPrompt {
    pub name: String,
    pub description: Option<String>,
    pub content: String,
}

const SELECT_COLUMNS: &str =
    "id, name, description, content, arguments, is_public, is_factory, factory_content";

fn from_row(row: &Row) -> rusqlite::Result<McpPrompt> {
    let content: String = row.get(3)?;
    let arguments_json: String = row.get(4)?;
    let is_factory: bool = row.get(6)?;
    let factory_content: Option<String> = row.get(7)?;

    let arguments: Vec<PromptArgumentDef> =
        serde_json::from_str(&arguments_json).unwrap_or_default();
    let has_factory_original =
        is_factory && factory_content.as_deref().is_some_and(|fc| fc != content);

    Ok(McpPrompt {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        content,
        arguments,
        is_public: row.get(5)?,
        is_factory,
        has_factory_original,
    })
}

pub fn list_all(conn: &rusqlite::Connection) -> Result<Vec<McpPrompt>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {SELECT_COLUMNS} FROM mcp_prompts ORDER BY id"
    ))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_by_id(conn: &rusqlite::Connection, id: i64) -> Result<Option<McpPrompt>, DomainError> {
    conn.query_row(
        &format!("SELECT {SELECT_COLUMNS} FROM mcp_prompts WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()
    .map_err(DomainError::from)
}

fn fetch_or_not_found(conn: &rusqlite::Connection, id: i64) -> Result<McpPrompt, DomainError> {
    get_by_id(conn, id)?.ok_or(DomainError::NotFound)
}

/// FR-002/Edge Cases: `None` tanto si no existe como si existe pero no es público — nunca
/// distinguible desde fuera.
pub fn get_public_by_name(
    conn: &rusqlite::Connection,
    name: &str,
) -> Result<Option<McpPrompt>, DomainError> {
    conn.query_row(
        &format!("SELECT {SELECT_COLUMNS} FROM mcp_prompts WHERE name = ?1 AND is_public = 1"),
        [name],
        from_row,
    )
    .optional()
    .map_err(DomainError::from)
}

pub fn list_public(conn: &rusqlite::Connection) -> Result<Vec<McpPrompt>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {SELECT_COLUMNS} FROM mcp_prompts WHERE is_public = 1 ORDER BY id"
    ))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// research.md Decisión 4: buscar-y-reemplazar simple, sin motor de plantillas — un `{{nombre}}`
/// sin valor en `args` se deja tal cual (nunca se inventa ni se vacía).
pub fn resolve_content(content: &str, args: &HashMap<String, String>) -> String {
    let mut resolved = content.to_string();
    for (name, value) in args {
        resolved = resolved.replace(&format!("{{{{{name}}}}}"), value);
    }
    resolved
}

fn name_taken(
    conn: &rusqlite::Connection,
    name: &str,
    exclude_id: Option<i64>,
) -> Result<bool, DomainError> {
    let taken: bool = match exclude_id {
        Some(id) => conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_prompts WHERE name = ?1 AND id != ?2)",
            rusqlite::params![name, id],
            |row| row.get(0),
        )?,
        None => conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_prompts WHERE name = ?1)",
            [name],
            |row| row.get(0),
        )?,
    };
    Ok(taken)
}

/// FR-007: `name` único — error de validación explícito, nunca un `INSERT OR REPLACE` ni un
/// sufijo automático. Un prompt creado a mano nace privado y no de fábrica.
pub fn create(conn: &rusqlite::Connection, input: PromptInput) -> Result<McpPrompt, DomainError> {
    if name_taken(conn, &input.name, None)? {
        return Err(DomainError::Validation(format!(
            "Ya existe un prompt con el nombre '{}'",
            input.name
        )));
    }
    let arguments_json = serde_json::to_string(&input.arguments)
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    conn.execute(
        "INSERT INTO mcp_prompts (name, description, content, arguments, is_public, is_factory, factory_content) \
         VALUES (?1, ?2, ?3, ?4, 0, 0, NULL)",
        rusqlite::params![input.name, input.description, input.content, arguments_json],
    )?;
    let id = conn.last_insert_rowid();
    fetch_or_not_found(conn, id)
}

/// FR-010: válido tanto para prompts de fábrica como para no fábrica — no toca
/// `is_public`/`is_factory`/`factory_content`.
pub fn update(
    conn: &rusqlite::Connection,
    id: i64,
    input: PromptInput,
) -> Result<McpPrompt, DomainError> {
    fetch_or_not_found(conn, id)?;
    if name_taken(conn, &input.name, Some(id))? {
        return Err(DomainError::Validation(format!(
            "Ya existe un prompt con el nombre '{}'",
            input.name
        )));
    }
    let arguments_json = serde_json::to_string(&input.arguments)
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    conn.execute(
        "UPDATE mcp_prompts SET name = ?1, description = ?2, content = ?3, arguments = ?4, \
         updated_at = datetime('now') WHERE id = ?5",
        rusqlite::params![
            input.name,
            input.description,
            input.content,
            arguments_json,
            id
        ],
    )?;
    fetch_or_not_found(conn, id)
}

pub fn set_visibility(
    conn: &rusqlite::Connection,
    id: i64,
    is_public: bool,
) -> Result<McpPrompt, DomainError> {
    fetch_or_not_found(conn, id)?;
    conn.execute(
        "UPDATE mcp_prompts SET is_public = ?1, updated_at = datetime('now') WHERE id = ?2",
        rusqlite::params![is_public, id],
    )?;
    fetch_or_not_found(conn, id)
}

/// FR-010a/Edge Cases: copia `factory_content` a `content` — error de validación explícito si el
/// prompt no es de fábrica (no hay ningún original al que volver).
pub fn restore_factory(conn: &rusqlite::Connection, id: i64) -> Result<McpPrompt, DomainError> {
    let prompt = fetch_or_not_found(conn, id)?;
    if !prompt.is_factory {
        return Err(DomainError::Validation(
            "Este prompt no es de fábrica: no hay ningún original al que restaurar".to_string(),
        ));
    }
    conn.execute(
        "UPDATE mcp_prompts SET content = factory_content, updated_at = datetime('now') WHERE id = ?1",
        [id],
    )?;
    fetch_or_not_found(conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;
    use rusqlite::Connection;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn
    }

    fn sample_input(name: &str) -> PromptInput {
        PromptInput {
            name: name.to_string(),
            description: Some("Descripción de prueba".to_string()),
            content: "Contenido con {{arg1}}".to_string(),
            arguments: vec![PromptArgumentDef {
                name: "arg1".to_string(),
                description: None,
                required: false,
            }],
        }
    }

    #[test]
    fn list_all_vacio_al_principio() {
        let conn = conn_with_schema();
        assert!(list_all(&conn).unwrap().is_empty());
    }

    #[test]
    fn list_all_con_prompts_de_ambos_tipos() {
        let conn = conn_with_schema();
        let created = create(&conn, sample_input("uno")).unwrap();
        conn.execute(
            "UPDATE mcp_prompts SET is_factory = 1, factory_content = content WHERE id = ?1",
            [created.id],
        )
        .unwrap();
        create(&conn, sample_input("dos")).unwrap();

        let all = list_all(&conn).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|p| p.is_factory));
        assert!(all.iter().any(|p| !p.is_factory));
    }

    #[test]
    fn get_by_id_inexistente_devuelve_none() {
        let conn = conn_with_schema();
        assert!(get_by_id(&conn, 999).unwrap().is_none());
    }

    #[test]
    fn resolve_content_sustituye_varios_argumentos() {
        let mut args = HashMap::new();
        args.insert("mes".to_string(), "agosto".to_string());
        args.insert("anio".to_string(), "2026".to_string());
        let resolved = resolve_content("Cierre de {{mes}} de {{anio}}", &args);
        assert_eq!(resolved, "Cierre de agosto de 2026");
    }

    #[test]
    fn resolve_content_argumento_no_proporcionado_se_deja_tal_cual() {
        let args = HashMap::new();
        let resolved = resolve_content("Cierre de {{mes}}", &args);
        assert_eq!(resolved, "Cierre de {{mes}}");
    }

    #[test]
    fn resolve_content_sin_placeholders_no_cambia_nada() {
        let args = HashMap::new();
        let resolved = resolve_content("Contenido fijo", &args);
        assert_eq!(resolved, "Contenido fijo");
    }

    #[test]
    fn get_public_by_name_solo_devuelve_publicos() {
        let conn = conn_with_schema();
        let created = create(&conn, sample_input("privado")).unwrap();
        assert!(get_public_by_name(&conn, "privado").unwrap().is_none());

        set_visibility(&conn, created.id, true).unwrap();
        assert!(get_public_by_name(&conn, "privado").unwrap().is_some());
    }

    #[test]
    fn get_public_by_name_inexistente_devuelve_none() {
        let conn = conn_with_schema();
        assert!(get_public_by_name(&conn, "no-existe").unwrap().is_none());
    }

    #[test]
    fn list_public_solo_incluye_publicos() {
        let conn = conn_with_schema();
        let publico = create(&conn, sample_input("publico")).unwrap();
        create(&conn, sample_input("privado")).unwrap();
        set_visibility(&conn, publico.id, true).unwrap();

        let public_list = list_public(&conn).unwrap();
        assert_eq!(public_list.len(), 1);
        assert_eq!(public_list[0].name, "publico");
    }

    #[test]
    fn create_valido() {
        let conn = conn_with_schema();
        let created = create(&conn, sample_input("nuevo")).unwrap();
        assert_eq!(created.name, "nuevo");
        assert!(!created.is_public);
        assert!(!created.is_factory);
        assert_eq!(created.arguments.len(), 1);
    }

    #[test]
    fn create_nombre_duplicado_falla() {
        let conn = conn_with_schema();
        create(&conn, sample_input("repetido")).unwrap();
        assert!(matches!(
            create(&conn, sample_input("repetido")),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn update_permite_editar_fabrica_y_no_fabrica() {
        let conn = conn_with_schema();
        let created = create(&conn, sample_input("editable")).unwrap();
        conn.execute(
            "UPDATE mcp_prompts SET is_factory = 1, factory_content = content WHERE id = ?1",
            [created.id],
        )
        .unwrap();

        let mut input = sample_input("editable");
        input.content = "Contenido editado".to_string();
        let updated = update(&conn, created.id, input).unwrap();
        assert_eq!(updated.content, "Contenido editado");
        assert!(updated.is_factory);
    }

    #[test]
    fn update_nombre_duplicado_excluyendo_a_si_mismo() {
        let conn = conn_with_schema();
        create(&conn, sample_input("uno")).unwrap();
        let dos = create(&conn, sample_input("dos")).unwrap();

        // Renombrar "dos" a "dos" de nuevo no debe fallar (excluye su propio id).
        assert!(update(&conn, dos.id, sample_input("dos")).is_ok());
        // Renombrarlo a "uno" sí debe fallar.
        assert!(matches!(
            update(&conn, dos.id, sample_input("uno")),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn set_visibility_cambia_el_estado() {
        let conn = conn_with_schema();
        let created = create(&conn, sample_input("prompt")).unwrap();
        let made_public = set_visibility(&conn, created.id, true).unwrap();
        assert!(made_public.is_public);
        let made_private = set_visibility(&conn, created.id, false).unwrap();
        assert!(!made_private.is_public);
    }

    #[test]
    fn restore_factory_restaura_correctamente() {
        let conn = conn_with_schema();
        let created = create(&conn, sample_input("fabrica")).unwrap();
        conn.execute(
            "UPDATE mcp_prompts SET is_factory = 1, factory_content = content WHERE id = ?1",
            [created.id],
        )
        .unwrap();
        conn.execute(
            "UPDATE mcp_prompts SET content = 'Editado a mano' WHERE id = ?1",
            [created.id],
        )
        .unwrap();

        let edited = get_by_id(&conn, created.id).unwrap().unwrap();
        assert!(edited.has_factory_original);

        let restored = restore_factory(&conn, created.id).unwrap();
        assert_eq!(restored.content, created.content);
        assert!(!restored.has_factory_original);
    }

    #[test]
    fn restore_factory_falla_sobre_prompt_no_de_fabrica() {
        let conn = conn_with_schema();
        let created = create(&conn, sample_input("no-fabrica")).unwrap();
        assert!(matches!(
            restore_factory(&conn, created.id),
            Err(DomainError::Validation(_))
        ));
    }
}
