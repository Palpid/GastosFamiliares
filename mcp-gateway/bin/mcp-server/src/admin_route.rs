//! Admin/internal HTTP endpoints migrated from the Node `worker/src/server/index.ts` into the
//! fused control-plane binary (T06, `odd/tasks/049-rust-control-plane-fusion.md`).
//!
//! Byte-for-byte port of `handleAdmin` (`index.ts:217-226`, protected by `ADMIN_SECRET`) and
//! `handleInternalPublicKey` (`index.ts:192-214`, protected by `INTERNAL_GATEWAY_SECRET`), now
//! backed by `control_plane_relay::ConnectionRegistry` instead of `worker/src/server/state.ts`'s
//! in-memory map. The Bearer-token check is a **plain, case-sensitive string comparison** against
//! `"Bearer <secret>"` — not constant-time — exactly matching the TS source's `auth !== expected`;
//! this is intentional, not an oversight, since the TS version never used a timing-safe
//! comparison either. An empty configured secret always rejects (fail-closed), matching the TS
//! `!SECRET || auth !== expected` short-circuit.
//!
//! `/admin/agents` matches on pathname alone in the TS source (not method), so GET and POST both
//! hit the identical list handler — preserved here on purpose, see [`list_agents`].

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Json;
use axum::Router;
use control_plane_relay::ConnectionRegistry;
use serde_json::json;

#[derive(Clone)]
pub struct AdminRouteState {
    pub registry: ConnectionRegistry,
    /// `ADMIN_SECRET` — protects `GET|POST /admin/agents` (FR-019).
    pub admin_secret: String,
    /// `INTERNAL_GATEWAY_SECRET` — protects `GET /internal/agents/:instance_id/public-key`. Same
    /// env var, and in production the same *value*, as the one `main.rs` already reads to
    /// authenticate this process's own outbound calls to `CONTROL_PLANE_BASE_URL` (via
    /// `keycloak_admin::ControlPlaneKeyResolver`) — after fusion `CONTROL_PLANE_BASE_URL` points
    /// back at this same binary, so the secret this process sends as a client and the secret it
    /// checks here as a server are the same relationship that already existed pre-fusion, not a
    /// new collision (see the T05/T06 commit message and the Progreso entry in
    /// `odd/tasks/049-rust-control-plane-fusion.md` for the full reasoning).
    pub internal_gateway_secret: String,
}

pub fn router(state: AdminRouteState) -> Router {
    Router::new()
        .route("/admin/agents", get(list_agents).post(list_agents))
        .route(
            "/internal/agents/{instance_id}/public-key",
            get(public_key),
        )
        .with_state(state)
}

/// Port of `handleAdmin` (`index.ts:217-226`) + `handleListAgents` (`registry.ts:276-284`).
async fn list_agents(State(state): State<AdminRouteState>, headers: HeaderMap) -> Response {
    if !is_authorized(&state.admin_secret, &headers) {
        return unauthorized();
    }
    let agents = state.registry.list_agents();
    (
        StatusCode::OK,
        Json(json!({ "connected_count": agents.len(), "agents": agents })),
    )
        .into_response()
}

/// Port of `handleInternalPublicKey` (`index.ts:192-214`). Response field is `publicKey`
/// (camelCase), exactly as the TS source serializes it — not `public_key`.
async fn public_key(
    State(state): State<AdminRouteState>,
    headers: HeaderMap,
    Path(instance_id): Path<String>,
) -> Response {
    if !is_authorized(&state.internal_gateway_secret, &headers) {
        return unauthorized();
    }
    match state.registry.find_agent_public_key(&instance_id) {
        Some(public_key) => {
            (StatusCode::OK, Json(json!({ "publicKey": public_key }))).into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Instancia no conectada" })),
        )
            .into_response(),
    }
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "No autorizado" })),
    )
        .into_response()
}

