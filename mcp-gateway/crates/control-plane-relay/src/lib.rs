//! `control-plane-relay` — Rust port of the agent-facing relay/registry logic that lives in the
//! Node/TS `worker/` project (`worker/src/server/registry.ts`, `worker/src/server/state.ts`,
//! `worker/src/crypto.ts`). See `odd/tasks/049-rust-control-plane-fusion.md` for the full
//! protocol-compatibility checklist this crate implements — every behavior here is a
//! protocol-compatibility requirement, not a style choice, because the existing Rust `agent/`
//! client depends on the exact wire format and is not modified by this port.
//!
//! This crate is wired into `bin/mcp-server`'s live router: `ws::router` exposes `/agent-connect`
//! (T05/T06), and `bin/mcp-server/src/relay_http_route.rs` (T08) bridges the HTTP side
//! (`/{instance_id}/session-init`, `/{instance_id}/api/*`) that `agent-channel`/the browser's
//! `secureChannel.ts` call into `relay::RelayService::handle_session_init`/
//! `handle_gateway_request` below. Its public surface:
//!
//! - [`protocol::Envelope`] — the wire message union.
//! - [`crypto::verify_challenge`] — Ed25519 challenge/response verification.
//! - [`registry::ConnectionRegistry`] — in-memory connection registry (`find_agent_handle`,
//!   `find_agent_public_key`, `list_agents`, duplicate-connection detection).
//! - [`correlation::CorrelationTable`] — generic request/response correlation with timeout.
//! - [`relay::RelayService`] — `handle_gateway_request`/`handle_session_init`, built on top of
//!   the registry and two correlation tables (one for RPC, one for session-init).
//! - [`ws::router`] — an `axum::Router` builder exposing the agent WS upgrade endpoint, for a
//!   later task to mount into the fused control-plane binary.

pub mod correlation;
pub mod crypto;
pub mod protocol;
pub mod registry;
pub mod relay;
pub mod ws;

pub use correlation::{CorrelationError, CorrelationTable};
pub use protocol::Envelope;
pub use registry::{AgentHandle, AgentSummary, ConnectionAttachment, ConnectionId, ConnectionRegistry};
pub use relay::{RelayError, RelayService, GATEWAY_TIMEOUT_MS, SESSION_INIT_TIMEOUT_MS};
pub use ws::{router, AGENT_CONNECT_PATH};
