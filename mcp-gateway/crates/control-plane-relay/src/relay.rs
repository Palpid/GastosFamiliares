//! HTTP(-shaped)→agent relay — port of `handleGatewayRequest` and `handleSessionInit`
//! (`worker/src/server/registry.ts:156-240`).

use std::time::Duration;

use crate::correlation::{CorrelationError, CorrelationTable};
use crate::protocol::Envelope;
use crate::registry::ConnectionRegistry;

/// Fixed timeout for `rpc_request`/`rpc_response` correlation — not configurable via env vars,
/// exactly like the TS module-level constant `GATEWAY_TIMEOUT_MS` (checklist #6).
pub const GATEWAY_TIMEOUT_MS: u64 = 30_000;
/// Fixed timeout for `session_init`/`session_init_ack` correlation — `SESSION_INIT_TIMEOUT_MS`
/// in the TS source (checklist #6).
pub const SESSION_INIT_TIMEOUT_MS: u64 = 10_000;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RelayError {
    /// No authenticated agent socket for the requested `instance_id` — equivalent of today's
    /// HTTP 503 ("La instancia no está disponible").
    #[error("agent instance not available")]
    Unavailable,
    /// Correlation timed out (gateway: 30000ms, session-init: 10000ms) — equivalent of HTTP 504.
    #[error("timed out waiting for the agent")]
    Timeout,
    /// The agent replied with an envelope of the wrong `type` for this call — equivalent of
    /// HTTP 502 ("Respuesta inesperada del agente").
    #[error("unexpected response type from agent")]
    UnexpectedResponse,
}

impl From<CorrelationError> for RelayError {
    fn from(_: CorrelationError) -> Self {
        RelayError::Timeout
    }
}

/// Holds the connection registry plus the two correlation tables (`pendingRequests`/
/// `pendingSessionInits` in the TS source — two separate maps, each keyed by its own kind of
/// id). Cheap to clone; shares state with every clone.
#[derive(Clone)]
pub struct RelayService {
    registry: ConnectionRegistry,
    pending_requests: CorrelationTable<Envelope>,
    pending_session_inits: CorrelationTable<Envelope>,
}

impl RelayService {
    pub fn new(registry: ConnectionRegistry) -> Self {
        Self {
            registry,
            pending_requests: CorrelationTable::new(),
            pending_session_inits: CorrelationTable::new(),
        }
    }

    pub fn registry(&self) -> &ConnectionRegistry {
        &self.registry
    }

    /// Port of `handleGatewayRequest` (`registry.ts:156-202`). `operation` must already be the
    /// full logical string (`"<METHOD> /api/<path>?<query>"`, with the `api/` prefix and query
    /// string preserved by the caller — checklist #8); `payload` is forwarded completely
    /// opaque, exactly as received — never decoded, decrypted or otherwise interpreted here
    /// (checklist #7). Returns `(status, opaque_response_payload)` on success.
    pub async fn handle_gateway_request(
        &self,
        instance_id: &str,
        session_id: &str,
        operation: &str,
        payload: String,
    ) -> Result<(u16, String), RelayError> {
        let handle = self
            .registry
            .find_agent_handle(instance_id)
            .ok_or(RelayError::Unavailable)?;

        let request_id = uuid::Uuid::new_v4().to_string();
        let envelope = Envelope::RpcRequest {
            request_id: request_id.clone(),
            session_id: session_id.to_string(),
            instance_id: instance_id.to_string(),
            operation: operation.to_string(),
            payload,
            timeout_ms: GATEWAY_TIMEOUT_MS,
        };
        let json = serde_json::to_string(&envelope).expect("Envelope always serializes");

        let response = self
            .pending_requests
            .await_correlated(request_id, Duration::from_millis(GATEWAY_TIMEOUT_MS), || {
                let _ = handle.send_text(json);
            })
            .await?;

        match response {
            Envelope::RpcResponse { status, payload, .. } => Ok((status, payload)),
            _ => Err(RelayError::UnexpectedResponse),
        }
    }

    /// Resolves a pending `rpc_request` by `request_id` when an `rpc_response` envelope arrives
    /// post-auth (`registry.ts:90-94`). A no-op if `request_id` is unknown (already timed out,
    /// or never ours) — see [`CorrelationTable::resolve`].
    pub fn resolve_rpc_response(&self, envelope: Envelope) {
        if let Envelope::RpcResponse { ref request_id, .. } = envelope {
            let request_id = request_id.clone();
            self.pending_requests.resolve(&request_id, envelope);
        }
    }