/// Exact port of the TS comparison: `!secret || auth !== "Bearer ${secret}"`. Plain string
/// equality, case-sensitive, not constant-time, fails closed on an empty configured secret.
fn is_authorized(secret: &str, headers: &HeaderMap) -> bool {
    if secret.is_empty() {
        return false;
    }
    let expected = format!("Bearer {secret}");
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use control_plane_relay::ConnectionAttachment;
    use tokio::sync::mpsc;
    use tower::ServiceExt;

    fn fake_sender() -> mpsc::UnboundedSender<axum::extract::ws::Message> {
        let (tx, _rx) = mpsc::unbounded_channel();
        tx
    }

    fn state_with_one_agent() -> (AdminRouteState, &'static str, &'static str) {
        let registry = ConnectionRegistry::new();
        let id = registry.next_connection_id();
        registry.register(
            id,
            ConnectionAttachment {
                authenticated: true,
                instance_id: Some("7K4M-P9Q2".to_string()),
                platform: Some("Linux".to_string()),
                version: Some("1.0.0".to_string()),
                public_key: Some("deadbeef".to_string()),
                ..Default::default()
            },
            fake_sender(),
        );
        (
            AdminRouteState {
                registry,
                admin_secret: "admin-secret-de-prueba".to_string(),
                internal_gateway_secret: "internal-secret-de-prueba".to_string(),
            },
            "admin-secret-de-prueba",
            "internal-secret-de-prueba",
        )
    }

    async fn request(app: Router, uri: &str, bearer: Option<&str>) -> axum::response::Response {
        let mut builder = Request::builder().uri(uri).method("GET");
        if let Some(token) = bearer {
            builder = builder.header(
                axum::http::header::AUTHORIZATION,
                format!("Bearer {token}"),
            );
        }
        app.oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn admin_agents_rejects_missing_bearer() {
        let (state, _admin, _internal) = state_with_one_agent();
        let response = request(router(state), "/admin/agents", None).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn admin_agents_rejects_wrong_bearer() {
        let (state, _admin, _internal) = state_with_one_agent();
        let response = request(router(state), "/admin/agents", Some("not-the-secret")).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn admin_agents_succeeds_with_correct_bearer_and_lists_the_connected_agent() {
        let (state, admin_secret, _internal) = state_with_one_agent();
        let response = request(router(state), "/admin/agents", Some(admin_secret)).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["connected_count"], 1);
        assert_eq!(json["agents"][0]["instance_id"], "7K4M-P9Q2");
    }

    /// Empty configured secret must fail closed — any Bearer value (even one that happens to be
    /// the literal string "Bearer ") is rejected, matching the TS `!SECRET || ...` short-circuit.
    #[tokio::test]
    async fn admin_agents_rejects_everything_when_the_configured_secret_is_empty() {
        let (mut state, _admin, _internal) = state_with_one_agent();
        state.admin_secret = String::new();
        let response = request(router(state), "/admin/agents", Some("")).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn public_key_rejects_missing_bearer() {
        let (state, _admin, _internal) = state_with_one_agent();
        let response = request(
            router(state),
            "/internal/agents/7K4M-P9Q2/public-key",
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn public_key_rejects_wrong_bearer() {
        let (state, _admin, _internal) = state_with_one_agent();
        let response = request(
            router(state),
            "/internal/agents/7K4M-P9Q2/public-key",
            Some("not-the-secret"),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn public_key_succeeds_with_correct_bearer_for_a_connected_instance() {
        let (state, _admin, internal_secret) = state_with_one_agent();
        let response = request(
            router(state),
            "/internal/agents/7K4M-P9Q2/public-key",
            Some(internal_secret),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["publicKey"], "deadbeef");
    }

    #[tokio::test]
    async fn public_key_returns_404_for_an_unknown_instance_with_a_valid_bearer() {
        let (state, _admin, internal_secret) = state_with_one_agent();
        let response = request(
            router(state),
            "/internal/agents/NOPE-0000/public-key",
            Some(internal_secret),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
