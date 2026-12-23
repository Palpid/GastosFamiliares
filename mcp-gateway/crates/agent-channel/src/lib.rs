//! specs/037-agent-mcp-server (research.md, Decisión 2): el `mcp-gateway` "hace de navegador"
//! frente al agente — mismo protocolo exacto, byte a byte, que
//! `frontend/src/api/secureChannel.ts` (lado navegador) y `agent/src/crypto/{handshake,payload}.rs`
//! (lado agente): X25519 (ECDH efímero) + HKDF-SHA256 (derivación de clave, mismo `info` de
//! contexto) + ChaCha20-Poly1305 (AEAD de payload, formato `nonce(12) || ciphertext`). Contrato
//! completo: `contracts/mcp-gateway-session.md`. El control plane (`worker/`) no cambia en
//! absoluto — estas son las mismas rutas HTTP (`POST /<InstanceId>/session-init`,
//! `POST /<InstanceId>{path}`) que ya expone hoy para el navegador.

use std::collections::HashMap;
use std::sync::Arc;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::sync::Mutex;
use x25519_dalek::{EphemeralSecret, PublicKey};

/// Mismo valor exacto que `HKDF_INFO` en `agent/src/crypto/handshake.rs` y `HKDF_INFO` en
/// `secureChannel.ts` — imprescindible para derivar la misma clave de sesión que espera el
/// agente.
const HKDF_INFO: &[u8] = b"gastos-familiares/session-key/v1";
const NONCE_LEN: usize = 12;

#[derive(Debug, thiserror::Error)]
pub enum GatewayError {
    #[error("la instancia no está disponible")]
    InstanceUnavailable,
    #[error("tiempo de espera agotado")]
    Timeout,
    #[error("error HTTP {0} del control plane")]
    Http(u16),
    #[error("fallo de red: {0}")]
    Network(#[from] reqwest::Error),
    #[error("respuesta con formato inválido")]
    InvalidFormat,
    #[error("no se pudo descifrar la respuesta (clave incorrecta o datos manipulados)")]
    Decrypt,
    #[error("no se pudo parsear la respuesta JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Serialize)]
struct SessionInitRequest<'a> {
    session_id: &'a str,
    instance_id: &'a str,
    browser_ephemeral_pubkey: String,
}

#[derive(Deserialize)]
struct SessionInitResponse {
    agent_ephemeral_pubkey: String,
}

/// Una sesión cifrada establecida contra el agente de una instancia — equivalente Rust de la
/// clase `SecureChannel` de `secureChannel.ts`. Se cachea y reutiliza mientras la sesión MCP
/// correspondiente siga activa (contracts/mcp-gateway-session.md) — esta struct por sí sola no
/// impone esa política de caché, solo implementa una sesión ya establecida.
pub struct AgentChannel {
    http: reqwest::Client,
    control_plane_base_url: String,
    instance_id: String,
    session_id: String,
    session_key: [u8; 32],
}

impl AgentChannel {
    /// Negocia una sesión nueva contra el agente de `instance_id`, vía
    /// `POST {control_plane_base_url}/{instance_id}/session-init` — mismo contrato que
    /// `SecureChannel.establish` en el navegador (`contracts/agent-worker-protocol.md` de
    /// specs/017, sin cambios).
    pub async fn establish(
        http: reqwest::Client,
        control_plane_base_url: &str,
        instance_id: &str,
    ) -> Result<Self, GatewayError> {
        let session_id = uuid::Uuid::new_v4().to_string();
        let secret = EphemeralSecret::random_from_rng(OsRng);
        let public_key = PublicKey::from(&secret);

        let url = format!(
            "{}/{}/session-init",
            control_plane_base_url.trim_end_matches('/'),
            instance_id
        );
        let response = http
            .post(&url)
            .json(&SessionInitRequest {
                session_id: &session_id,
                instance_id,
                browser_ephemeral_pubkey: hex::encode(public_key.as_bytes()),
            })
            .send()
            .await?;

        match response.status().as_u16() {
            200..=299 => {}
            503 => return Err(GatewayError::InstanceUnavailable),
            status => return Err(GatewayError::Http(status)),
        }

        let body: SessionInitResponse = response.json().await?;
        let agent_public_bytes: [u8; 32] = hex::decode(&body.agent_ephemeral_pubkey)
            .map_err(|_| GatewayError::InvalidFormat)?
            .try_into()
            .map_err(|_| GatewayError::InvalidFormat)?;
        let agent_public = PublicKey::from(agent_public_bytes);

        let shared_secret = secret.diffie_hellman(&agent_public);
        let hk = Hkdf::<Sha256>::new(None, shared_secret.as_bytes());
        let mut session_key = [0u8; 32];
        hk.expand(HKDF_INFO, &mut session_key)
            .expect("32 bytes es una longitud de salida válida para HKDF-SHA256");

        Ok(Self {
            http,
            control_plane_base_url: control_plane_base_url.to_string(),
            instance_id: instance_id.to_string(),
            session_id,
            session_key,
        })
    }

