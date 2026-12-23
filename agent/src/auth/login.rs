//! Validación local de credenciales (FR-004) — el login SIEMPRE se valida en el agente, nunca en
//! Cloudflare. Reutiliza el esquema del sistema .NET actual (BCrypt sobre `password_hash`, D004
//! de `Docs/DecisionesArquitectura.md`) sobre el subconjunto mínimo de `specs/012-member-management`
//! definido en la migración V1 (ver "Nota de alcance" de `tasks.md`).

use rusqlite::Connection;

#[derive(Debug, thiserror::Error)]
pub enum LoginError {
    #[error("credenciales inválidas")]
    InvalidCredentials,
    #[error("error de base de datos: {0}")]
    Db(#[from] rusqlite::Error),
}

pub struct AuthenticatedMember {
    pub member_id: i64,
    pub username: String,
    pub role: String,
}

pub fn validate_credentials(
    conn: &Connection,
    username: &str,
    password: &str,
) -> Result<AuthenticatedMember, LoginError> {
    let mut stmt = conn.prepare(
        "SELECT id, username, password_hash, role FROM members \
         WHERE username = ?1 AND password_hash IS NOT NULL AND is_active = 1",
    )?;
    let mut rows = stmt.query(rusqlite::params![username])?;

    let row = rows.next()?.ok_or(LoginError::InvalidCredentials)?;
    let member_id: i64 = row.get(0)?;
    let db_username: String = row.get(1)?;
    let password_hash: String = row.get(2)?;
    let role: String = row.get(3)?;

    // Mismo mensaje genérico para usuario inexistente y contraseña incorrecta (RF6.2 de
    // specs/006-rest-api-and-auth) — no distingue cuál de los dos falló.
    let valid = bcrypt::verify(password, &password_hash).unwrap_or(false);
    if !valid {
        return Err(LoginError::InvalidCredentials);
    }

    Ok(AuthenticatedMember {
        member_id,
        username: db_username,
        role,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn setup_with_admin(password: &str) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        storage::seed_admin_if_empty(&conn, password).unwrap();
        conn
    }

    #[test]
    fn credenciales_correctas_autentican() {
        let conn = setup_with_admin("admin123");
        let member = validate_credentials(&conn, "admin", "admin123").unwrap();
        assert_eq!(member.username, "admin");
        assert_eq!(member.role, "Admin");
    }

    #[test]
    fn contrasena_incorrecta_falla() {
        let conn = setup_with_admin("admin123");
        assert!(matches!(
            validate_credentials(&conn, "admin", "incorrecta"),
            Err(LoginError::InvalidCredentials)
        ));
    }

    #[test]
    fn usuario_inexistente_falla_con_el_mismo_error_generico() {
        let conn = setup_with_admin("admin123");
        assert!(matches!(
            validate_credentials(&conn, "no-existe", "cualquiera"),
            Err(LoginError::InvalidCredentials)
        ));
    }
}
