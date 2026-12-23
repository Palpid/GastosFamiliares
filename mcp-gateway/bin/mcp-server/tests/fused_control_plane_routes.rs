//! specs/049-rust-control-plane-fusion (T05-T06): confirms the fused `mcp-gateway` binary's
//! `Router` (built by `mcp_server::build_app`, the same entry point `main.rs` uses) actually
//! serves `/agent-connect` — the one piece of wiring that can't be exercised by `admin_route.rs`/
//! `static_route.rs`'s own unit tests, which build their sub-routers in isolation. The
//! Bearer-secret enforcement and static/SPA behavior are covered in depth by those modules' own
//! `#[cfg(test)]` suites; this file only checks that `build_app` actually mounts
//! `control_plane_relay::router` alongside everything else.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use mcp_server::{build_app, AppConfig};
use oauth_local_storage::SqliteStorageFactory;
use tower::ServiceExt;

const PUBLIC_BASE_URL: &str = "http://127.0.0.1:4000";

fn config() -> AppConfig {
    AppConfig {
        control_plane_base_url: "http://unused.invalid".to_string(),
        internal_gateway_secret: String::new(),
        admin_secret: String::new(),
        public_base_url: PUBLIC_BASE_URL.to_string(),
        oauth_factory: Arc::new(SqliteStorageFactory::open_in_memory().unwrap()),
        frontend_public_dir: std::path::PathBuf::from("/unused-in-tests/public"),
    }
}

/// A plain GET with no `Upgrade`/`Connection` headers can never complete a WS handshake, but it
/// proves the route exists and is wired to axum's `WebSocketUpgrade` extractor: an unmatched path
/// would fall through to the static/SPA fallback (200, serving `index.html` or a 404 if the
/// directory doesn't exist) or to the OAuth catch-all (also 404 for a single-segment path like
/// `/agent-connect`), neither of which is "400 Bad Request". `WebSocketUpgrade`'s own rejection
/// for a non-upgrade request is exactly that 400.
#[tokio::test]
async fn agent_connect_is_wired_into_the_fused_router() {
    let app = build_app(config(), reqwest::Client::new());

    let request = Request::builder()
        .method("GET")
        .uri("/agent-connect")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();

    assert_eq!(
        response.status(),
        StatusCode::BAD_REQUEST,
        "expected axum's WebSocketUpgrade rejection (not a 404 from the static/OAuth fallback), \
         which only happens if /agent-connect is actually routed to the ws upgrade handler"
    );
}
