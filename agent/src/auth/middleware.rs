//! Validación de `SessionToken` obligatoria en toda operación de negocio (FR-024) — corrige el
//! hueco de autorización documentado en `specs/006-rest-api-and-auth` (solo backups exigía JWT
//! en el sistema .NET actual, ver `Docs/AuditoriaEspecificacionesFuncionales.md` §1.1). Aquí no
//! hay excepción por operación: cada handler en `rpc::dispatch` que no sea el login pasa
//! obligatoriamente por `require_session`.

use crate::auth::session::{SessionClaims, SessionSigner};

/// Extrae y valida el token de sesión del cuerpo ya descifrado de la petición. La convención de
/// transporte del token es `{ "token": "...", ...resto de campos de la operación }` dentro del
/// payload cifrado — nunca viaja en la envolvente RPC sin cifrar (FR-021).
pub fn require_session(
    session_signer: &SessionSigner,
    plaintext: &[u8],
) -> Result<SessionClaims, u16> {
    #[derive(serde::Deserialize)]
    struct TokenEnvelope {
        token: String,
    }

    let Ok(envelope) = serde_json::from_slice::<TokenEnvelope>(plaintext) else {
        return Err(400);
    };

    session_signer.validate(&envelope.token).map_err(|_| 401)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_valido_pasa_la_validacion() {
        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "admin", "Admin").unwrap();
        let body = serde_json::to_vec(&serde_json::json!({ "token": token })).unwrap();

        let claims = require_session(&signer, &body).unwrap();
        assert_eq!(claims.username, "admin");
    }

    #[test]
    fn sin_campo_token_devuelve_400() {
        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let body = serde_json::to_vec(&serde_json::json!({ "otra_cosa": 1 })).unwrap();

        assert_eq!(require_session(&signer, &body), Err(400));
    }

    #[test]
    fn token_invalido_devuelve_401() {
        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let body = serde_json::to_vec(&serde_json::json!({ "token": "no-es-un-jwt" })).unwrap();

        assert_eq!(require_session(&signer, &body), Err(401));
    }
}
