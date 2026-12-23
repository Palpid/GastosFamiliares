//! HTTP bridge between the browser/`mcp-gateway`-facing relay contract
//! (`POST /{instance_id}/session-init`, `POST /{instance_id}/api/...`) and
//! [`control_plane_relay::RelayService`].
//!
//! **Gap found and fixed during T08** (`odd/tasks/049-rust-control-plane-fusion.md`): T05/T06
//! mounted `/agent-connect` (the WS side, agents connecting in) and the admin/internal routes,
//! but never mounted the HTTP side of the relay that `agent-channel::AgentChannel::establish`/
//! `request` (`mcp-gateway/crates/agent-channel/src/lib.rs`) and the browser's
//! `secureChannel.ts` actually call. Without this module, every `session-init`/business call
//! fell through to the static-file fallback and was rejected with 405 (only GET/HEAD) — the
//! relay/registry worked end-to-end over WS, but nothing on the HTTP side ever reached it.
//!
//! Byte-for-byte port of the relevant slice of `worker/src/server/registry.ts`
//! (`handleSessionInit`/`handleGatewayRequest`) and `worker/src/server/index.ts`'s
//! `INSTANCE_ROUTE` (`/^\/([0-9A-Z]{4}-[0-9A-Z]{4})\/(session-init|api\/.*)$/i`) — this module
//! only claims exactly those two shapes, nothing broader, so it cannot shadow
//! `oauth_route`'s `/{instance_id}/login|authorize|consent` or `mcp_route`'s
//! `/{instance_id}/mcp*`. Checklist items honored here: #7 (payload forwarded opaque, never
//! decoded), #8 (operation string keeps the `api/` prefix and query string; the real HTTP
//! method always arrives via `X-HTTP-Method-Override`, transport is always `POST`), #11 (no
//! per-agent queue — concurrency is handled by `RelayService`, this module is a thin bridge).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use control_plane_relay::{RelayError, RelayService};
use serde::{Deserialize, Serialize};

pub fn router(relay: RelayService) -> Router {
    Router::new()
        .route("/{instance_id}/session-init", post(session_init))
        .route("/{instance_id}/api/{*rest}", post(gateway_request))
        .with_state(relay)
}

#[derive(Deserialize)]
struct SessionInitBody {
    session_id: String,
    browser_ephemeral_pubkey: String,
}

#[derive(Serialize)]
struct SessionInitResponseBody {
    agent_ephemeral_pubkey: String,
}

/// `POST /{instance_id}/session-init` — same contract as `SecureChannel.establish` (browser) and
/// `AgentChannel::establish` (`agent-channel`): opaque hex ECDH material in, opaque hex material
/// out. Never decodes/interprets the X25519 public keys (checklist #7's spirit applied to the
/// handshake, not just the business payload).
async fn session_init(
    State(relay): State<RelayService>,
    Path(instance_id): Path<String>,
    Json(body): Json<SessionInitBody>,
) -> Response {
    match relay
        .handle_session_init(&body.session_id, &instance_id, &body.browser_ephemeral_pubkey)
        .await
    {
        Ok(agent_ephemeral_pubkey) => {
            Json(SessionInitResponseBody { agent_ephemeral_pubkey }).into_response()
        }
        Err(error) => relay_error_response(error),
    }
}

#[derive(Deserialize)]
struct GatewayPathParams {
    instance_id: String,
    rest: String,
}

/// `POST /{instance_id}/api/{*rest}` — same contract as `SecureChannel.request`/
/// `AgentChannel::request`: the real HTTP method travels in `X-HTTP-Method-Override` (transport
/// is always `POST`), the body is the already-encrypted opaque payload (base64 text), and the
/// `operation` string handed to the relay must keep the `api/` prefix and query string intact
/// (checklist #8) — `rest` from the `{*rest}` wildcard never includes a leading slash, so
/// `"{method} /api/{rest}{query}"` reproduces the exact `"<MÉTODO> /api/<ruta>?<query>"` shape
/// `worker/src/server/index.ts` built.
async fn gateway_request(
    State(relay): State<RelayService>,
    Path(params): Path<GatewayPathParams>,
    headers: HeaderMap,
    uri: Uri,
    body: String,
) -> Response {
    let method = headers
        .get("x-http-method-override")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("GET");
    let session_id = headers
        .get("x-session-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let query = uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    let operation = format!("{method} /api/{}{query}", params.rest);

    match relay
        .handle_gateway_request(&params.instance_id, session_id, &operation, body)
        .await
    {
        Ok((status, payload)) => {
            (StatusCode::from_u16(status).unwrap_or(StatusCode::OK), payload).into_response()
        }
        Err(error) => relay_error_response(error),
    }
}

/// Equivalent of the worker's 503 ("instancia no disponible")/504 (timeout) responses
/// (`registry.ts`'s `GATEWAY_TIMEOUT_MS`/`SESSION_INIT_TIMEOUT_MS` paths) — `agent-channel`
/// already maps exactly these two status codes back to `GatewayError::InstanceUnavailable`/
/// `Timeout`. `UnexpectedResponse` (the agent replied with the wrong envelope type — should
/// never happen with an unmodified `agent/`) maps to 502, a case the TS source had no equivalent
/// for because it never distinguished it from a protocol bug.
fn relay_error_response(error: RelayError) -> Response {
    match error {
        RelayError::Unavailable => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        RelayError::Timeout => StatusCode::GATEWAY_TIMEOUT.into_response(),
        RelayError::UnexpectedResponse => StatusCode::BAD_GATEWAY.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use control_plane_relay::ConnectionRegistry;
    use tower::ServiceExt;

    fn relay_with_no_agents() -> RelayService {
        RelayService::new(ConnectionRegistry::new())
    }

    #[tokio::test]
    async fn session_init_against_an_unknown_instance_is_503() {
        let app = router(relay_with_no_agents());
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/NOPE-0000/session-init")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "session_id": "s1",
                            "instance_id": "NOPE-0000",
                            "browser_ephemeral_pubkey": "00"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn gateway_request_against_an_unknown_instance_is_503() {
        let app = router(relay_with_no_agents());
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/NOPE-0000/api/auth/login")
                    .header("x-http-method-override", "POST")
                    .header("x-session-id", "s1")
                    .body(Body::from("opaque"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    /// Checklist #8: query string and `api/` prefix must survive into the `operation` string the
    /// relay receives — verified end-to-end-ish via a fake agent handle, same pattern as
    /// `relay.rs`'s own test.
    #[tokio::test]
    async fn gateway_request_preserves_api_prefix_and_query_string_in_the_operation() {
        use control_plane_relay::{ConnectionAttachment, Envelope};
        use tokio::sync::mpsc;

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
            let Envelope::RpcRequest { request_id, operation, .. } =
                serde_json::from_str(&sent).unwrap()
            else {
                panic!("expected an rpc_request envelope");
            };
            assert_eq!(operation, "GET /api/tickets?page=2");
            relay_for_agent.resolve_rpc_response(Envelope::RpcResponse {
                request_id,
                session_id: "session-1".to_string(),
                instance_id: "7K4M-P9Q2".to_string(),
                status: 200,
                payload: "opaque-response".to_string(),
            });
        });

        let app = router(relay);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/7K4M-P9Q2/api/tickets?page=2")
                    .header("x-http-method-override", "GET")
                    .header("x-session-id", "session-1")
                    .body(Body::from("opaque-request"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
}
