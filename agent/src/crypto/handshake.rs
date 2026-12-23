//! Intercambio de claves efímero por sesión de navegador (FR-021a, research.md R5).
//!
//! Cada sesión de navegador negocia su propia clave de sesión mediante X25519 — Cloudflare solo
//! retransmite las claves públicas (no secretas); el secreto compartido nunca sale del navegador
//! ni del agente, y se deriva a una clave AEAD de 32 bytes vía HKDF-SHA256.

use hkdf::Hkdf;
use rand_core::OsRng;
use sha2::Sha256;
use x25519_dalek::{EphemeralSecret, PublicKey};

/// Información de contexto de HKDF — fija el propósito de la clave derivada, evitando que la
/// misma clave se reutilice accidentalmente para otro fin si el protocolo evoluciona.
const HKDF_INFO: &[u8] = b"gastos-familiares/session-key/v1";

pub struct EphemeralKeyExchange {
    secret: EphemeralSecret,
    pub public_key: PublicKey,
}

impl EphemeralKeyExchange {
    pub fn generate() -> Self {
        let secret = EphemeralSecret::random_from_rng(OsRng);
        let public_key = PublicKey::from(&secret);
        Self { secret, public_key }
    }

    /// Consume el par efímero (por diseño, `EphemeralSecret` no es `Clone` — impide reutilizarlo)
    /// y deriva la clave de sesión AEAD a partir del secreto compartido ECDH con `peer_public`.
    pub fn derive_session_key(self, peer_public: &PublicKey) -> [u8; 32] {
        let shared_secret = self.secret.diffie_hellman(peer_public);
        let hk = Hkdf::<Sha256>::new(None, shared_secret.as_bytes());
        let mut okm = [0u8; 32];
        hk.expand(HKDF_INFO, &mut okm)
            .expect("32 bytes es una longitud de salida válida para HKDF-SHA256");
        okm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambas_partes_derivan_la_misma_clave_de_sesion() {
        let browser = EphemeralKeyExchange::generate();
        let agent = EphemeralKeyExchange::generate();

        let browser_pub = browser.public_key;
        let agent_pub = agent.public_key;

        let browser_key = browser.derive_session_key(&agent_pub);
        let agent_key = agent.derive_session_key(&browser_pub);

        assert_eq!(browser_key, agent_key);
    }

    #[test]
    fn pares_distintos_derivan_claves_distintas() {
        let a = EphemeralKeyExchange::generate();
        let b = EphemeralKeyExchange::generate();
        let c = EphemeralKeyExchange::generate();

        let key_ac = a.derive_session_key(&c.public_key);
        let key_bc = b.derive_session_key(&c.public_key);

        assert_ne!(key_ac, key_bc);
    }
}
