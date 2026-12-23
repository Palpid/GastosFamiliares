//! Incoming agent WebSocket server — port of `handleAgentConnect` and the post-auth message
//! dispatch in `worker/src/server/registry.ts:39-95`.
//!
//! Uses `axum`'s native `ws` extractor (not `tokio-tungstenite` directly) per the T02 design
//! decision in `odd/tasks/049-rust-control-plane-fusion.md`.
//!
//! Not wired into `bin/mcp-server`'s router yet — [`router`] below returns a self-contained
//! `axum::Router` that a later task mounts into the live app.

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use tokio::sync::mpsc;

use crate::crypto::verify_challenge;
use crate::protocol::Envelope;
use crate::registry::{
    ConnectionAttachment, ConnectionId, ConnectionRegistry, CLOSE_CODE_AUTH_FAILED,
    CLOSE_CODE_REPLACED, CLOSE_REASON_AUTH_FAILED, CLOSE_REASON_REPLACED,
};
use crate::relay::RelayService;

/// The single WS upgrade path for inbound agent connections (checklist #9 context: this is
/// `/agent-connect` in `worker/src/server/index.ts`; the HTTP proxy/static routes around it are
/// a later task).
pub const AGENT_CONNECT_PATH: &str = "/agent-connect";

/// Builds a standalone router exposing the agent WS upgrade endpoint. A later task mounts this
/// (or just the handler) into `bin/mcp-server`'s main router.
pub fn router(relay: RelayService) -> Router {
    Router::new()
        .route(AGENT_CONNECT_PATH, get(agent_connect_handler))
        .with_state(relay)
}

async fn agent_connect_handler(ws: WebSocketUpgrade, State(relay): State<RelayService>) -> Response {
    ws.on_upgrade(move |socket| handle_agent_connect(socket, relay))
}

/// Port of `handleAgentConnect` (`registry.ts:39-53`) plus its `message`/`close` listeners
/// (`handleMessage`, `registry.ts:55-95`).
async fn handle_agent_connect(mut socket: WebSocket, relay: RelayService) {
    let registry = relay.registry().clone();
    let connection_id = registry.next_connection_id();

    // mpsc channel this connection's own task drains to actually write to the socket — lets
    // other tasks (the relay sending `rpc_request`, or auth replacing a duplicate connection)
    // push frames into this connection without owning the WebSocket itself.
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();

    let nonce = uuid::Uuid::new_v4().simple().to_string();
    registry.register(
        connection_id,
        ConnectionAttachment {
            authenticated: false,
            pending_nonce: Some(nonce.clone()),
            ..Default::default()
        },
        tx.clone(),
    );

    let challenge = Envelope::AuthChallenge { nonce };
    if let Ok(json) = serde_json::to_string(&challenge) {
        if socket.send(Message::Text(json.into())).await.is_err() {
            registry.unregister(connection_id);
            return;
        }
    }

    loop {
        tokio::select! {
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        handle_message(connection_id, text.as_str(), &registry, &relay, &tx);
                    }
                    // Binary/non-JSON/pre-auth messages are discarded silently; the WS is never
                    // closed for this (checklist #4). Ping/Pong/Frame variants are likewise
                    // ignored — they carry no protocol meaning here.
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => break,
                }
            }
            outgoing = rx.recv() => {
                match outgoing {
                    Some(msg) => {
                        let is_close = matches!(msg, Message::Close(_));
                        if socket.send(msg).await.is_err() {
                            break;
                        }
                        if is_close {
                            break;
                        }
                    }
                    // Unreachable in practice: this function always holds its own `tx` clone
                    // alongside the one stored in the registry, so the channel never closes
                    // while this loop is still running.
                    None => break,
                }
            }
        }
    }

    // Checklist #12: on WS close, only remove the connection registry entry. Do NOT cancel
    // in-flight correlated requests for this instance — they expire via their own timeout in
    // `RelayService`/`CorrelationTable`, exactly like the TS version. Deliberate, not a gap.
    registry.unregister(connection_id);
}

