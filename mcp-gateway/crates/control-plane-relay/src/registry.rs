//! In-memory connection registry — port of `worker/src/server/state.ts` (the
//! `Map<WebSocket, ConnectionAttachment>`) plus the lookup helpers from
//! `worker/src/server/registry.ts` (`findAgentSocket`/`findAgentPublicKey`/`handleListAgents`).
//!
//! Same ephemeral character as the TS version: this is lost on process restart and a closed
//! connection is removed explicitly (see `ws.rs`'s close handling) — no persistence of any kind.
//!
//! axum's split WebSocket sink can't be used directly as a map key the way the TS code uses the
//! `ws` library's `WebSocket` object, so each accepted connection is assigned an opaque
//! [`ConnectionId`] and the registry stores an [`AgentHandle`] (a channel to push envelopes/close
//! frames into that connection's own task) instead of the socket itself.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::extract::ws::{CloseFrame, Message};
use serde::Serialize;
use tokio::sync::mpsc;

/// Close code sent when challenge/response auth fails (checklist #3; `registry.ts:112`). No
/// JSON message is ever sent before this close.
pub const CLOSE_CODE_AUTH_FAILED: u16 = 4001;
pub const CLOSE_REASON_AUTH_FAILED: &str = "authentication failed";

/// Close code sent to an existing connection that gets replaced by a new one authenticating for
/// the same `instance_id` (checklist #3; `registry.ts:120`).
pub const CLOSE_CODE_REPLACED: u16 = 4002;
pub const CLOSE_REASON_REPLACED: &str = "replaced by a new connection";

/// Port of `ConnectionAttachment` (`worker/src/server/state.ts:16-31`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConnectionAttachment {
    pub authenticated: bool,
    pub pending_nonce: Option<String>,
    pub instance_id: Option<String>,
    pub platform: Option<String>,
    pub version: Option<String>,
    pub connected_at: Option<String>,
    pub public_key: Option<String>,
}

/// Opaque identity for one live WS connection — the registry key.
pub type ConnectionId = u64;

/// Handle used to push an envelope or a close frame into one live connection's own task, from
/// anywhere in the process (e.g. the relay sending an `rpc_request`, or auth replacing a
/// duplicate connection), without that caller owning the actual WebSocket.
#[derive(Clone)]
pub struct AgentHandle {
    sender: mpsc::UnboundedSender<Message>,
}

impl AgentHandle {
    pub fn new(sender: mpsc::UnboundedSender<Message>) -> Self {
        Self { sender }
    }

    /// Sends a text frame (a serialized [`crate::protocol::Envelope`]). Returns `Err` if the
    /// connection's task has already exited — the caller is expected to treat that like any
    /// other "agent unavailable" case.
    pub fn send_text(&self, text: String) -> Result<(), ()> {
        self.sender.send(Message::Text(text.into())).map_err(|_| ())
    }

    /// Closes the connection with the given WS close code/reason (checklist #3).
    pub fn close(&self, code: u16, reason: &'static str) {
        let _ = self.sender.send(Message::Close(Some(CloseFrame {
            code,
            reason: reason.into(),
        })));
    }
}

struct Entry {
    attachment: ConnectionAttachment,
    handle: AgentHandle,
}

/// Port of the `Map<WebSocket, ConnectionAttachment>` in `worker/src/server/state.ts`, plus the
/// lookup helpers `findAgentSocket`/`findAgentPublicKey`/`handleListAgents` from
/// `worker/src/server/registry.ts`. Cheap to clone (shares the same inner map).
#[derive(Clone, Default)]
pub struct ConnectionRegistry {
    inner: Arc<Mutex<HashMap<ConnectionId, Entry>>>,
    next_id: Arc<AtomicU64>,
}

