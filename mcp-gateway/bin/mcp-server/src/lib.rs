//! specs/037-agent-mcp-server / specs/048-local-oauth21-mcp-activation: composición del `Router`
//! de `mcp-gateway` — extraída a una biblioteca (mismo patrón que
//! `/desarrollo2/pruebas/mcp-oauth-demo/src/lib.rs`+`main.rs`) para que
//! `tests/oauth_security_flow.rs` pueda construir el `Router` completo contra un control plane de
//! prueba, sin levantar un proceso real ni depender de variables de entorno. `src/main.rs` es
//! ahora un binario fino: lee el entorno, construye [`AppConfig`] y llama a [`build_app`].

pub mod admin_route;
pub mod mcp_route;
pub mod oauth_registration_policy;
pub mod oauth_route;
pub mod oauth_session;
pub mod relay_http_route;
pub mod static_route;
pub mod tools;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use control_plane_relay::{ConnectionRegistry, RelayService};
use oauth_local_storage::SqliteStorageFactory;

use admin_route::AdminRouteState;
use mcp_route::McpRouteState;
use oauth_route::OauthRouteState;
use static_route::StaticFallbackState;

/// Configuración completa de un proceso `mcp-gateway` — ver `main.rs` para de dónde sale cada
/// campo en producción (variables de entorno) y `tests/oauth_security_flow.rs` para cómo se
/// construye en pruebas (control plane falso, factoría SQLite en memoria).
pub struct AppConfig {
    pub control_plane_base_url: String,
    /// `INTERNAL_GATEWAY_SECRET` — verifica el Bearer ENTRANTE en
    /// `/internal/agents/:instance_id/public-key` (`admin_route`). Antes de la fusión
    /// (specs/049, T06), `CONTROL_PLANE_BASE_URL` apuntaba al proceso `worker` separado que
    /// comprobaba este mismo secreto. specs/061 retiró su otro uso (Bearer SALIENTE del puente de
    /// administración de Keycloak, vía `ControlPlaneKeyResolver`, código muerto desde specs/048) —
    /// este campo ahora solo protege esa verificación entrante.
    pub internal_gateway_secret: String,
    /// `ADMIN_SECRET` — protege `GET|POST /admin/agents` (FR-019, antes en
    /// `worker/src/server/index.ts`).
    pub admin_secret: String,
    /// URL pública de ESTE `mcp-gateway`, sin `/{instance_id}` ni barra final — ver
    /// `oauth_route::OauthRouteState::public_base_url`.
    pub public_base_url: String,
    pub oauth_factory: Arc<SqliteStorageFactory>,
    /// Directorio con el frontend ya construido (equivalente de `PUBLIC_DIR` en
    /// `worker/src/server/static.ts`) — ver `static_route::public_dir_from_env`.
    pub frontend_public_dir: PathBuf,
}

/// Construye el `Router` completo: la puerta `/<InstanceId>/mcp*`, el authorization server
/// OAuth 2.1 local multi-instancia (discovery, `/login`, `/authorize`, `/consent`), el
/// relay/registro de agentes entrantes (`/agent-connect`, antes `worker/`, specs/049 T03-T06)
/// junto con sus endpoints admin/internos, y el estático del frontend como última prioridad.
/// specs/061 retiró el puente de administración de Keycloak (T007/T007a) que vivía aquí — era
/// código muerto desde specs/048, que ya no lo necesita para nada.
pub fn build_app(config: AppConfig, http: reqwest::Client) -> Router {
    let internal_gateway_secret = config.internal_gateway_secret;

    let sessions = Arc::new(agent_channel::SessionManager::new(http));
    let oauth_state = OauthRouteState::new(
        config.oauth_factory,
        sessions.clone(),
        config.control_plane_base_url.clone(),
        config.public_base_url,
    );
    let mcp_route_state = McpRouteState {
        sessions: sessions.clone(),
        control_plane_base_url: config.control_plane_base_url.clone(),
        oauth: oauth_state.clone(),
    };
    let tools_state = Arc::new(tools::AppState {
        sessions,
        control_plane_base_url: config.control_plane_base_url,
    });

    // specs/049 (T03-T06): registro de agentes entrantes + relay HTTP↔WS, antes `worker/`. Un
    // único `ConnectionRegistry`/`RelayService` para todo el proceso, compartido por el router WS
    // (`/agent-connect`) y por `admin_route` (que solo LEE del registro, nunca escribe).
    let registry = ConnectionRegistry::new();
    let relay = RelayService::new(registry.clone());
    // specs/049 (T08 fix): the HTTP side of the relay (`/{instance_id}/session-init`,
    // `/{instance_id}/api/*`) that `agent-channel`/the browser's `secureChannel.ts` actually
    // call — see `relay_http_route`'s module doc for why this was missing and what it bridges.
    let relay_http_state = relay.clone();
    let admin_state = AdminRouteState {
        registry,
        admin_secret: config.admin_secret,
        internal_gateway_secret,
    };

    // Único `.fallback(...)` del proceso — ver el comentario de módulo de `oauth_route` y la nota
    // original de `main.rs`: axum rechaza fusionar dos routers que ya tengan fallback propio, así
    // que este se construye y resuelve (`.with_state`) por separado ANTES de fusionarlo con los
    // demás, que ya son `Router<()>`. `static_route::combined_fallback` es ahora el único
    // fallback real: delega en `oauth_route::fallback` primero y solo sirve estático/SPA cuando
    // ese devuelve 404 llano (ver el doc de módulo de `static_route` para el porqué de ese
    // orden).
    let fallback_router = Router::new()
        .fallback(static_route::combined_fallback)
        .with_state(StaticFallbackState {
            oauth: oauth_state.clone(),
            public_dir: Arc::new(config.frontend_public_dir),
        });

    Router::new()
        .merge(mcp_route::router(mcp_route_state, tools_state))
        .merge(oauth_route::router(oauth_state))
        .merge(admin_route::router(admin_state))
        .merge(control_plane_relay::router(relay))
        .merge(relay_http_route::router(relay_http_state))
        .merge(fallback_router)
}
