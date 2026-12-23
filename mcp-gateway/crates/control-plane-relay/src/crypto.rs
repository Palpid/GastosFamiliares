//! Challenge/response auth verification — port of `worker/src/crypto.ts`'s `verifyChallenge`.
//!
//! Counterpart of `agent/src/transport/handshake.rs::sign_challenge`. Never panics: any failure
//! (malformed hex, wrong lengths, bad signature) collapses to `false`, exactly like the TS
//! version's `catch { return false }`.

use anyhow::{anyhow, Result};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};

/// Verifies that `signature_hex` is a valid Ed25519 signature of `nonce_bytes || instance_id`
/// (hex-decoded nonce concatenated with the UTF-8 bytes of `instance_id`, **no separator**)
/// under `public_key_hex`. Checklist #1-#2 in `odd/tasks/049-rust-control-plane-fusion.md`: the
/// `instance_id` is part of the signed message, not loose metadata — this is what protects
/// multi-tenant isolation (ported test case below, from `worker/test/crypto.test.ts`).
pub fn verify_challenge(
    public_key_hex: &str,
    nonce_hex: &str,
    instance_id: &str,
    signature_hex: &str,
) -> bool {
    try_verify(public_key_hex, nonce_hex, instance_id, signature_hex).unwrap_or(false)
}

fn try_verify(
    public_key_hex: &str,
    nonce_hex: &str,
    instance_id: &str,
    signature_hex: &str,
) -> Result<bool> {
    let public_key_bytes = hex::decode(public_key_hex)?;
    let signature_bytes = hex::decode(signature_hex)?;
    let nonce_bytes = hex::decode(nonce_hex)?;

    let mut message = Vec::with_capacity(nonce_bytes.len() + instance_id.len());
    message.extend_from_slice(&nonce_bytes);
    message.extend_from_slice(instance_id.as_bytes());

    let key_bytes: [u8; 32] = public_key_bytes
        .try_into()
        .map_err(|_| anyhow!("invalid Ed25519 public key length"))?;
    let verifying_key = VerifyingKey::from_bytes(&key_bytes)?;

    let sig_bytes: [u8; 64] = signature_bytes
        .try_into()
        .map_err(|_| anyhow!("invalid Ed25519 signature length"))?;
    let signature = Signature::from_bytes(&sig_bytes);

    Ok(verifying_key.verify(&message, &signature).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use rand_core::OsRng;

    fn signed_challenge(instance_id: &str) -> (SigningKey, String, String) {
        let signing_key = SigningKey::generate(&mut OsRng);
        let nonce_hex = "deadbeef".to_string();
        let nonce_bytes = hex::decode(&nonce_hex).unwrap();
        let mut message = nonce_bytes;
        message.extend_from_slice(instance_id.as_bytes());
        let signature = signing_key.sign(&message);
        (signing_key, nonce_hex, hex::encode(signature.to_bytes()))
    }

    #[test]
    fn accepts_a_valid_signature_for_the_presented_instance_id() {
        let instance_id = "7K4M-P9Q2";
        let (signing_key, nonce_hex, signature_hex) = signed_challenge(instance_id);
        let public_key_hex = hex::encode(signing_key.verifying_key().to_bytes());

        assert!(verify_challenge(
            &public_key_hex,
            &nonce_hex,
            instance_id,
            &signature_hex
        ));
    }

    /// Ported from `worker/test/crypto.test.ts`: "rechaza una firma cuyo instance_id no
    /// coincide (protege el aislamiento, FR-013)". The signature is valid for `7K4M-P9Q2`, but
    /// verification is attempted against a different `instance_id` — this is the multi-tenant
    /// isolation case called out explicitly in the task brief.
    #[test]
    fn rejects_a_valid_signature_whose_signed_instance_id_does_not_match() {
        let (signing_key, nonce_hex, signature_hex) = signed_challenge("7K4M-P9Q2");
        let public_key_hex = hex::encode(signing_key.verifying_key().to_bytes());

        assert!(!verify_challenge(
            &public_key_hex,
            &nonce_hex,
            "OTRO-ID99",
            &signature_hex
        ));
    }

    #[test]
    fn never_panics_on_malformed_input_and_returns_false() {
        assert!(!verify_challenge("no-es-hex-valido", "tampoco", "X", "ni-esto"));
    }
}
