//! specs/048-local-oauth21-mcp-activation (T03b-routes): puerta de entrada `/<InstanceId>/mcp*`,
//! en orden — reemplaza por completo el gate de Keycloak de specs/037 (T013/T018/T021/T024):
//! 1. ¿Esa instancia tiene MCP activado? (`GET /api/mcp/status` en el agente) — si no, 503
//!    "MCP no disponible" (nunca 404/500 genérico), sin exigir ningún token todavía. SIN CAMBIOS
//!    respecto a specs/037 — no tiene nada que ver con OAuth.
//! 2. ¿Token de acceso opaco válido, emitido por el authorization server OAuth 2.1 LOCAL de esta
//!    instancia (`oauth_route`, respaldado por `oauth-local-storage`)? Se comprueba con
//!    `AuthorizationServer::introspect` contra el `Storage` SQLite propio de `mcp-gateway` — sin
//!    llamada de red a ningún sitio (ni a Keycloak, que ya no interviene en absoluto, ni al
//!    agente). Se exige además que el token nombre el `resource` exacto de esta instancia
//!    (`.../{instance_id}/mcp`) y lleve el scope `REQUIRED_SCOPE`.
//! 3. ~~¿Ese `sub` tiene vínculo con algún Member?~~ — ESTE PASO YA NO EXISTE COMO LLAMADA
//!    APARTE: la identidad del Member (`username`/`role`/token de sesión del agente) quedó fijada
//!    dentro del propio token OAuth cuando `oauth_route::login_submit` la resolvió una única vez,
//!    durante `/login` (`POST /api/members/verify-credentials` + `POST /api/auth/login`) — este
//!    gate solo necesita leerla de vuelta (`IssuedToken::subject`, vía
//!    `oauth_session::decode_identity`), nunca volver a preguntarle nada al agente por request.
//! 4. Delega en el transporte real de herramientas MCP (`rmcp` `StreamableHttpService`) —
//!    `InstanceIdExt`/`AuthSubExt`/`SessionTokenExt` (insertadas como extensiones de la petición
//!    tras pasar los pasos 1-3) son cómo cada herramienta en `tools.rs` sabe con qué instancia
//!    hablar, quién llama, y qué token de sesión del agente adjuntar a cada llamada de negocio.

use std::sync::Arc;

use agent_channel::SessionManager;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Json, Response};
use axum::Router;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::tower::StreamableHttpService;
use rmcp::transport::streamable_http_server::StreamableHttpServerConfig;
use serde_json::json;

use crate::oauth_route::OauthRouteState;
use crate::oauth_session;
use crate::tools::{AppState as ToolsState, GastosTools};

/// Scope exacto exigido tanto por `oauth_route` (DCR, `ServerConfig::scopes_supported`,
/// documento RFC 9728) como por este gate — una sola constante, no duplicada (ver T03b-routes).
pub(crate) const REQUIRED_SCOPE: &str = "mcp:gastos_familiares";

/// `InstanceId` de la URL ya validada — insertada en las extensiones de la petición tras pasar
/// el gate, leída por cada herramienta de `tools.rs` vía
/// `rmcp::handler::server::tool::Extension<http::request::Parts>`.
#[derive(Clone)]
pub struct InstanceIdExt(pub String);

/// Identidad local (username del Member, ya NO un `sub` de Keycloak — specs/048 retira Keycloak
/// de este flujo por completo) del Member autenticado en la sesión MCP actual.
#[derive(Clone)]
pub struct AuthSubExt(pub String);

/// Token de sesión local (`agent::auth::session::SessionSigner`) ya minteado para el Member
/// autenticado — ver el comentario de módulo, paso 3. Leído por `tools::call` para satisfacer
/// `require_session` en cada llamada de negocio.
#[derive(Clone)]
pub struct SessionTokenExt(pub String);

#[derive(Clone)]
pub struct McpRouteState {
    pub sessions: Arc<SessionManager>,
    pub control_plane_base_url: String,
    pub oauth: OauthRouteState,
}

