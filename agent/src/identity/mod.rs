//! Identidad criptográfica del agente (FR-002) y secretos locales derivados.
//!
//! La identidad (par de claves Ed25519) persiste entre reinicios y actualizaciones — se genera
//! una única vez, en el primer arranque, y nunca se regenera mientras el fichero exista.

pub mod instance_id;

use ed25519_dalek::{SigningKey, VerifyingKey};
use rand_core::OsRng;
use std::fs;
use std::io;
use std::path::Path;

pub struct AgentIdentity {
    pub signing_key: SigningKey,
}

impl AgentIdentity {
    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key.verifying_key()
    }

    /// Carga la identidad persistida en `path`, o genera una nueva si no existe (primer arranque).
    pub fn load_or_generate(path: &Path) -> io::Result<Self> {
        let bytes = load_or_generate_secret(path)?;
        let signing_key = SigningKey::from_bytes(&bytes);
        Ok(Self { signing_key })
    }
}

/// Carga un secreto local de 32 bytes desde `path`, generándolo aleatoriamente si no existe.
/// Compartido por la identidad de conexión (FR-002) y por la clave de firma de sesión
/// (research.md R7) — ambas son "un secreto de 32 bytes persistido en un fichero local con
/// permisos restringidos", la única diferencia es cómo se interpreta después.
pub fn load_or_generate_secret(path: &Path) -> io::Result<[u8; 32]> {
    if path.exists() {
        let data = fs::read(path)?;
        data.as_slice().try_into().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{} tiene un tamaño inesperado (se esperaban 32 bytes)",
                    path.display()
                ),
            )
        })
    } else {
        use rand_core::RngCore;
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, bytes)?;
        restrict_permissions(path)?;
        Ok(bytes)
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o600);
    fs::set_permissions(path, perms)
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> io::Result<()> {
    // ACLs de Windows requieren la API nativa (no cubierta por std::fs::Permissions). El fichero
    // hereda por ahora los permisos del directorio de datos del agente — restringir ese
    // directorio explícitamente es tarea de T031 (instalación como servicio por plataforma).
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn genera_y_persiste_identidad_de_forma_determinista_entre_cargas() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("identity.key");

        let first = AgentIdentity::load_or_generate(&path).unwrap();
        let second = AgentIdentity::load_or_generate(&path).unwrap();

        assert_eq!(
            first.verifying_key().to_bytes(),
            second.verifying_key().to_bytes()
        );
    }
}
