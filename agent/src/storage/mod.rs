//! Persistencia local del agente — SQLite embebido (research.md R3), SQL explícito, sin ORM
//! (continúa el espíritu del Principio II de la constitución del sistema .NET actual).

pub mod migrations;
pub mod seed_data;

use rusqlite::Connection;
use std::path::Path;

/// Abre (o crea) la base de datos local y aplica las migraciones pendientes.
pub fn open(db_path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(db_path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrations::run_migrations(&conn)?;
    Ok(conn)
}

/// Siembra el usuario `admin` si la tabla `members` está vacía — mismo patrón que
/// `SeedDataService.SeedAdminMemberAsync` del sistema .NET actual (D013 de
/// `Docs/DecisionesArquitectura.md`): contraseña inicial configurable, con fallback `"admin123"`.
/// `specs/027-agent-seed-data` FR-001: además del login (`username`/`password_hash`/`role`), fija
/// el resto de campos del admin de la semilla .NET (nombre, Telegram, permisos, ingreso).
pub fn seed_admin_if_empty(conn: &Connection, initial_password: &str) -> anyhow::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }

    let hash = bcrypt::hash(initial_password, bcrypt::DEFAULT_COST)?;
    conn.execute(
        "INSERT INTO members (username, password_hash, role, is_active, name, telegram_id, permissions, monthly_income) \
         VALUES ('admin', ?1, 'Admin', 1, 'Administrador', 100001, 'all', 0)",
        rusqlite::params![hash],
    )?;
    tracing::info!("Usuario admin sembrado (primer arranque)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siembra_admin_una_sola_vez() {
        let conn = Connection::open_in_memory().unwrap();
        migrations::run_migrations(&conn).unwrap();

        seed_admin_if_empty(&conn, "admin123").unwrap();
        seed_admin_if_empty(&conn, "otra-password").unwrap(); // no debe duplicar ni sobrescribir

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);

        let hash: String = conn
            .query_row(
                "SELECT password_hash FROM members WHERE username='admin'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(bcrypt::verify("admin123", &hash).unwrap());
    }
}