/// Construye el router de `/<InstanceId>/mcp*`: una única `StreamableHttpService` (sin estado por
/// instancia — cada llamada de herramienta resuelve su propia instancia vía `InstanceIdExt`)
/// detrás del middleware de `gate` que hace los pasos del comentario de módulo antes de dejarla
/// pasar.
pub fn router(state: McpRouteState, tools_state: Arc<ToolsState>) -> Router {
    let mcp_service = StreamableHttpService::new(
        move || Ok(GastosTools::new(tools_state.clone())),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );

    Router::new()
        .route_service("/{instance_id}/mcp", mcp_service.clone())
        .route_service("/{instance_id}/mcp/{*rest}", mcp_service)
        .layer(middleware::from_fn_with_state(state, gate))
}

/// Extrae `InstanceId` de `/<InstanceId>/mcp...` directamente del path crudo de la petición, sin
/// depender del extractor `Path` de axum dentro de un middleware.
fn extract_instance_id(path: &str) -> Option<&str> {
    let rest = path.strip_prefix('/')?;
    let (instance_id, tail) = rest.split_once('/')?;
    if tail == "mcp" || tail.starts_with("mcp/") {
        Some(instance_id)
    } else {
        None
    }
}

async fn gate(
    State(state): State<McpRouteState>,
    mut request: Request<Body>,
    next: Next,
) -> Response {
    let Some(instance_id) = extract_instance_id(request.uri().path()) else {
        return (StatusCode::NOT_FOUND, "").into_response();
    };
    let instance_id = instance_id.to_string();

    if !mcp_enabled_for_instance(&state, &instance_id).await {
        return unavailable_response("MCP no disponible");
    }

    let instance_oauth = match crate::oauth_route::get_or_create(&state.oauth, &instance_id) {
        Ok(instance) => instance,
        Err(error) => {
            tracing::error!(
                instance_id,
                %error,
                "no se pudo inicializar el authorization server OAuth local de esta instancia"
            );
            return unavailable_response(
                "MCP no disponible (el mcp-gateway no pudo inicializar su authorization server \
                 OAuth local)",
            );
        }
    };

    let Some(token) = extract_bearer(request.headers()) else {
        return unauthorized_response(&state, &instance_id);
    };
    let issued = match instance_oauth.server.introspect(&token).await {
        Ok(Some(issued)) => issued,
        Ok(None) => return unauthorized_response(&state, &instance_id),
        Err(error) => {
            tracing::error!(
                instance_id,
                %error,
                "fallo del almacenamiento local validando un token OAuth"
            );
            return unauthorized_response(&state, &instance_id);
        }
    };

    let resource_ok = issued
        .resource
        .iter()
        .any(|resource| resource == &instance_oauth.resource);
    let scope_ok = issued.scope.contains(REQUIRED_SCOPE);
    if !resource_ok || !scope_ok {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": format!(
                    "El token no autoriza el resource/scope requeridos ({REQUIRED_SCOPE})"
                ),
            })),
        )
            .into_response();
    }

    let Some(identity) = issued
        .subject
        .as_deref()
        .and_then(oauth_session::decode_identity)
    else {
        // No debería ocurrir nunca con un token que este mismo AS emitió (la identidad se fija en
        // `/token` desde la sesión de `/login`, ver `oauth_route::login_submit`) — tratado igual
        // de fail-closed que el resto de este gate.
        tracing::error!(
            instance_id,
            "token OAuth válido pero sin identidad embebida en su subject"
        );
        return unauthorized_response(&state, &instance_id);
    };

    request.extensions_mut().insert(InstanceIdExt(instance_id));
    request
        .extensions_mut()
        .insert(AuthSubExt(identity.username));
    request
        .extensions_mut()
        .insert(SessionTokenExt(identity.agent_session_token));
    next.run(request).await
}

