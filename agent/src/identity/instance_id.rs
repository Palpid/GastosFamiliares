//! Derivación del `InstanceId` (FR-001) a partir de la identidad criptográfica del agente
//! (FR-002 — "el InstanceId MAY derivarse de dicha identidad").

use super::AgentIdentity;
use sha2::{Digest, Sha256};

/// Alfabeto Base32 Crockford (excluye I, L, O, U para evitar ambigüedad visual — FR-001).
const CROCKFORD_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Deriva un `InstanceId` de 8 caracteres (formato `XXXX-XXXX`) a partir del hash SHA-256 de la
/// clave pública de identidad del agente. 8 caracteres Crockford = 40 bits de entropía práctica,
/// suficiente para evitar colisiones accidentales sin necesitar un identificador largo.
pub fn derive_instance_id(identity: &AgentIdentity) -> String {
    let pubkey_bytes = identity.verifying_key().to_bytes();
    let mut hasher = Sha256::new();
    hasher.update(pubkey_bytes);
    let hash = hasher.finalize();

    let mut value: u64 = 0;
    for b in &hash[..5] {
        value = (value << 8) | u64::from(*b);
    }

    let mut chars = Vec::with_capacity(8);
    for i in (0..8).rev() {
        let idx = ((value >> (i * 5)) & 0x1F) as usize;
        chars.push(CROCKFORD_ALPHABET[idx] as char);
    }
    let s: String = chars.into_iter().collect();
    format!("{}-{}", &s[0..4], &s[4..8])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    #[test]
    fn es_determinista_para_la_misma_identidad() {
        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let identity = super::AgentIdentity { signing_key };

        let a = derive_instance_id(&identity);
        let b = derive_instance_id(&identity);

        assert_eq!(a, b);
        assert_eq!(a.len(), 9); // 8 caracteres + 1 guion
        assert!(a.chars().nth(4) == Some('-'));
    }

    #[test]
    fn identidades_distintas_producen_ids_distintos() {
        let id_a = super::AgentIdentity {
            signing_key: SigningKey::from_bytes(&[1u8; 32]),
        };
        let id_b = super::AgentIdentity {
            signing_key: SigningKey::from_bytes(&[2u8; 32]),
        };

        assert_ne!(derive_instance_id(&id_a), derive_instance_id(&id_b));
    }
}
