//! Autenticación de la conexión agente↔Worker por reto-respuesta (FR-002a).
//!
//! Distinto del intercambio ECDH de `crate::crypto::handshake` (que es por sesión de navegador):
//! esto demuestra la posesión de la identidad *duradera* del agente (Ed25519, FR-002) ante el
//! registro de Cloudflare, en cada conexión/reconexión.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

/// Firma `(nonce || instance_id)`, demostrando posesión de la clave privada sin revelarla.
pub fn sign_challenge(signing_key: &SigningKey, nonce: &[u8], instance_id: &str) -> Signature {
    signing_key.sign(&challenge_message(nonce, instance_id))
}

/// Verificación equivalente a la que implementa el Worker (TypeScript, `worker/src/registry.ts`,
/// T019) — no se invoca en el propio agente en producción (el agente firma, el Worker verifica),
/// se conserva aquí como referencia exacta del algoritmo y para poder testear ambos lados del
/// handshake sin depender del proyecto TypeScript.
#[allow(dead_code)]
pub fn verify_challenge(
    verifying_key: &VerifyingKey,
    nonce: &[u8],
    instance_id: &str,
    signature: &Signature,
) -> bool {
    verifying_key
        .verify(&challenge_message(nonce, instance_id), signature)
        .is_ok()
}

fn challenge_message(nonce: &[u8], instance_id: &str) -> Vec<u8> {
    let mut message = Vec::with_capacity(nonce.len() + instance_id.len());
    message.extend_from_slice(nonce);
    message.extend_from_slice(instance_id.as_bytes());
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firma_valida_verifica_correctamente() {
        let signing_key = SigningKey::from_bytes(&[5u8; 32]);
        let verifying_key = signing_key.verifying_key();
        let nonce = b"nonce-de-prueba";
        let instance_id = "7K4M-P9Q2";

        let signature = sign_challenge(&signing_key, nonce, instance_id);

        assert!(verify_challenge(
            &verifying_key,
            nonce,
            instance_id,
            &signature
        ));
    }

    #[test]
    fn firma_no_verifica_con_instance_id_distinto() {
        let signing_key = SigningKey::from_bytes(&[5u8; 32]);
        let verifying_key = signing_key.verifying_key();
        let nonce = b"nonce-de-prueba";

        let signature = sign_challenge(&signing_key, nonce, "7K4M-P9Q2");

        assert!(!verify_challenge(
            &verifying_key,
            nonce,
            "OTRO-ID99",
            &signature
        ));
    }
}
