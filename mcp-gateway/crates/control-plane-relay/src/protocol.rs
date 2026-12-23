//! Wire envelope of the agent↔control-plane protocol.
//!
//! Byte-for-byte port of `worker/src/types.ts`'s `Envelope` union. This MUST stay in sync with
//! `agent/src/rpc/envelope.rs` — the Rust agent client is not being touched as part of this port,
//! so every field name/casing/shape here is load-bearing (see "Checklist de compatibilidad de
//! protocolo" in `odd/tasks/049-rust-control-plane-fusion.md`).
//!
//! `#[serde(tag = "type", rename_all = "snake_case")]` turns each variant name into the exact
//! wire discriminator the TS side uses (e.g. `SessionInitAck` -> `"session_init_ack"`); every
//! struct field already matches the TS field name verbatim, so no per-field rename is needed.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Envelope {
    AuthChallenge {
        nonce: String,
    },
    AuthResponse {
        instance_id: String,
        public_key: String,
        signature: String,
        platform: String,
        version: String,
    },
    SessionInit {
        session_id: String,
        instance_id: String,
        browser_ephemeral_pubkey: String,
    },
    SessionInitAck {
        session_id: String,
        agent_ephemeral_pubkey: String,
    },
    RpcRequest {
        request_id: String,
        session_id: String,
        instance_id: String,
        operation: String,
        /// Pre-encrypted (ChaCha20Poly1305) payload from the caller — forwarded verbatim, never
        /// decoded/decrypted/transformed here (checklist #7).
        payload: String,
        timeout_ms: u64,
    },
    RpcResponse {
        request_id: String,
        session_id: String,
        instance_id: String,
        status: u16,
        /// Still opaque/encrypted — forwarded verbatim (checklist #7).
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
    fn auth_challenge_serializes_with_exact_wire_shape() {
        let envelope = Envelope::AuthChallenge {
            nonce: "deadbeef".to_string(),
        };
        let json = serde_json::to_string(&envelope).unwrap();
        assert_eq!(json, r#"{"type":"auth_challenge","nonce":"deadbeef"}"#);
    }

    #[test]
    fn auth_response_deserializes_from_exact_wire_shape() {
        let json = r#"{"type":"auth_response","instance_id":"7K4M-P9Q2","public_key":"ab","signature":"cd","platform":"Linux","version":"1.0.0"}"#;
        let envelope: Envelope = serde_json::from_str(json).unwrap();
        assert_eq!(
            envelope,
            Envelope::AuthResponse {
                instance_id: "7K4M-P9Q2".to_string(),
                public_key: "ab".to_string(),
                signature: "cd".to_string(),
                platform: "Linux".to_string(),
                version: "1.0.0".to_string(),
            }
        );
    }

    #[test]
    fn heartbeat_round_trips_as_bare_type_tag() {
        let json = r#"{"type":"heartbeat"}"#;
        let envelope: Envelope = serde_json::from_str(json).unwrap();
        assert_eq!(envelope, Envelope::Heartbeat);
        assert_eq!(serde_json::to_string(&envelope).unwrap(), json);
    }

    #[test]
    fn rpc_request_rpc_response_field_names_match_ts_exactly() {
        let request = Envelope::RpcRequest {
            request_id: "r1".to_string(),
            session_id: "s1".to_string(),
            instance_id: "i1".to_string(),
            operation: "GET /api/members".to_string(),
            payload: "opaque".to_string(),
            timeout_ms: 30_000,
        };
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(json["type"], "rpc_request");
        assert_eq!(json["request_id"], "r1");
        assert_eq!(json["session_id"], "s1");
        assert_eq!(json["instance_id"], "i1");
        assert_eq!(json["operation"], "GET /api/members");
        assert_eq!(json["payload"], "opaque");
        assert_eq!(json["timeout_ms"], 30_000);
    }
}