fn handle_message(
    connection_id: ConnectionId,
    text: &str,
    registry: &ConnectionRegistry,
    relay: &RelayService,
    tx: &mpsc::UnboundedSender<Message>,
) {
    let envelope: Envelope = match serde_json::from_str(text) {
        Ok(envelope) => envelope,
        // Invalid JSON pre- or post-auth: discarded silently, WS stays open (checklist #4).
        Err(_) => return,
    };

    if let Envelope::AuthResponse {
        ref instance_id,
        ref public_key,
        ref signature,
        ref platform,
        ref version,
    } = envelope
    {
        handle_auth_response(
            connection_id,
            instance_id.clone(),
            public_key.clone(),
            signature.clone(),
            platform.clone(),
            version.clone(),
            registry,
            tx,
        );
        return;
    }

    let authenticated = registry
        .get_attachment(connection_id)
        .map(|a| a.authenticated)
        .unwrap_or(false);
    if !authenticated {
        // No business message is accepted before auth completes (checklist #4).
        return;
    }

    match &envelope {
        Envelope::Heartbeat => {
            // specs/034: STRICT no-op. Echoing a heartbeat back here caused a real production
            // Durable Object quota incident (hundreds of thousands of msgs/sec reproduced
            // locally) — the agent also replies to any incoming heartbeat with another one, so
            // an echo creates an infinite ping-pong. NEVER "fix" this into an echo
            // (checklist #5).
        }
        Envelope::SessionInitAck { .. } => relay.resolve_session_init_ack(envelope.clone()),
        Envelope::RpcResponse { .. } => relay.resolve_rpc_response(envelope.clone()),
        _ => {}
    }
}