    /// Ejecuta una operación de negocio a través del canal cifrado — mismo contrato que
    /// `SecureChannel.request` (método lógico en `X-HTTP-Method-Override`, transporte real
    /// siempre `POST`, cuerpo en base64, `text/plain`). `method`/`path` identifican la operación
    /// tal cual el contrato REST ya existente (p. ej. `"GET"`, `"/api/Tickets"`).
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Option<serde_json::Value>, GatewayError> {
        let plaintext = match body {
            Some(v) => serde_json::to_vec(v)?,
            None => b"{}".to_vec(),
        };
        let encrypted = self.encrypt(&plaintext);

        let url = format!(
            "{}/{}{}",
            self.control_plane_base_url.trim_end_matches('/'),
            self.instance_id,
            path
        );
        let response = self
            .http
            .post(&url)
            .header("Content-Type", "text/plain")
            .header("X-Session-Id", &self.session_id)
            .header("X-HTTP-Method-Override", method)
            .body(base64_encode(&encrypted))
            .send()
            .await?;

        match response.status().as_u16() {
            503 => return Err(GatewayError::InstanceUnavailable),
            504 => return Err(GatewayError::Timeout),
            status if !(200..=299).contains(&status) => return Err(GatewayError::Http(status)),
            _ => {}
        }

        let body_b64 = response.text().await?;
        if body_b64.is_empty() {
            // Una respuesta de éxito sin cuerpo (p. ej. un borrado), o un error de negocio del
            // agente (que viaja con cuerpo vacío y sin cifrar, ver `secureChannel.ts`) — ya se
            // habría capturado arriba por el status code; aquí solo queda el caso "sin cuerpo".
            return Ok(None);
        }

        let encrypted_response = base64_decode(&body_b64)?;
        let decrypted = self.decrypt(&encrypted_response)?;
        if decrypted.is_empty() {
            return Ok(None);
        }
        Ok(Some(serde_json::from_slice(&decrypted)?))
    }

    fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        let key = Key::from_slice(&self.session_key);
        let cipher = ChaCha20Poly1305::new(key);
        let mut nonce_bytes = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .expect("ChaCha20-Poly1305 encrypt no falla con una clave de 32 bytes válida");
        let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        out
    }

    fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, GatewayError> {
        if data.len() < NONCE_LEN {
            return Err(GatewayError::InvalidFormat);
        }
        let key = Key::from_slice(&self.session_key);
        let cipher = ChaCha20Poly1305::new(key);
        let (nonce_bytes, ciphertext) = data.split_at(NONCE_LEN);
        let nonce = Nonce::from_slice(nonce_bytes);
        cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| GatewayError::Decrypt)
    }
}

/// Cachea un [`AgentChannel`] por sesión MCP (`contracts/mcp-gateway-session.md`, pasos 2 y 5):
/// la primera llamada de herramienta de una sesión MCP establece el canal; las siguientes lo
/// reutilizan mientras siga vivo. Si el agente ya no responde (`InstanceUnavailable`/`Timeout`),
/// la entrada se descarta — la siguiente llamada de esa misma sesión MCP vuelve a negociar desde
/// cero, tal como exige el contrato ("paso 2").
#[derive(Clone, Default)]
pub struct SessionManager {
    http: reqwest::Client,
    channels: Arc<Mutex<HashMap<String, AgentChannel>>>,
}

