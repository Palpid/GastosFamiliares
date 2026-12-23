//! specs/037-agent-mcp-server / specs/048-local-oauth21-mcp-activation / specs/049-rust-control-
//! plane-fusion: binario `mcp-gateway` — lee el entorno, construye [`mcp_server::AppConfig`] y
//! arranca el `Router` que `mcp_server::build_app` compone (ver `src/lib.rs` para el porqué de
//! la separación binario/biblioteca: permite que `tests/oauth_security_flow.rs` construya el
//! mismo `Router` contra un control plane de prueba). Desde specs/049 (T05-T06) este único
//! proceso también sirve `/agent-connect` (registro/relay de agentes, antes `worker/`), sus
//! endpoints admin/internos (`/admin/agents`, `/internal/agents/:instance_id/public-key`) y el
//! frontend estático — el nombre de paquete/binario sigue siendo `mcp-gateway`/`mcp-server` por
//! ahora (renombrar a `control-plane` queda diferido a T07, ver el doc ODD).

use std::net::SocketAddr;
use std::sync::Arc;

use mcp_server::AppConfig;
use oauth_local_storage::SqliteStorageFactory;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let http = reqwest::Client::new();

    // specs/017: mismo control plane al que habla `agent-channel` (`POST /<InstanceId>/session-init`)
    // — aquí además se consulta `GET /internal/agents/:instanceId/public-key` (T007a).
    let control_plane_base_url = std::env::var("CONTROL_PLANE_BASE_URL")
        .unwrap_or_else(|_| "http://localhost:8787".to_string());
    // specs/037-agent-mcp-server (T007a) + specs/049 (T06, ver el doc de
    // `mcp_server::AppConfig::internal_gateway_secret`): protege el Bearer ENTRANTE que verifica
    // `admin_route::public_key` en este mismo proceso — nunca expuesto fuera de la red interna
    // del VPS/Docker (T002). specs/061 retiró su otro uso (Bearer saliente del puente de
    // administración de Keycloak, código muerto desde specs/048).
    let internal_gateway_secret = std::env::var("INTERNAL_GATEWAY_SECRET").unwrap_or_default();
    if internal_gateway_secret.is_empty() {
        tracing::warn!(
            "INTERNAL_GATEWAY_SECRET no está configurado — se rechazarán todas las consultas \
             entrantes a /internal/agents/:instance_id/public-key (401)"
        );
    }

    // specs/049-rust-control-plane-fusion (T06): protege `GET|POST /admin/agents`
    // (antes `ADMIN_SECRET` en `worker/src/server/index.ts`, FR-019). Mismo criterio de
    // fail-closed que `INTERNAL_GATEWAY_SECRET`: vacío rechaza cualquier Bearer.
    let admin_secret = std::env::var("ADMIN_SECRET").unwrap_or_default();
    if admin_secret.is_empty() {
        tracing::warn!(
            "ADMIN_SECRET no está configurado — /admin/agents rechazará cualquier petición (401)"
        );
    }

    // specs/048-local-oauth21-mcp-activation (T03b-routes): base pública de ESTE `mcp-gateway`
    // (issuer/resource de cada instancia es `{MCP_SERVER_PUBLIC_URL}/{instance_id}[...]`) — mismo
    // nombre de variable que ya usaba el bootstrap Keycloak retirado, para no introducir una
    // variable de entorno nueva donde una ya existente sirve exactamente para lo mismo ("URL
    // pública bajo la que este proceso se expone").
    let public_base_url = std::env::var("MCP_SERVER_PUBLIC_URL")
        .unwrap_or_else(|_| "http://localhost:8090".to_string());
    // Mismo patrón que `MCP_DCR_DIR` (que usaba `mcp_auth::dcr::DcrPersistence`, retirado junto
    // con el resto del bootstrap Keycloak de `/mcp`): el fichero SQLite propio de este proceso
    // para clientes/códigos/tokens OAuth, particionado por `instance_id` (ver
    // `oauth-local-storage`).
    let oauth_data_dir = std::env::var("MCP_OAUTH_DATA_DIR").unwrap_or_else(|_| ".".to_string());
    let oauth_db_path =
        std::path::Path::new(&oauth_data_dir).join(oauth_local_storage::DEFAULT_FILE_NAME);
    let oauth_factory = Arc::new(SqliteStorageFactory::open(&oauth_db_path).map_err(|error| {
        anyhow::anyhow!(
            "no se pudo abrir/crear la base de datos OAuth local en {}: {error}",
            oauth_db_path.display()
        )
    })?);

    // specs/049-rust-control-plane-fusion (T05): directorio con el frontend ya construido
    // (equivalente de `PUBLIC_DIR` en `worker/src/server/static.ts`), servido como última
    // prioridad por `static_route::combined_fallback`.
    let frontend_public_dir = mcp_server::static_route::public_dir_from_env();

    let app = mcp_server::build_app(
        AppConfig {
            control_plane_base_url,
            internal_gateway_secret,
            admin_secret,
            public_base_url,
            oauth_factory,
            frontend_public_dir,
        },
        http,
    );

    let addr: SocketAddr = std::env::var("MCP_GATEWAY_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:8090".to_string())
        .parse()?;
    tracing::info!("mcp-gateway escuchando en {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
