//! Ajustes generales clave/valor (`specs/022-agent-settings`) — mecanismo genérico que futuras
//! capacidades (Telegram, IA) reutilizarán, mismo espíritu que `ISettingsProvider` del backend
//! .NET (Principio VI de la constitución).

use crate::domain::tickets::DomainError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SettingItem {
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    #[serde(default)]
    pub settings: Vec<SettingItem>,
}

/// Lee una única clave — usado por capacidades que solo necesitan un ajuste puntual (p. ej.
/// `Vision:Provider`/`Vision:ApiKey` en `specs/031-agent-ticket-capture-vision`) sin traerse todo
/// `get_all`.
pub fn get_one(conn: &Connection, key: &str) -> Result<Option<String>, DomainError> {
    use rusqlite::OptionalExtension;
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
    .map_err(DomainError::from)
}

pub fn get_all(conn: &Connection) -> Result<SettingsPayload, DomainError> {
    let mut stmt = conn.prepare("SELECT key, value, updated_at FROM settings ORDER BY key")?;
    let settings = stmt
        .query_map([], |row| {
            Ok(SettingItem {
                key: row.get(0)?,
                value: row.get(1)?,
                updated_at: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SettingsPayload { settings })
}

/// Upsert de una o varias claves (FR-001, research.md R1) — crea la clave si no existe, actualiza
/// si ya existía.
pub fn set_many(
    conn: &Connection,
    payload: SettingsPayload,
) -> Result<SettingsPayload, DomainError> {
    for item in &payload.settings {
        conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
            rusqlite::params![item.key, item.value],
        )?;
    }
    get_all(conn)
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

    #[test]
    fn get_all_vacio_al_principio() {
        let conn = conn_with_schema();
        assert!(get_all(&conn).unwrap().settings.is_empty());
    }

    #[test]
    fn set_many_crea_claves_nuevas() {
        let conn = conn_with_schema();
        let result = set_many(
            &conn,
            SettingsPayload {
                settings: vec![SettingItem {
                    key: "Vision:Provider".into(),
                    value: "openai".into(),
                    updated_at: None,
                }],
            },
        )
        .unwrap();
        assert_eq!(result.settings.len(), 1);
        assert_eq!(result.settings[0].value, "openai");
    }

    #[test]
    fn set_many_actualiza_clave_existente_upsert() {
        let conn = conn_with_schema();
        set_many(
            &conn,
            SettingsPayload {
                settings: vec![SettingItem {
                    key: "K".into(),
                    value: "v1".into(),
                    updated_at: None,
                }],
            },
        )
        .unwrap();
        let result = set_many(
            &conn,
            SettingsPayload {
                settings: vec![SettingItem {
                    key: "K".into(),
                    value: "v2".into(),
                    updated_at: None,
                }],
            },
        )
        .unwrap();

        assert_eq!(result.settings.len(), 1); // no duplica la fila
        assert_eq!(result.settings[0].value, "v2");
    }

    #[test]
    fn set_many_con_lista_vacia_no_falla() {
        let conn = conn_with_schema();
        let result = set_many(&conn, SettingsPayload::default()).unwrap();
        assert!(result.settings.is_empty());
    }
}