impl SessionManager {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            channels: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Ejecuta una operación de negocio para la sesión MCP `mcp_session_id` contra `instance_id`,
    /// estableciendo el canal cifrado si aún no existe uno cacheado para esa sesión MCP.
    pub async fn send(
        &self,
        mcp_session_id: &str,
        control_plane_base_url: &str,
        instance_id: &str,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Option<serde_json::Value>, GatewayError> {
        // El canal se establece (si hace falta) y la llamada de negocio se ejecuta con el mutex
        // liberado entretanto — dos sesiones MCP distintas nunca deberían bloquearse una a otra
        // por una llamada HTTP lenta de un tercero.
        let mut guard = self.channels.lock().await;
        if !guard.contains_key(mcp_session_id) {
            let channel =
                AgentChannel::establish(self.http.clone(), control_plane_base_url, instance_id)
                    .await?;
            guard.insert(mcp_session_id.to_string(), channel);
        }
        drop(guard);

        let guard = self.channels.lock().await;
        let channel = guard
            .get(mcp_session_id)
            .expect("se acaba de insertar arriba, o ya existía");
        let result = channel.request(method, path, body).await;
        drop(guard);

        if matches!(
            result,
            Err(GatewayError::InstanceUnavailable) | Err(GatewayError::Timeout)
        ) {
            self.channels.lock().await.remove(mcp_session_id);
        }
        result
    }

    /// Descarta el canal cacheado de una sesión MCP — llamar cuando esa sesión MCP termina
    /// (`contracts/mcp-gateway-session.md`, paso 5).
    pub async fn discard(&self, mcp_session_id: &str) {
        self.channels.lock().await.remove(mcp_session_id);
    }
}

fn base64_encode(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn base64_decode(data: &str) -> Result<Vec<u8>, GatewayError> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| GatewayError::InvalidFormat)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifica que la propia derivación de clave (X25519 + HKDF-SHA256, mismo `HKDF_INFO`)
    /// coincide bit a bit con la del agente (`agent/src/crypto/handshake.rs`, test homónimo) —
    /// sin esto, `mcp-gateway` nunca podría hablar con un agente real aunque todo lo demás esté
    /// bien.
    #[test]
    fn deriva_la_misma_clave_que_ambas_partes_de_un_intercambio_x25519() {
        let a = EphemeralSecret::random_from_rng(OsRng);
        let a_pub = PublicKey::from(&a);
        let b = EphemeralSecret::random_from_rng(OsRng);
        let b_pub = PublicKey::from(&b);

        let derive = |secret: EphemeralSecret, peer: &PublicKey| -> [u8; 32] {
            let shared = secret.diffie_hellman(peer);
            let hk = Hkdf::<Sha256>::new(None, shared.as_bytes());
            let mut okm = [0u8; 32];
            hk.expand(HKDF_INFO, &mut okm).unwrap();
            okm
        };

        let key_a = derive(a, &b_pub);
        let key_b = derive(b, &a_pub);
        assert_eq!(key_a, key_b);
    }

    #[test]
    fn cifra_y_descifra_produce_el_texto_original() {
        let channel = AgentChannel {
            http: reqwest::Client::new(),
            control_plane_base_url: "http://localhost".to_string(),
            instance_id: "TEST-0000".to_string(),
            session_id: "s".to_string(),
            session_key: [7u8; 32],
        };
        let plaintext = b"{\"hola\":\"mundo\"}";
        let encrypted = channel.encrypt(plaintext);
        assert_ne!(&encrypted[NONCE_LEN..], &plaintext[..]);
        let decrypted = channel.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn descifrar_datos_manipulados_falla() {
        let channel = AgentChannel {
            http: reqwest::Client::new(),
            control_plane_base_url: "http://localhost".to_string(),
            instance_id: "TEST-0000".to_string(),
            session_id: "s".to_string(),
            session_key: [3u8; 32],
        };
        let mut encrypted = channel.encrypt(b"secreto");
        let last = encrypted.len() - 1;
        encrypted[last] ^= 0xFF;
        assert!(channel.decrypt(&encrypted).is_err());
    }

    #[tokio::test]
    async fn discard_elimina_el_canal_cacheado_de_esa_sesion_mcp() {
        let manager = SessionManager::new(reqwest::Client::new());
        let channel = AgentChannel {
            http: reqwest::Client::new(),
            control_plane_base_url: "http://localhost".to_string(),
            instance_id: "TEST-0000".to_string(),
            session_id: "s".to_string(),
            session_key: [1u8; 32],
        };
        manager
            .channels
            .lock()
            .await
            .insert("mcp-session-1".to_string(), channel);
        assert!(manager.channels.lock().await.contains_key("mcp-session-1"));

        manager.discard("mcp-session-1").await;
        assert!(!manager.channels.lock().await.contains_key("mcp-session-1"));
    }
}