/// Port of `handleAuthResponse` (`registry.ts:97-135`).
fn handle_auth_response(
    connection_id: ConnectionId,
    instance_id: String,
    public_key: String,
    signature: String,
    platform: String,
    version: String,
    registry: &ConnectionRegistry,
    tx: &mpsc::UnboundedSender<Message>,
) {
    let Some(pending_nonce) = registry
        .get_attachment(connection_id)
        .and_then(|a| a.pending_nonce)
    else {
        return;
    };

    if !verify_challenge(&public_key, &pending_nonce, &instance_id, &signature) {
        // Checklist #3: close 4001, no JSON message sent before this.
        let _ = tx.send(Message::Close(Some(CloseFrame {
            code: CLOSE_CODE_AUTH_FAILED,
            reason: CLOSE_REASON_AUTH_FAILED.into(),
        })));
        return;
    }

    // Checklist #3: replace any existing connection for this instance_id — after verifying the
    // new connection's signature, and before registering the new connection's attachment.
    for handle in registry.find_duplicate_instance_handles(&instance_id, connection_id) {
        handle.close(CLOSE_CODE_REPLACED, CLOSE_REASON_REPLACED);
    }

    let connected_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    registry.update_attachment(
        connection_id,
        ConnectionAttachment {
            authenticated: true,
            pending_nonce: None,
            instance_id: Some(instance_id),
            platform: Some(platform),
            version: Some(version),
            connected_at: Some(connected_at),
            public_key: Some(public_key),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::ConnectionAttachment;
    use ed25519_dalek::{Signer, SigningKey};
    use rand_core::OsRng;

    fn fake_sender() -> (
        mpsc::UnboundedSender<Message>,
        mpsc::UnboundedReceiver<Message>,
    ) {
        mpsc::unbounded_channel()
    }

    fn sign(signing_key: &SigningKey, nonce_hex: &str, instance_id: &str) -> String {
        let mut message = hex::decode(nonce_hex).unwrap();
        message.extend_from_slice(instance_id.as_bytes());
        hex::encode(signing_key.sign(&message).to_bytes())
    }

    /// Unit-level check (no real WebSocket) of the "should this existing connection be replaced,
    /// and with what close code" decision made inside `handle_auth_response`: a valid
    /// auth_response for an instance_id that already has a live connection must close exactly
    /// that other connection with 4002, and must leave an unrelated instance's connection alone.
    #[tokio::test]
    async fn successful_auth_replaces_the_existing_connection_for_the_same_instance_with_4002() {
        let registry = ConnectionRegistry::new();
        let signing_key = SigningKey::generate(&mut OsRng);
        let instance_id = "7K4M-P9Q2";

        let (old_tx, mut old_rx) = fake_sender();
        let old_id = registry.next_connection_id();
        registry.register(
            old_id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some(instance_id.to_string()),
                ..Default::default()
            },
            old_tx,
        );

        let (unrelated_tx, mut unrelated_rx) = fake_sender();
        let unrelated_id = registry.next_connection_id();
        registry.register(
            unrelated_id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("OTHER-0000".to_string()),
                ..Default::default()
            },
            unrelated_tx,
        );

        let (new_tx, _new_rx) = fake_sender();
        let new_id = registry.next_connection_id();
        let nonce = "deadbeef".to_string();
        registry.register(
            new_id,
            ConnectionAttachment {
                authenticated: false,
                pending_nonce: Some(nonce.clone()),
                ..Default::default()
            },
            new_tx.clone(),
        );

        let signature = sign(&signing_key, &nonce, instance_id);
        let public_key = hex::encode(signing_key.verifying_key().to_bytes());

        handle_auth_response(
            new_id,
            instance_id.to_string(),
            public_key,
            signature,
            "Linux".to_string(),
            "1.0.0".to_string(),
            &registry,
            &new_tx,
        );

        let close_msg = old_rx.try_recv().expect("old connection should be closed");
        match close_msg {
            Message::Close(Some(frame)) => {
                assert_eq!(frame.code, CLOSE_CODE_REPLACED);
                assert_eq!(frame.reason.as_str(), CLOSE_REASON_REPLACED);
            }
            other => panic!("expected a close frame, got {other:?}"),
        }
        assert!(
            unrelated_rx.try_recv().is_err(),
            "unrelated instance must not be closed"
        );

        let new_attachment = registry.get_attachment(new_id).unwrap();
        assert!(new_attachment.authenticated);
        assert_eq!(new_attachment.instance_id, Some(instance_id.to_string()));
    }

    /// Unit-level check of the auth-failure path: an invalid signature must close the new
    /// connection with 4001 and must NOT touch the registry attachment (never marked
    /// authenticated) nor close any unrelated connection.
    #[tokio::test]
    async fn failed_auth_closes_with_4001_and_does_not_authenticate() {
        let registry = ConnectionRegistry::new();

        let (new_tx, mut new_rx) = fake_sender();
        let new_id = registry.next_connection_id();
        registry.register(
            new_id,
            ConnectionAttachment {
                authenticated: false,
                pending_nonce: Some("deadbeef".to_string()),
                ..Default::default()
            },
            new_tx.clone(),
        );

        handle_auth_response(
            new_id,
            "7K4M-P9Q2".to_string(),
            "not-a-valid-hex-key".to_string(),
            "not-a-valid-signature".to_string(),
            "Linux".to_string(),
            "1.0.0".to_string(),
            &registry,
            &new_tx,
        );

        let close_msg = new_rx.try_recv().expect("connection should be closed");
        match close_msg {
            Message::Close(Some(frame)) => {
                assert_eq!(frame.code, CLOSE_CODE_AUTH_FAILED);
                assert_eq!(frame.reason.as_str(), CLOSE_REASON_AUTH_FAILED);
            }
            other => panic!("expected a close frame, got {other:?}"),
        }

        let attachment = registry.get_attachment(new_id).unwrap();
        assert!(!attachment.authenticated);
    }

    #[test]
    fn heartbeat_after_auth_sends_nothing_back() {
        let registry = ConnectionRegistry::new();
        let relay = RelayService::new(registry.clone());
        let (tx, mut rx) = fake_sender();
        let id = registry.next_connection_id();
        registry.register(
            id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("7K4M-P9Q2".to_string()),
                ..Default::default()
            },
            tx.clone(),
        );

        handle_message(
            id,
            r#"{"type":"heartbeat"}"#,
            &registry,
            &relay,
            &tx,
        );

        assert!(
            rx.try_recv().is_err(),
            "heartbeat must never be echoed back"
        );
    }

    #[test]
    fn pre_auth_business_message_is_discarded_without_closing() {
        let registry = ConnectionRegistry::new();
        let relay = RelayService::new(registry.clone());
        let (tx, mut rx) = fake_sender();
        let id = registry.next_connection_id();
        registry.register(
            id,
            ConnectionAttachment {
                authenticated: false,
                pending_nonce: Some("deadbeef".to_string()),
                ..Default::default()
            },
            tx.clone(),
        );

        handle_message(
            id,
            r#"{"type":"rpc_response","request_id":"r1","session_id":"s1","instance_id":"i1","status":200,"payload":"x"}"#,
            &registry,
            &relay,
            &tx,
        );

        assert!(
            rx.try_recv().is_err(),
            "nothing should be sent, connection stays open"
        );
    }

    #[test]
    fn invalid_json_is_discarded_without_closing() {
        let registry = ConnectionRegistry::new();
        let relay = RelayService::new(registry.clone());
        let (tx, mut rx) = fake_sender();
        let id = registry.next_connection_id();
        registry.register(id, ConnectionAttachment::default(), tx.clone());

        handle_message(
            id,
            "not json at all",
            &registry,
            &relay,
            &tx,
        );

        assert!(rx.try_recv().is_err());
    }
}