/// Sesión de un solo uso: esto es una comprobación de estado, no una sesión MCP real — no tiene
/// sentido cachearla en `SessionManager` más allá de esta llamada.
async fn mcp_enabled_for_instance(state: &McpRouteState, instance_id: &str) -> bool {
    let mcp_session_id = uuid::Uuid::new_v4().to_string();
    let status = state
        .sessions
        .send(
            &mcp_session_id,
            &state.control_plane_base_url,
            instance_id,
            "GET",
            "/api/mcp/status",
            None,
        )
        .await;
    state.sessions.discard(&mcp_session_id).await;

    // Cualquier fallo (instancia desconectada, timeout, respuesta inesperada) se trata igual que
    // "no activado" — no hay forma de distinguir con seguridad "activado pero no se pudo
    // consultar" de "no activado", y FR-002 exige un mensaje claro en ambos casos, nunca un
    // 404/500 que sugiera un fallo interno del propio `mcp-gateway`.
    status
        .ok()
        .flatten()
        .and_then(|body| body.get("enabled").and_then(|v| v.as_bool()))
        .unwrap_or(false)
}

fn unavailable_response(message: &str) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({ "error": message })),
    )
        .into_response()
}

/// Igual que antes (bug real encontrado validando T024 en vivo con `claude mcp add`): sin la
/// cabecera `WWW-Authenticate: Bearer resource_metadata="..."` (RFC 9728), un cliente MCP
/// estándar no tiene forma de descubrir dónde está el PRM y por tanto nunca puede iniciar el
/// flujo OAuth — ahora el PRM es el propio de esta instancia
/// (`/{instance_id}/.well-known/oauth-protected-resource`, servido por `oauth_route`), no el PRM
/// único del gateway que servía `mcp_auth` (retirado).
fn unauthorized_response(state: &McpRouteState, instance_id: &str) -> Response {
    let mut resp = (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "Se requiere un token de acceso válido" })),
    )
        .into_response();
    // RFC 9728 §3.1 — mismo criterio que `oauth_route::router` (el well-known se inserta entre
    // el host y el resto del identificador del `resource`, nunca se le añade detrás).
    let prm_url = format!(
        "{}/.well-known/oauth-protected-resource/{instance_id}/mcp",
        state.oauth.public_base_url.trim_end_matches('/')
    );
    if let Ok(hv) =
        axum::http::HeaderValue::from_str(&format!("Bearer resource_metadata=\"{prm_url}\""))
    {
        resp.headers_mut()
            .insert(axum::http::header::WWW_AUTHENTICATE, hv);
    }
    resp
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let raw = headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let (scheme, rest) = raw.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("Bearer") {
        return None;
    }
    let token = rest.trim();
    (!token.is_empty()).then(|| token.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oauth_as::{
        AuthorizationServerMetadata, Client, ClientAuth, ClientId, IssuedToken, Storage,
    };
    use oauth_local_storage::SqliteStorageFactory;
    use std::time::{Duration, SystemTime};

    #[test]
    fn extract_instance_id_reconoce_mcp_desnudo_y_con_subruta() {
        assert_eq!(extract_instance_id("/7K4M-P9Q2/mcp"), Some("7K4M-P9Q2"));
        assert_eq!(
            extract_instance_id("/7K4M-P9Q2/mcp/sub/path"),
            Some("7K4M-P9Q2")
        );
    }

    #[test]
    fn extract_instance_id_rechaza_rutas_que_no_son_mcp() {
        assert_eq!(extract_instance_id("/7K4M-P9Q2/mcplink"), None);
        assert_eq!(extract_instance_id("/7K4M-P9Q2/other"), None);
        assert_eq!(extract_instance_id("/mcp"), None);
    }

    /// Réplica mínima, en axum, del control plane real — solo lo que `mcp_enabled_for_instance`
    /// necesita (`GET /api/mcp/status`); el resto de rutas del protocolo de sesión (handshake
    /// X25519+HKDF) es el mismo que ya validó specs/037.
    mod fake_control_plane {
        use axum::extract::{Path, State};
        use axum::http::HeaderMap;
        use axum::response::Json;
        use chacha20poly1305::aead::{Aead, KeyInit};
        use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
        use hkdf::Hkdf;
        use rand_core::{OsRng, RngCore};
        use serde::{Deserialize, Serialize};
        use sha2::Sha256;
        use std::collections::HashMap;
        use std::sync::{Arc, Mutex};
        use x25519_dalek::{EphemeralSecret, PublicKey};

        const HKDF_INFO: &[u8] = b"gastos-familiares/session-key/v1";

        #[derive(Clone, Default)]
        pub struct FakeState {
            sessions: Arc<Mutex<HashMap<String, [u8; 32]>>>,
            pub mcp_enabled: bool,
        }

        #[derive(Deserialize)]
        pub(super) struct SessionInitRequest {
            session_id: String,
            browser_ephemeral_pubkey: String,
        }

        #[derive(Serialize)]
        pub(super) struct SessionInitResponse {
            agent_ephemeral_pubkey: String,
        }

        pub async fn session_init(
            State(state): State<FakeState>,
            Path(_instance_id): Path<String>,
            Json(body): Json<SessionInitRequest>,
        ) -> Json<SessionInitResponse> {
            let browser_pub_bytes: [u8; 32] = hex::decode(&body.browser_ephemeral_pubkey)
                .unwrap()
                .try_into()
                .unwrap();
            let browser_pub = PublicKey::from(browser_pub_bytes);

            let secret = EphemeralSecret::random_from_rng(OsRng);
            let public = PublicKey::from(&secret);
            let shared = secret.diffie_hellman(&browser_pub);
            let hk = Hkdf::<Sha256>::new(None, shared.as_bytes());
            let mut session_key = [0u8; 32];
            hk.expand(HKDF_INFO, &mut session_key).unwrap();

            state
                .sessions
                .lock()
                .unwrap()
                .insert(body.session_id, session_key);

            Json(SessionInitResponse {
                agent_ephemeral_pubkey: hex::encode(public.as_bytes()),
            })
        }

        pub async fn gateway_request(
            State(state): State<FakeState>,
            Path((_instance_id, _path)): Path<(String, String)>,
            headers: HeaderMap,
            body: String,
        ) -> String {
            let session_id = headers
                .get("x-session-id")
                .and_then(|v| v.to_str().ok())
                .unwrap()
                .to_string();
            let session_key = *state.sessions.lock().unwrap().get(&session_id).unwrap();

            let encrypted =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body).unwrap();
            let (nonce_bytes, ciphertext) = encrypted.split_at(12);
            let key = Key::from_slice(&session_key);
            let cipher = ChaCha20Poly1305::new(key);
            let _plaintext = cipher
                .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
                .unwrap();

            let response_body = serde_json::json!({ "enabled": state.mcp_enabled });
            let response_plaintext = serde_json::to_vec(&response_body).unwrap();
            let mut nonce_bytes = [0u8; 12];
            OsRng.fill_bytes(&mut nonce_bytes);
            let response_ciphertext = cipher
                .encrypt(
                    Nonce::from_slice(&nonce_bytes),
                    response_plaintext.as_slice(),
                )
                .unwrap();
            let mut out = nonce_bytes.to_vec();
            out.extend_from_slice(&response_ciphertext);
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, out)
        }

        pub fn router(mcp_enabled: bool) -> axum::Router {
            let state = FakeState {
                mcp_enabled,
                ..Default::default()
            };
            axum::Router::new()
                .route(
                    "/{instance_id}/session-init",
                    axum::routing::post(session_init),
                )
                .route(
                    "/{instance_id}/{*path}",
                    axum::routing::post(gateway_request),
                )
                .with_state(state)
        }
    }

    async fn spawn_fake_control_plane(mcp_enabled: bool) -> String {
        let app = fake_control_plane::router(mcp_enabled);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        format!("http://{addr}")
    }

    fn empty_tools_state() -> Arc<ToolsState> {
        Arc::new(ToolsState {
            sessions: Arc::new(SessionManager::new(reqwest::Client::new())),
            control_plane_base_url: "http://unused.invalid".to_string(),
        })
    }

    fn test_oauth_state() -> OauthRouteState {
        OauthRouteState::new(
            Arc::new(SqliteStorageFactory::open_in_memory().unwrap()),
            Arc::new(SessionManager::new(reqwest::Client::new())),
            "http://unused.invalid".to_string(),
            "http://127.0.0.1:9999".to_string(),
        )
    }

    async fn app_with(mcp_enabled: bool, oauth: OauthRouteState) -> Router {
        let base_url = spawn_fake_control_plane(mcp_enabled).await;
        let state = McpRouteState {
            sessions: Arc::new(SessionManager::new(reqwest::Client::new())),
            control_plane_base_url: base_url,
            oauth,
        };
        router(state, empty_tools_state())
    }

    async fn get(app: Router, uri: &str, bearer: Option<&str>) -> Response {
        use tower::ServiceExt;
        let mut req = Request::builder().uri(uri).method("GET");
        if let Some(token) = bearer {
            req = req.header(axum::http::header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let req = req.body(Body::empty()).unwrap();
        app.oneshot(req).await.unwrap()
    }

    /// Emite directamente (sin pasar por `/authorize`+`/token` HTTP) un token válido para la
    /// instancia `instance_id`, insertándolo en el mismo `Storage` que `gate()` introspecciona —
    /// suficiente para probar el gate en aislamiento; el viaje HTTP completo
    /// (discovery→authorize→login→consent→token) se cubre en
    /// `tests/oauth_security_flow.rs`.
    async fn issue_test_token(
        oauth: &OauthRouteState,
        instance_id: &str,
        scope: &str,
        resource_matches: bool,
        identity: Option<&str>,
    ) -> String {
        let instance = crate::oauth_route::get_or_create(oauth, instance_id).unwrap();
        let client_id = ClientId::new("test-client".to_string());
        instance
            .server
            .store()
            .put_client(Client {
                client_id: client_id.clone(),
                auth: ClientAuth::Public,
                grant_types: vec![oauth_as::GrantType::AuthorizationCode],
                redirect_uris: vec!["https://client.example/callback".to_string()],
                allowed_scopes: oauth_as::ScopeSet::parse(REQUIRED_SCOPE).unwrap(),
                default_scopes: oauth_as::ScopeSet::parse(REQUIRED_SCOPE).unwrap(),
                name: None,
                registration: None,
            })
            .await
            .unwrap();
        let access_token = format!("test-token-{}", uuid::Uuid::new_v4());
        let resource = if resource_matches {
            vec![instance.resource.clone()]
        } else {
            vec!["https://otra.example/mcp".to_string()]
        };
        let mut issued = IssuedToken::new(
            access_token.clone(),
            client_id,
            identity.map(|s| s.to_string()),
            oauth_as::ScopeSet::parse(scope).unwrap(),
            SystemTime::now(),
            SystemTime::now() + Duration::from_secs(300),
        );
        issued.resource = resource;
        issued.grant_established_at = SystemTime::now();
        let outcome = instance.server.store().put_token(issued).await.unwrap();
        assert_eq!(outcome, oauth_as::WriteOutcome::Applied);
        access_token
    }

    fn test_identity_subject() -> String {
        oauth_session::encode_subject(&oauth_session::Identity {
            username: "ana".to_string(),
            role: "Admin".to_string(),
            agent_session_token: "token-de-sesion-del-agente".to_string(),
        })
        .unwrap()
    }

    #[tokio::test]
    async fn instancia_con_mcp_desactivado_devuelve_503_no_disponible_sin_mirar_el_token() {
        let app = app_with(false, test_oauth_state()).await;
        let response = get(app, "/7K4M-P9Q2/mcp", None).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn mcp_activado_sin_token_devuelve_401_con_www_authenticate() {
        let app = app_with(true, test_oauth_state()).await;
        let response = get(app, "/7K4M-P9Q2/mcp", None).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let challenge = response
            .headers()
            .get(axum::http::header::WWW_AUTHENTICATE)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(challenge.contains("oauth-protected-resource"));
    }

    #[tokio::test]
    async fn mcp_activado_con_token_desconocido_devuelve_401() {
        let app = app_with(true, test_oauth_state()).await;
        let response = get(app, "/7K4M-P9Q2/mcp", Some("no-es-un-token-real")).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn mcp_activado_con_scope_insuficiente_devuelve_403() {
        let oauth = test_oauth_state();
        let token = issue_test_token(
            &oauth,
            "7K4M-P9Q2",
            "otro:scope",
            true,
            Some(&test_identity_subject()),
        )
        .await;
        let app = app_with(true, oauth).await;
        let response = get(app, "/7K4M-P9Q2/mcp", Some(&token)).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn mcp_activado_con_resource_de_otra_instancia_devuelve_403() {
        let oauth = test_oauth_state();
        let token = issue_test_token(
            &oauth,
            "7K4M-P9Q2",
            REQUIRED_SCOPE,
            false,
            Some(&test_identity_subject()),
        )
        .await;
        let app = app_with(true, oauth).await;
        let response = get(app, "/7K4M-P9Q2/mcp", Some(&token)).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn flujo_completo_token_valido_llega_al_servicio_mcp_real() {
        let oauth = test_oauth_state();
        let token = issue_test_token(
            &oauth,
            "7K4M-P9Q2",
            REQUIRED_SCOPE,
            true,
            Some(&test_identity_subject()),
        )
        .await;
        let app = app_with(true, oauth).await;
        let response = get(app, "/7K4M-P9Q2/mcp", Some(&token)).await;
        // Pasó el gate de verdad y llegó al servicio MCP real — `StreamableHttpService` responde
        // según el protocolo streamable HTTP de `rmcp` (405 a un GET sin sesión previa es la
        // respuesta correcta del propio `rmcp`, no un error nuestro) — lo único que importa aquí
        // es que NO sea 503/401/403 (el gate dejó pasar la petición).
        assert!(![
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::UNAUTHORIZED,
            StatusCode::FORBIDDEN,
        ]
        .contains(&response.status()));
    }

    #[tokio::test]
    async fn token_sin_identidad_embebida_devuelve_401() {
        let oauth = test_oauth_state();
        // `identity: None` — no debería poder ocurrir con esta implementación real de
        // `login_submit` (siempre fija `subject`), pero el gate debe tratarlo igual de
        // fail-closed que cualquier otro token inválido, nunca un panic ni un 200 sin identidad.
        let token = issue_test_token(&oauth, "7K4M-P9Q2", REQUIRED_SCOPE, true, None).await;
        let app = app_with(true, oauth).await;
        let response = get(app, "/7K4M-P9Q2/mcp", Some(&token)).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn instancia_sin_agente_conectado_tambien_se_trata_como_no_disponible() {
        let state = McpRouteState {
            sessions: Arc::new(SessionManager::new(reqwest::Client::new())),
            control_plane_base_url: "http://127.0.0.1:1".to_string(),
            oauth: test_oauth_state(),
        };
        let app = router(state, empty_tools_state());
        let response = get(app, "/7K4M-P9Q2/mcp", None).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    /// `AuthorizationServerMetadata`/`Client`/`ClientAuth`/`ClientId`/`IssuedToken` solo se
    /// importan arriba para los tests — este test documenta por qué (y de paso comprueba que el
    /// documento de discovery de verdad publica el scope requerido, sin un segundo test de
    /// extremo a extremo para algo tan barato de comprobar aquí).
    #[tokio::test]
    async fn el_authorization_server_local_publica_el_scope_requerido() {
        let oauth = test_oauth_state();
        let instance = crate::oauth_route::get_or_create(&oauth, "7K4M-P9Q2").unwrap();
        let metadata: AuthorizationServerMetadata = instance.server.metadata();
        assert_eq!(
            metadata.scopes_supported,
            Some(vec![REQUIRED_SCOPE.to_string()])
        );
    }
}
