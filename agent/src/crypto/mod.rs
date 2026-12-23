//! Primitivas criptográficas del agente (research.md R5):
//! - `handshake`: intercambio de claves efímero X25519 por sesión de navegador (FR-021a).
//! - `payload`: cifrado AEAD ChaCha20-Poly1305 del contenido de cada petición/respuesta (FR-021).
//!
//! La firma de reto-respuesta de la conexión agente↔Worker (FR-002a, identidad Ed25519 duradera)
//! vive en `crate::transport::handshake` — es un concepto distinto: identidad de conexión frente
//! a secreto de sesión efímero por navegador.

pub mod handshake;
pub mod payload;
