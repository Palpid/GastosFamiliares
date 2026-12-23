//! Envolvente de mensajes del protocolo agente↔Worker (FR-011, FR-012;
//! `contracts/agent-worker-protocol.md`).
//!
//! **Nota de implementación (corrección respecto al contrato inicial)**: el contrato de Fase 1
//! del diseño no incluía explícitamente un `session_id` en la envolvente RPC — un vacío real
//! descubierto al implementar el cifrado de extremo a extremo por sesión de navegador (FR-021a):
//! el agente necesita saber *qué* `EncryptionHandshake` (ver `data-model.md`) usar para
//! descifrar/cifrar cada petición, ya que puede haber varias sesiones de navegador concurrentes
//! sobre la misma conexión de agente. Se añade `session_id` a `RpcRequest`/`RpcResponse` y se
//! introducen `SessionInit`/`SessionInitAck` para negociar el ECDH por sesión — `contracts/agent-worker-protocol.md`
//! debe actualizarse para reflejar esta corrección antes de cerrar la Fase 3 (ver tasks.md T020/T021).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Envelope {
    /// Worker → agente, paso 2 del handshake de conexión (FR-002a).
    AuthChallenge {
        nonce: String,
    },
    /// Agente → Worker, paso 3 del handshake de conexión. `platform`/`version` son informativos
    /// (FR-020, panel administrativo) — no forman parte de la verificación de identidad.
    /// *(Corrección: el contrato inicial no los incluía, así que el Worker mostraba valores fijos
    /// en vez de los reales — descubierto al validar la Fase 7, US5.)*
    AuthResponse {
        instance_id: String,
        public_key: String,
        signature: String,
        platform: String,
        version: String,
    },

    /// Navegador → agente (vía Worker), inicia el ECDH efímero de una sesión (FR-021a).
    SessionInit {
        session_id: String,
        instance_id: String,
        browser_ephemeral_pubkey: String,
    },
    /// Agente → navegador (vía Worker), completa el ECDH efímero.
    SessionInitAck {
        session_id: String,
        agent_ephemeral_pubkey: String,
    },

    RpcRequest {
        request_id: String,
        session_id: String,
        instance_id: String,
        operation: String,
        /// Payload cifrado (AEAD, base64) — FR-021. Cloudflare nunca lo descifra.
        payload: String,
        timeout_ms: u64,
    },
    RpcResponse {
        request_id: String,
        session_id: String,
        instance_id: String,
        status: u16,
        payload: String,
    },

    Heartbeat,
    Error {
        request_id: Option<String>,
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_envolvente_serializa_con_el_campo_type_como_discriminador() {
        let msg = Envelope::Heartbeat;
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"{"type":"heartbeat"}"#);
    }
}
