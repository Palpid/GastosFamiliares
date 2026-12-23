//! Sesión de aplicación post-login (FR-024, research.md R7).
//!
//! El agente emite y valida su propio token de sesión firmado, con una clave de firma
//! **distinta** de la identidad de conexión Ed25519 (FR-002) — revocar/rotar sesiones de usuario
//! no debe afectar a la identidad del agente frente al registro de Cloudflare. Cloudflare nunca
//! valida ni interpreta este token (FR-004): solo lo transporta dentro del payload cifrado
//! (FR-021).

use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionClaims {
    pub sub: i64,
    pub username: String,
    pub role: String,
    pub iat: i64,
    pub exp: i64,
}

/// `decoding_key`/`validate` se usan a partir de T042 (Fase 6, US4 — validación de `SessionToken`
/// en cada operación de negocio); en el alcance de la Fase 3 (T001–T027) el agente solo emite
/// tokens, todavía no despacha operaciones que los requieran.
#[allow(dead_code)]
pub struct SessionSigner {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
}

#[allow(dead_code)]
impl SessionSigner {
    pub fn new(secret: &[u8]) -> Self {
        Self {
            encoding_key: EncodingKey::from_secret(secret),
            decoding_key: DecodingKey::from_secret(secret),
        }
    }

    pub fn issue(
        &self,
        member_id: i64,
        username: &str,
        role: &str,
    ) -> Result<String, jsonwebtoken::errors::Error> {
        let now = OffsetDateTime::now_utc();
        let claims = SessionClaims {
            sub: member_id,
            username: username.to_string(),
            role: role.to_string(),
            iat: now.unix_timestamp(),
            exp: (now + Duration::hours(24)).unix_timestamp(),
        };
        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding_key)
    }

    /// Validación exigida de forma consistente en **todos** los endpoints de negocio (FR-024) —
    /// corrige el hueco de autorización documentado en `specs/006-rest-api-and-auth` (solo
    /// backups exigía JWT en el sistema .NET actual, ver
    /// `Docs/AuditoriaEspecificacionesFuncionales.md` §1.1). Aquí no hay excepción por operación.
    pub fn validate(&self, token: &str) -> Result<SessionClaims, jsonwebtoken::errors::Error> {
        let data = decode::<SessionClaims>(
            token,
            &self.decoding_key,
            &Validation::new(Algorithm::HS256),
        )?;
        Ok(data.claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_emitido_se_valida_correctamente() {
        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "admin", "Admin").unwrap();

        let claims = signer.validate(&token).unwrap();
        assert_eq!(claims.sub, 1);
        assert_eq!(claims.username, "admin");
        assert_eq!(claims.role, "Admin");
    }

    #[test]
    fn token_firmado_con_otra_clave_no_valida() {
        let signer_a = SessionSigner::new(b"clave-a-32-bytes-de-longitud-ok");
        let signer_b = SessionSigner::new(b"clave-b-32-bytes-de-longitud-ok");

        let token = signer_a.issue(1, "admin", "Admin").unwrap();

        assert!(signer_b.validate(&token).is_err());
    }
}