impl ConnectionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a fresh [`ConnectionId`] for a newly-accepted WS connection.
    pub fn next_connection_id(&self) -> ConnectionId {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Port of `state.ts::register`.
    pub fn register(
        &self,
        id: ConnectionId,
        attachment: ConnectionAttachment,
        sender: mpsc::UnboundedSender<Message>,
    ) {
        self.inner.lock().unwrap().insert(
            id,
            Entry {
                attachment,
                handle: AgentHandle::new(sender),
            },
        );
    }

    /// Port of `state.ts::getAttachment`.
    pub fn get_attachment(&self, id: ConnectionId) -> Option<ConnectionAttachment> {
        self.inner.lock().unwrap().get(&id).map(|e| e.attachment.clone())
    }

    /// Port of `state.ts::updateAttachment`.
    pub fn update_attachment(&self, id: ConnectionId, attachment: ConnectionAttachment) {
        if let Some(entry) = self.inner.lock().unwrap().get_mut(&id) {
            entry.attachment = attachment;
        }
    }

    /// Port of `state.ts::unregister`, called when the WS closes (checklist #12: only cleans up
    /// the registry entry, never cancels in-flight correlated requests for this instance).
    pub fn unregister(&self, id: ConnectionId) {
        self.inner.lock().unwrap().remove(&id);
    }

    /// Port of the duplicate-connection scan in `registry.ts:117-122`
    /// (`handleAuthResponse`): every *other* live connection already authenticated for
    /// `instance_id` must be closed with 4002. Returns handles to close — the caller decides
    /// when to actually send the close (checklist #3: after verifying the new connection's
    /// signature, before registering the new connection's attachment).
    pub fn find_duplicate_instance_handles(
        &self,
        instance_id: &str,
        exclude_id: ConnectionId,
    ) -> Vec<AgentHandle> {
        self.inner
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, entry)| {
                **id != exclude_id && entry.attachment.instance_id.as_deref() == Some(instance_id)
            })
            .map(|(_, entry)| entry.handle.clone())
            .collect()
    }

    /// Port of `registry.ts::findAgentSocket`: the authenticated connection for `instance_id`,
    /// if any is currently live.
    pub fn find_agent_handle(&self, instance_id: &str) -> Option<AgentHandle> {
        self.inner
            .lock()
            .unwrap()
            .values()
            .find(|e| e.attachment.authenticated && e.attachment.instance_id.as_deref() == Some(instance_id))
            .map(|e| e.handle.clone())
    }

    /// Port of `registry.ts::findAgentPublicKey` (specs/037-agent-mcp-server T007a). Only
    /// authenticated connections are considered, and it never confuses two different
    /// `instance_id`s (ported test case below, from `worker/test/registry.test.ts`).
    pub fn find_agent_public_key(&self, instance_id: &str) -> Option<String> {
        self.inner
            .lock()
            .unwrap()
            .values()
            .find(|e| e.attachment.authenticated && e.attachment.instance_id.as_deref() == Some(instance_id))
            .and_then(|e| e.attachment.public_key.clone())
    }

    /// Port of `registry.ts::handleListAgents`'s underlying data (the HTTP/JSON shaping itself
    /// belongs to a later task — this just returns the rows).
    pub fn list_agents(&self) -> Vec<AgentSummary> {
        self.inner
            .lock()
            .unwrap()
            .values()
            .map(|e| AgentSummary {
                instance_id: e.attachment.instance_id.clone().unwrap_or_else(|| "unknown".to_string()),
                platform: e.attachment.platform.clone().unwrap_or_else(|| "unknown".to_string()),
                version: e.attachment.version.clone().unwrap_or_else(|| "unknown".to_string()),
                connected_at: e.attachment.connected_at.clone(),
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgentSummary {
    pub instance_id: String,
    pub platform: String,
    pub version: String,
    pub connected_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    fn fake_handle_sender() -> mpsc::UnboundedSender<Message> {
        let (tx, _rx) = mpsc::unbounded_channel();
        tx
    }

    #[test]
    fn find_agent_public_key_returns_the_key_of_a_connected_authenticated_instance() {
        let registry = ConnectionRegistry::new();
        let id = registry.next_connection_id();
        registry.register(
            id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("7K4M-P9Q2".to_string()),
                public_key: Some("deadbeef".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        assert_eq!(
            registry.find_agent_public_key("7K4M-P9Q2"),
            Some("deadbeef".to_string())
        );
    }

    #[test]
    fn find_agent_public_key_returns_none_for_an_unknown_instance() {
        let registry = ConnectionRegistry::new();
        assert_eq!(registry.find_agent_public_key("NOPE-0000"), None);
    }

    #[test]
    fn find_agent_public_key_ignores_connections_still_pending_auth() {
        let registry = ConnectionRegistry::new();
        let id = registry.next_connection_id();
        registry.register(
            id,
            ConnectionAttachment {
                authenticated: false,
                pending_nonce: Some("nonce-pendiente".to_string()),
                instance_id: Some("7K4M-P9Q2".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        assert_eq!(registry.find_agent_public_key("7K4M-P9Q2"), None);
    }

    /// Ported from `worker/test/registry.test.ts`: "no confunde la clave pública de dos
    /// instancias distintas" — two different authenticated instance_ids must each resolve to
    /// their own public key, never the other's.
    #[test]
    fn find_agent_public_key_does_not_confuse_two_different_instances() {
        let registry = ConnectionRegistry::new();
        let id_a = registry.next_connection_id();
        registry.register(
            id_a,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("AAAA-1111".to_string()),
                public_key: Some("clave-a".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        let id_b = registry.next_connection_id();
        registry.register(
            id_b,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("BBBB-2222".to_string()),
                public_key: Some("clave-b".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        assert_eq!(
            registry.find_agent_public_key("AAAA-1111"),
            Some("clave-a".to_string())
        );
        assert_eq!(
            registry.find_agent_public_key("BBBB-2222"),
            Some("clave-b".to_string())
        );
    }

    #[test]
    fn unregister_removes_the_entry_so_later_lookups_see_nothing() {
        let registry = ConnectionRegistry::new();
        let id = registry.next_connection_id();
        registry.register(
            id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("7K4M-P9Q2".to_string()),
                public_key: Some("deadbeef".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        registry.unregister(id);

        assert_eq!(registry.find_agent_public_key("7K4M-P9Q2"), None);
        assert!(registry.find_agent_handle("7K4M-P9Q2").is_none());
    }

    /// Decision-function test for the "should this existing connection be replaced, and with
    /// what close code" logic (checklist #3), at the unit level since a full WS integration test
    /// is impractical here: a second connection authenticating for the same `instance_id` must
    /// be the only one returned for closing (with code 4002), excluding itself and any unrelated
    /// instance's connection.
    #[test]
    fn find_duplicate_instance_handles_targets_only_other_connections_for_the_same_instance() {
        let registry = ConnectionRegistry::new();

        let old_id = registry.next_connection_id();
        registry.register(
            old_id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("7K4M-P9Q2".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        let unrelated_id = registry.next_connection_id();
        registry.register(
            unrelated_id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("OTHER-0000".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        let new_id = registry.next_connection_id();
        registry.register(
            new_id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("7K4M-P9Q2".to_string()),
                ..Default::default()
            },
            fake_handle_sender(),
        );

        let duplicates = registry.find_duplicate_instance_handles("7K4M-P9Q2", new_id);
        assert_eq!(duplicates.len(), 1);
    }
}
