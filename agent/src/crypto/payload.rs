//! Cifrado autenticado (AEAD) del payload de cada petición/respuesta (FR-021, research.md R5).
//! Cloudflare nunca ve el contenido en claro — solo transporta `SessionCipher::encrypt` output.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use rand_core::{OsRng, RngCore};

const NONCE_LEN: usize = 12;

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("fallo al cifrar el payload")]
    Encrypt,
    #[error("fallo al descifrar el payload (clave incorrecta o datos manipulados)")]
    Decrypt,
}

/// Cifrador simétrico ligado a una clave de sesión concreta (una instancia por
/// `EncryptionHandshake` — ver data-model.md).
pub struct SessionCipher {
    cipher: ChaCha20Poly1305,
}

impl SessionCipher {
    pub fn new(session_key: &[u8; 32]) -> Self {
        let key = Key::from_slice(session_key);
        Self {
            cipher: ChaCha20Poly1305::new(key),
        }
    }

    /// Cifra `plaintext`; el resultado (`nonce || ciphertext`) es lo que viaja en el campo
    /// `payload` de la envolvente RPC.
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let mut nonce_bytes = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = self
            .cipher
            .encrypt(nonce, plaintext)
            .map_err(|_| CryptoError::Encrypt)?;

        let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    /// Descifra `data` (formato `nonce || ciphertext`, ver `encrypt`).
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if data.len() < NONCE_LEN {
            return Err(CryptoError::Decrypt);
        }
        let (nonce_bytes, ciphertext) = data.split_at(NONCE_LEN);
        let nonce = Nonce::from_slice(nonce_bytes);
        self.cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| CryptoError::Decrypt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cifra_y_descifra_produce_el_texto_original() {
        let cipher = SessionCipher::new(&[9u8; 32]);
        let plaintext = b"{\"username\":\"admin\",\"password\":\"admin123\"}";

        let encrypted = cipher.encrypt(plaintext).unwrap();
        assert_ne!(encrypted[NONCE_LEN..], plaintext[..]); // el ciphertext no debe parecerse al claro

        let decrypted = cipher.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn descifrar_con_otra_clave_falla() {
        let cipher_a = SessionCipher::new(&[1u8; 32]);
        let cipher_b = SessionCipher::new(&[2u8; 32]);

        let encrypted = cipher_a.encrypt(b"secreto").unwrap();
        assert!(cipher_b.decrypt(&encrypted).is_err());
    }

    #[test]
    fn descifrar_datos_manipulados_falla() {
        let cipher = SessionCipher::new(&[3u8; 32]);
        let mut encrypted = cipher.encrypt(b"secreto").unwrap();
        let last = encrypted.len() - 1;
        encrypted[last] ^= 0xFF; // corrompe el último byte del tag de autenticación

        assert!(cipher.decrypt(&encrypted).is_err());
    }
}
