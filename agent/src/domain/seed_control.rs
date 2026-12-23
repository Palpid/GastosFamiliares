//! Control de semillas (`odd/tasks/065-seed-options.md`): estado, carga de la semilla base, carga
//! de la semilla de demostración y reinicio de la base de datos conservando al administrador.

use crate::domain::backups;
use crate::domain::tickets::DomainError;
use crate::storage::seed_data::{self, DemoAlreadyLoaded, InsertedCounts};
use rusqlite::Connection;
use serde::Serialize;
use std::path::Path;

/// Texto que el usuario debe escribir para confirmar el reinicio.
pub const RESET_CONFIRMATION: &str = "REINICIAR";

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeedStatus {
    pub base_loaded: bool,
    pub demo_loaded: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct SeedResult {
    pub inserted: InsertedCounts,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ResetResult {
    pub backup: String,
}

pub fn status(conn: &Connection) -> Result<SeedStatus, DomainError> {
    Ok(SeedStatus {
        base_loaded: seed_data::is_base_loaded(conn)?,
        demo_loaded: seed_data::is_demo_loaded(conn)?,
    })
}

/// Idempotente: si ya hay datos base no los duplica.
pub fn load_base(conn: &Connection) -> Result<SeedResult, DomainError> {
    let inserted = seed_data::seed_base_counted(conn)
        .map_err(|e| DomainError::Internal(format!("No se pudo cargar la semilla base: {e}")))?;
    Ok(SeedResult { inserted })
}

/// `Conflict` (409) si la demostración ya está cargada.
pub fn load_demo(conn: &Connection) -> Result<SeedResult, DomainError> {
    match seed_data::seed_demo(conn) {
        Ok(inserted) => Ok(SeedResult { inserted }),
        Err(e) if e.downcast_ref::<DemoAlreadyLoaded>().is_some() => {
            Err(DomainError::Conflict(e.to_string()))
        }
        Err(e) => Err(DomainError::Internal(format!(
            "No se pudieron cargar los datos de ejemplo: {e}"
        ))),
    }
}

/// Exige la confirmación escrita, crea un backup y vacía los datos conservando al administrador.
/// Devuelve el nombre del fichero de backup.
pub fn reset(
    conn: &Connection,
    data_dir: &Path,
    confirm: &str,
) -> Result<ResetResult, DomainError> {
    if confirm != RESET_CONFIRMATION {
        return Err(DomainError::Validation(format!(
            "Confirmación incorrecta: escribe {RESET_CONFIRMATION} para reiniciar la base de datos"
        )));
    }
    let backup = backups::create_backup(conn, data_dir)?;
    seed_data::reset_keep_admin(conn).map_err(|e| {
        DomainError::Internal(format!("No se pudo reiniciar la base de datos: {e}"))
    })?;
    Ok(ResetResult {
        backup: backup.filename,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_admin() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        storage::seed_admin_if_empty(&conn, "admin123").unwrap();
        conn
    }

    #[test]
    fn estado_refleja_base_y_demo() {
        let conn = conn_with_admin();
        assert_eq!(
            status(&conn).unwrap(),
            SeedStatus {
                base_loaded: false,
                demo_loaded: false
            }
        );
        load_base(&conn).unwrap();
        load_demo(&conn).unwrap();
        assert_eq!(
            status(&conn).unwrap(),
            SeedStatus {
                base_loaded: true,
                demo_loaded: true
            }
        );
    }

    #[test]
    fn load_base_devuelve_solo_lo_insertado_y_es_idempotente() {
        let conn = conn_with_admin();
        let first = load_base(&conn).unwrap();
        assert_eq!(first.inserted["categories"], 10);
        assert_eq!(first.inserted["mcp_prompts"], 2);
        let second = load_base(&conn).unwrap();
        assert!(second.inserted.values().all(|n| *n == 0));
    }

    #[test]
    fn load_demo_dos_veces_devuelve_conflict() {
        let conn = conn_with_admin();
        let first = load_demo(&conn).unwrap();
        assert_eq!(first.inserted["members"], 3);
        assert!(matches!(load_demo(&conn), Err(DomainError::Conflict(_))));
    }

    #[test]
    fn reset_con_confirmacion_incorrecta_es_validacion_y_no_borra() {
        let conn = conn_with_admin();
        load_demo(&conn).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let err = reset(&conn, dir.path(), "reiniciar").unwrap_err();
        assert!(matches!(err, DomainError::Validation(_)));
        let tickets: i64 = conn
            .query_row("SELECT COUNT(*) FROM tickets", [], |r| r.get(0))
            .unwrap();
        assert!(tickets > 0);
    }

    #[test]
    fn reset_crea_backup_antes_de_borrar() {
        let conn = conn_with_admin();
        load_base(&conn).unwrap();
        load_demo(&conn).unwrap();
        let dir = tempfile::tempdir().unwrap();

        let result = reset(&conn, dir.path(), RESET_CONFIRMATION).unwrap();

        let backup_dir = backups::resolve_backup_dir(&conn, dir.path()).unwrap();
        let backup_path = backup_dir.join(&result.backup);
        assert!(backup_path.exists());
        // El backup contiene los datos previos al reinicio.
        let backup_conn = Connection::open(&backup_path).unwrap();
        let backed_up_tickets: i64 = backup_conn
            .query_row("SELECT COUNT(*) FROM tickets", [], |r| r.get(0))
            .unwrap();
        assert!(backed_up_tickets > 0);
        let members: i64 = conn
            .query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))
            .unwrap();
        assert_eq!(members, 1);
        assert!(!status(&conn).unwrap().demo_loaded);
        assert!(!status(&conn).unwrap().base_loaded);
    }
}
