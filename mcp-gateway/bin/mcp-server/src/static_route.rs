//! Static frontend serving — port of `worker/src/server/static.ts`'s behavior (T05,
//! `odd/tasks/049-rust-control-plane-fusion.md`): serve the built frontend from a configurable
//! directory, with SPA fallback (any path with no matching file serves `index.html`).
//!
//! Mounted as the single process-wide [`combined_fallback`] — the lowest-priority route in the
//! fused app. It defers to [`oauth_route::fallback`] FIRST (the OAuth AS's own catch-all, which
//! forwards `/{instance_id}/token`, `/register`, `/revoke`, etc. to `oauth-as`'s internal router)
//! and only serves a static file / the SPA page when that yields a plain 404 — so static assets
//! never shadow a real OAuth AS endpoint, nor any named route (those are matched by axum before
//! any fallback runs at all, regardless of this module).
//!
//! Anti-path-traversal: delegated entirely to `tower_http::services::ServeDir`, NOT a hand-rolled
//! `startsWith(PUBLIC_DIR)` guard like the TS source's `safePath` check. Verified directly against
//! the pinned version in use (`tower-http = "0.6"`, resolved to `0.6.11` in `Cargo.lock`) rather
//! than assumed: `ServeVariant::build_and_validate_path` in
//! `tower-http-0.6.11/src/services/fs/serve_dir/mod.rs` walks the percent-decoded path's
//! `Component`s and returns `None` (→ 404) on any `Component::ParentDir` (`..`),
//! `Component::Prefix`/`Component::RootDir` (absolute/drive paths), or a segment containing a
//! backslash — so a traversal attempt can only ever produce a 404 (which this module's
//! `.fallback(ServeFile::new(index_html))` then turns into the SPA page, never into a file read
//! outside `public_dir`). Covered by this module's own tests below.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

use crate::oauth_route::{self, OauthRouteState};

/// Env var holding the directory with the built frontend assets — equivalent of the TS
/// `PUBLIC_DIR` constant (`worker/src/server/static.ts`: `path.resolve(process.cwd(), 'public')`).
/// Made an explicit env var here (not a cwd-relative convention) since this binary may be
/// launched by systemd/Docker from a working directory that isn't the frontend's build output.
pub const FRONTEND_PUBLIC_DIR_ENV: &str = "FRONTEND_PUBLIC_DIR";

/// Default directory name when the env var is unset — same relative name the TS version always
/// used (`public/`), resolved against the process's current working directory.
pub const DEFAULT_FRONTEND_PUBLIC_DIR: &str = "public";

/// Resolves the configured public dir from the environment (see [`FRONTEND_PUBLIC_DIR_ENV`]).
pub fn public_dir_from_env() -> PathBuf {
    std::env::var(FRONTEND_PUBLIC_DIR_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_FRONTEND_PUBLIC_DIR))
}

#[derive(Clone)]
pub struct StaticFallbackState {
    pub oauth: OauthRouteState,
    pub public_dir: Arc<PathBuf>,
}

/// The process-wide fallback. See the module doc for the priority rationale.
pub async fn combined_fallback(State(state): State<StaticFallbackState>, request: Request<Body>) -> Response {
    let method = request.method().clone();
    let uri = request.uri().clone();
    let headers = request.headers().clone();

    let oauth_response = oauth_route::fallback(State(state.oauth.clone()), request).await;
    if oauth_response.status() != StatusCode::NOT_FOUND {
        return oauth_response;
    }

    // The OAuth catch-all never needs (and for the 404-before-touching-the-body case above,
    // never reads) the original body, so re-issuing a fresh empty-body request with the same
    // method/uri/headers for the static lookup is safe — `ServeDir`/`ServeFile` only ever read
    // method/uri/headers (e.g. `Range`, `If-None-Match`), never a request body.
    let mut static_request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .expect("method/uri from an already-parsed request are always valid");
    *static_request.headers_mut() = headers;

    serve_static(&state.public_dir, static_request).await
}

/// Request path prefix for Vite's content-hashed build output (`index-<hash>.js`/`.css`, see
/// `frontend/vite.config.ts`'s default `outDir`/`assets` layout and the absolute `/assets/...`
/// references emitted into `index.html`). Every file under this prefix is safe to cache forever
/// — a changed file gets a new hash and therefore a new URL — unlike `index.html` itself, which
/// keeps a stable name across deploys and must always be revalidated so visitors pick up new
/// asset references.
const HASHED_ASSETS_PREFIX: &str = "/assets/";