    /// Port of `handleSessionInit` (`registry.ts:206-240`). Blind to the ECDH X25519 handshake
    /// material — `browser_ephemeral_pubkey`/the returned `agent_ephemeral_pubkey` are opaque
    /// hex strings forwarded verbatim, never decoded/interpreted here.
    pub async fn handle_session_init(
        &self,
        session_id: &str,
        instance_id: &str,
        browser_ephemeral_pubkey: &str,
    ) -> Result<String, RelayError> {
        let handle = self
            .registry
            .find_agent_handle(instance_id)
            .ok_or(RelayError::Unavailable)?;

        let envelope = Envelope::SessionInit {
            session_id: session_id.to_string(),
            instance_id: instance_id.to_string(),
            browser_ephemeral_pubkey: browser_ephemeral_pubkey.to_string(),
        };
        let json = serde_json::to_string(&envelope).expect("Envelope always serializes");

        let ack = self
            .pending_session_inits
            .await_correlated(
                session_id.to_string(),
                Duration::from_millis(SESSION_INIT_TIMEOUT_MS),
                || {
                    let _ = handle.send_text(json);
                },
            )
            .await?;

        match ack {
            Envelope::SessionInitAck {
                agent_ephemeral_pubkey,
                ..
            } => Ok(agent_ephemeral_pubkey),
            _ => Err(RelayError::UnexpectedResponse),
        }
    }

    /// Resolves a pending `session_init` by `session_id` when a `session_init_ack` envelope
    /// arrives post-auth (`registry.ts:85-88`). A no-op if `session_id` is unknown.
    pub fn resolve_session_init_ack(&self, envelope: Envelope) {
        if let Envelope::SessionInitAck { ref session_id, .. } = envelope {
            let session_id = session_id.clone();
            self.pending_session_inits.resolve(&session_id, envelope);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::ConnectionAttachment;
    use tokio::sync::mpsc;

    fn relay_with_no_agents() -> RelayService {
        RelayService::new(ConnectionRegistry::new())
    }

    #[tokio::test]
    async fn gateway_request_is_unavailable_when_no_agent_is_connected() {
        let relay = relay_with_no_agents();
        let result = relay
            .handle_gateway_request("NOPE-0000", "session-1", "GET /api/members", "opaque".to_string())
            .await;
        assert_eq!(result, Err(RelayError::Unavailable));
    }

    #[tokio::test]
    async fn session_init_is_unavailable_when_no_agent_is_connected() {
        let relay = relay_with_no_agents();
        let result = relay
            .handle_session_init("session-1", "NOPE-0000", "ephemeral-pubkey-hex")
            .await;
        assert_eq!(result, Err(RelayError::Unavailable));
    }

    /// End-to-end-ish test of the correlation wiring without a real WebSocket: register a fake
    /// agent handle, drive the "agent side" by reading the request sent down the channel and
    /// calling `resolve_rpc_response` as `ws.rs`'s dispatcher would.
    #[tokio::test]
    async fn gateway_request_resolves_with_the_agents_rpc_response() {
        let registry = ConnectionRegistry::new();
        let relay = RelayService::new(registry.clone());

        let (tx, mut rx) = mpsc::unbounded_channel();
        let id = registry.next_connection_id();
        registry.register(
            id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("7K4M-P9Q2".to_string()),
                ..Default::default()
            },
            tx,
        );

        let relay_for_agent = relay.clone();
        tokio::spawn(async move {
            let axum::extract::ws::Message::Text(sent) = rx.recv().await.unwrap() else {
                panic!("expected a text frame");
            };
            let Envelope::RpcRequest { request_id, .. } =
                serde_json::from_str(&sent).unwrap()
            else {
                panic!("expected an rpc_request envelope");
            };
            relay_for_agent.resolve_rpc_response(Envelope::RpcResponse {
                request_id,
                session_id: "session-1".to_string(),
                instance_id: "7K4M-P9Q2".to_string(),
                status: 200,
                payload: "opaque-response".to_string(),
            });
        });

        let result = relay
            .handle_gateway_request(
                "7K4M-P9Q2",
                "session-1",
                "GET /api/members",
                "opaque-request".to_string(),
            )
            .await;

        assert_eq!(result, Ok((200, "opaque-response".to_string())));
    }
}