async fn serve_static(public_dir: &Path, request: Request<Body>) -> Response {
    // T09/051 (Core Web Vitals): Lighthouse flagged ~1.1MB of wasted repeat-visit bytes because
    // this handler sent no `Cache-Control` at all. Decided by request path (not by whether
    // `ServeDir` matched a real file vs. fell back to `index.html`), since the SPA-fallback
    // response for an unknown client-side route must get the SAME short cache as `index.html`
    // itself, never the long one.
    let is_hashed_asset = request.uri().path().starts_with(HASHED_ASSETS_PREFIX);

    let index_html = public_dir.join("index.html");
    let service = ServeDir::new(public_dir).fallback(ServeFile::new(index_html));
    let mut response = match service.oneshot(request).await {
        Ok(response) => response.into_response(),
        Err(infallible) => match infallible {},
    };

    if is_hashed_asset {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }

    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::Request;
    use oauth_local_storage::SqliteStorageFactory;
    use std::sync::Arc as StdArc;

    /// A throwaway `<root>/public` directory under the system temp dir, removed (whole `root`,
    /// including anything written as a `root`-level sibling of `public/`) on `Drop`. Avoids
    /// adding a new `tempfile` dependency for a handful of tests.
    struct TempPublicDir {
        root: PathBuf,
        path: PathBuf,
    }

    impl TempPublicDir {
        fn new(unique: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "mcp-gateway-static-route-test-{unique}-{}",
                std::process::id()
            ));
            let path = root.join("public");
            std::fs::create_dir_all(&path).unwrap();
            Self { root, path }
        }
    }

    impl Drop for TempPublicDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn write(dir: &Path, name: &str, contents: &str) {
        std::fs::write(dir.join(name), contents).unwrap();
    }

    fn test_oauth_state() -> OauthRouteState {
        OauthRouteState::new(
            StdArc::new(SqliteStorageFactory::open_in_memory().unwrap()),
            StdArc::new(agent_channel::SessionManager::new(reqwest::Client::new())),
            "http://unused.invalid".to_string(),
            "http://127.0.0.1:9999".to_string(),
        )
    }

    fn state_for(public_dir: &Path) -> StaticFallbackState {
        StaticFallbackState {
            oauth: test_oauth_state(),
            public_dir: StdArc::new(public_dir.to_path_buf()),
        }
    }

    async fn get(state: StaticFallbackState, uri: &str) -> Response {
        let request = Request::builder()
            .method("GET")
            .uri(uri)
            .body(Body::empty())
            .unwrap();
        combined_fallback(State(state), request).await
    }

    #[tokio::test]
    async fn serves_an_existing_file_as_is() {
        let dir = TempPublicDir::new("existing-file");
        write(&dir.path, "index.html", "<html>spa</html>");
        write(&dir.path, "foo.txt", "hello-static");

        let response = get(state_for(&dir.path), "/foo.txt").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"hello-static");
    }

    #[tokio::test]
    async fn falls_back_to_index_html_for_an_unknown_spa_route() {
        let dir = TempPublicDir::new("spa-fallback");
        write(&dir.path, "index.html", "<html>spa</html>");

        let response = get(state_for(&dir.path), "/some/client/side/route").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(&body[..], b"<html>spa</html>");
    }

    /// Anti-path-traversal: a request that tries to escape `public_dir` with `..` must never
    /// read the sibling secret file — at most it gets the SPA `index.html`, exactly like any
    /// other unmatched path.
    #[tokio::test]
    async fn never_escapes_the_public_dir_even_with_a_percent_encoded_traversal_attempt() {
        let dir = TempPublicDir::new("traversal");
        write(&dir.path, "index.html", "<html>spa</html>");
        // Sibling file OUTSIDE public_dir, one level up, with the EXACT name the traversal
        // attempt below targets — if `ServeDir` failed to block `..`, this is exactly the file
        // it would read instead of falling back to the SPA page.
        std::fs::write(
            dir.root.join("outside-secret.txt"),
            "top-secret-outside-contents",
        )
        .unwrap();

        // "%2e%2e" is a percent-encoded "..": a literal ".." in the URI path would be rejected
        // or normalized by the URI parser before `ServeDir` ever sees it, so the percent-encoded
        // form is the realistic attack shape `ServeDir`'s own decoding step has to defend
        // against.
        let response = get(state_for(&dir.path), "/%2e%2e/outside-secret.txt").await;

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_ne!(
            &body[..],
            b"top-secret-outside-contents",
            "traversal attempt must never read a file outside public_dir"
        );
        // Falls through to the SPA page, same as any other unmatched path.
        assert_eq!(&body[..], b"<html>spa</html>");
    }
}
