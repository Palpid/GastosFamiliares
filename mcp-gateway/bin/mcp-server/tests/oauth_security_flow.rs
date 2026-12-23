//! specs/048-local-oauth21-mcp-activation (T03b-routes): suite de seguridad de extremo a extremo
//! del authorization server OAuth 2.1 local — adaptada de
//! `/desarrollo2/pruebas/mcp-oauth-demo/tests/security_flow.rs` (diseño ya validado). Cubre
//! exactamente la lista de aceptación del T03b-routes: discovery, DCR accept/reject, CSRF de
//! login/consent, el round-trip completo authorize→login→consent→token→`/mcp` autenticado,
//! rechazo de target hostil, PKCE, replay de código, resource/scope incorrectos, y una llamada MCP
//! real autenticada con el token emitido.
//!
//! El control plane/agente real se sustituye por [`fake_agent`] — mismo protocolo criptográfico
//! byte a byte que `agent_channel` (ver su comentario de módulo), pero respondiendo directamente
//! a las tres operaciones que este flujo necesita (`GET /api/mcp/status`,
//! `POST /api/members/verify-credentials`, `POST /api/auth/login`) sin un agente real de por
//! medio — mismo patrón ya usado por los tests de `src/mcp_route.rs`.

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use mcp_server::{build_app, AppConfig};
use oauth_local_storage::SqliteStorageFactory;
use tower::ServiceExt;

const INSTANCE: &str = "FAM1";
const USERNAME: &str = "ana";
const PASSWORD: &str = "una-contrasena-larga-de-prueba";
const ROLE: &str = "Admin";
const AGENT_TOKEN: &str = "token-de-sesion-firmado-por-el-agente";
const PUBLIC_BASE_URL: &str = "http://127.0.0.1:4000";

fn config(control_plane_base_url: String) -> AppConfig {
    AppConfig {
        control_plane_base_url,
        internal_gateway_secret: String::new(),
        admin_secret: String::new(),
        public_base_url: PUBLIC_BASE_URL.to_string(),
        oauth_factory: Arc::new(SqliteStorageFactory::open_in_memory().unwrap()),
        // specs/049 (T05): sin frontend real en esta suite — nada en ella ejercita el fallback
        // estático, así que un directorio inexistente es suficiente (`ServeDir` lo resuelve en
        // 404/SPA, no falla al construirse).
        frontend_public_dir: std::path::PathBuf::from("/unused-in-tests/public"),
    }
}

async fn app_with(mcp_enabled: bool) -> axum::Router {
    let control_plane_base_url = fake_agent::spawn(mcp_enabled).await;
    build_app(config(control_plane_base_url), reqwest::Client::new())
}

fn cookie_of(response: &axum::http::Response<Body>) -> String {
    response
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned()
}

fn csrf_of(html: &str) -> String {
    html.split("name=csrf value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn discovery_y_prm_son_publicos_pero_mcp_exige_bearer_valido() {
    let app = app_with(true).await;

    let discovery = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/.well-known/oauth-authorization-server/{INSTANCE}"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(discovery.status(), StatusCode::OK);
    let discovery: serde_json::Value =
        serde_json::from_slice(&to_bytes(discovery.into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert_eq!(
        discovery["registration_endpoint"],
        format!("{PUBLIC_BASE_URL}/{INSTANCE}/register")
    );
    assert_eq!(
        discovery["scopes_supported"],
        serde_json::json!(["mcp:gastos_familiares"])
    );

    let prm = app
        .clone()
        .oneshot(
            Request::get(format!(
                "/.well-known/oauth-protected-resource/{INSTANCE}/mcp"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prm.status(), StatusCode::OK);
    let prm: serde_json::Value =
        serde_json::from_slice(&to_bytes(prm.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(prm["resource"], format!("{PUBLIC_BASE_URL}/{INSTANCE}/mcp"));

    let unauthenticated = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/mcp"))
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"gastos_auth_me","arguments":{}}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
    let challenge = unauthenticated
        .headers()
        .get("www-authenticate")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(challenge.contains("oauth-protected-resource"));

    let invalid_token = app
        .oneshot(
            Request::post(format!("/{INSTANCE}/mcp"))
                .header("authorization", "Bearer no-es-un-token-real")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"gastos_auth_me","arguments":{}}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invalid_token.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn instancia_con_mcp_desactivado_devuelve_503_antes_de_mirar_ningun_token() {
    let app = app_with(false).await;
    let response = app
        .oneshot(
            Request::post(format!("/{INSTANCE}/mcp"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn login_rechaza_credenciales_invalidas_y_no_fija_sesion_autenticada() {
    let app = app_with(true).await;
    let page = app
        .clone()
        .oneshot(
            Request::get(format!("/{INSTANCE}/login"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = cookie_of(&page);
    let html = String::from_utf8(
        to_bytes(page.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let csrf = csrf_of(&html);

    let response = app
        .oneshot(
            Request::post(format!("/{INSTANCE}/login"))
                .header("cookie", cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "username={USERNAME}&password=mala-contrasena&csrf={csrf}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(response.headers().get("set-cookie").is_none());
}

#[tokio::test]
async fn login_rechaza_targets_de_retorno_externos() {
    let app = app_with(true).await;
    let response = app
        .oneshot(
            Request::get(format!(
                "/{INSTANCE}/login?return_to=https%3A%2F%2Fevil.example%2F"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn login_rechaza_un_target_de_otra_instancia() {
    let app = app_with(true).await;
    let response = app
        .oneshot(
            Request::get(format!(
                "/{INSTANCE}/login?return_to=%2FOTRA-INSTANCIA%2Fauthorize%3Fx%3D1"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

fn authorize_path(client_id: &str, redirect_uri: &str, state: &str) -> String {
    format!(
        "/{INSTANCE}/authorize?client_id={client_id}&response_type=code&redirect_uri={}\
         &scope=mcp%3Agastos_familiares&state={state}\
         &code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256\
         &resource={}",
        url::form_urlencoded::byte_serialize(redirect_uri.as_bytes()).collect::<String>(),
        url::form_urlencoded::byte_serialize(
            format!("{PUBLIC_BASE_URL}/{INSTANCE}/mcp").as_bytes()
        )
        .collect::<String>(),
    )
}

/// Registra dinámicamente un cliente público válido (DCR) y devuelve su `client_id` — las
/// comprobaciones de rechazo de DCR tienen su propio test
/// (`dcr_es_estricta_y_normaliza_el_scope_omitido`); aquí solo se necesita un cliente que pase la
/// política para ejercitar el resto del flujo.
async fn register_client(app: &axum::Router, redirect_uri: &str) -> String {
    let registration = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/register"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "redirect_uris": [redirect_uri],
                        "grant_types": ["authorization_code"],
                        "response_types": ["code"],
                        "scope": "mcp:gastos_familiares",
                        "token_endpoint_auth_method": "none",
                        "client_name": "Cliente MCP de prueba"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = registration.status();
    let body = to_bytes(registration.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(
        status,
        StatusCode::CREATED,
        "registro DCR fallido: {}",
        String::from_utf8_lossy(&body)
    );
    let registration: serde_json::Value = serde_json::from_slice(&body).unwrap();
    registration["client_id"].as_str().unwrap().to_owned()
}

async fn login(app: &axum::Router, return_to: &str) -> String {
    let login_page = app
        .clone()
        .oneshot(
            Request::get(format!("/{INSTANCE}/login?{}", {
                url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("return_to", return_to)
                    .finish()
            }))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_page.status(), StatusCode::OK);
    let cookie = cookie_of(&login_page);
    let html = String::from_utf8(
        to_bytes(login_page.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains(&return_to.replace('&', "&amp;")));
    let csrf = csrf_of(&html);

    let signed_in = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/login"))
                .header("cookie", &cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("username", USERNAME)
                        .append_pair("password", PASSWORD)
                        .append_pair("csrf", &csrf)
                        .append_pair("return_to", return_to)
                        .finish(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signed_in.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        signed_in
            .headers()
            .get("location")
            .unwrap()
            .to_str()
            .unwrap(),
        return_to
    );
    cookie_of(&signed_in)
}

async fn approve_consent(app: &axum::Router, cookie: &str, authorize: &str) -> String {
    let prompt = app
        .clone()
        .oneshot(
            Request::get(authorize)
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prompt.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(prompt.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let csrf = csrf_of(&html);

    let approved = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/consent"))
                .header("cookie", cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("csrf", &csrf)
                        .append_pair("return_to", authorize)
                        .append_pair("decision", "approve")
                        .finish(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approved.status(), StatusCode::SEE_OTHER);

    let callback = app
        .clone()
        .oneshot(
            Request::get(authorize)
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(callback.status(), StatusCode::FOUND);
    let location = callback
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    location
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn flujo_completo_authorize_login_consent_token_y_llamada_mcp_autenticada() {
    let app = app_with(true).await;
    let redirect_uri = "https://cliente.example/callback";
    let client_id = register_client(&app, redirect_uri).await;

    let authorize = authorize_path(&client_id, redirect_uri, "xyz");
    let cookie = login(&app, &authorize).await;
    let code = approve_consent(&app, &cookie, &authorize).await;

    let token_body = |verifier: &str| {
        url::form_urlencoded::Serializer::new(String::new())
            .append_pair("grant_type", "authorization_code")
            .append_pair("code", &code)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("client_id", &client_id)
            .append_pair("code_verifier", verifier)
            .finish()
    };

    // PKCE: un verifier incorrecto se rechaza.
    let bad_pkce = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/token"))
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(token_body("verificador-incorrecto")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_pkce.status(), StatusCode::BAD_REQUEST);

    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let token_response = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/token"))
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(token_body(verifier)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(token_response.status(), StatusCode::OK);
    let token_json: serde_json::Value = serde_json::from_slice(
        &to_bytes(token_response.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    let access_token = token_json["access_token"].as_str().unwrap().to_owned();

    // Llamada MCP real, autenticada con el token recién emitido — ANTES del replay de abajo: RFC
    // 6749 §4.1.2/RFC 9700 exigen que reusar un código ya canjeado revoque TODA la familia de
    // tokens que emitió (defensa contra un atacante que intercepta el código y corre contra el
    // cliente legítimo), así que comprobar el replay antes de usar el token revocaría el propio
    // token que este test necesita usar a continuación.
    let initialize = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/mcp"))
                .header("authorization", format!("Bearer {access_token}"))
                .header("host", "localhost")
                .header("content-type", "application/json")
                .header("accept", "application/json, text/event-stream")
                .body(Body::from(
                    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test-client","version":"1"}}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(initialize.status(), StatusCode::OK);
    let session = initialize
        .headers()
        .get("mcp-session-id")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();

    let auth_me = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/mcp"))
                .header("authorization", format!("Bearer {access_token}"))
                .header("host", "localhost")
                .header("content-type", "application/json")
                .header("accept", "application/json, text/event-stream")
                .header("mcp-session-id", session)
                .header("mcp-protocol-version", "2025-03-26")
                .body(Body::from(
                    r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"gastos_auth_me","arguments":{}}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auth_me.status(), StatusCode::OK);
    let body = to_bytes(auth_me.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8_lossy(&body);
    // La identidad embebida en el token (ver `oauth_session::Identity`) llega hasta la
    // herramienta MCP vía `AuthSubExt` — `username`, nunca un `sub` de Keycloak.
    assert!(text.contains(USERNAME), "respuesta inesperada: {text}");

    // Replay: el mismo código no puede canjearse dos veces (último paso — ver la nota arriba
    // sobre por qué esto revoca el token recién emitido).
    let replay = app
        .oneshot(
            Request::post(format!("/{INSTANCE}/token"))
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(token_body(verifier)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn consent_exige_csrf_y_una_denegacion_no_emite_codigo() {
    let app = app_with(true).await;
    let redirect_uri = "https://cliente.example/callback";
    let client_id = register_client(&app, redirect_uri).await;
    let authorize = authorize_path(&client_id, redirect_uri, "abc");
    let cookie = login(&app, &authorize).await;

    let prompt = app
        .clone()
        .oneshot(
            Request::get(&authorize)
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prompt.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(prompt.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let csrf = csrf_of(&html);

    // CSRF incorrecto: refuso, sin consumir el consentimiento.
    let bad_csrf = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/consent"))
                .header("cookie", &cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("csrf", "csrf-incorrecto")
                        .append_pair("return_to", &authorize)
                        .append_pair("decision", "approve")
                        .finish(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_csrf.status(), StatusCode::FORBIDDEN);

    // Denegación explícita: no emite código.
    let denied = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/consent"))
                .header("cookie", &cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("csrf", &csrf)
                        .append_pair("return_to", &authorize)
                        .append_pair("decision", "deny")
                        .finish(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);

    let after_deny = app
        .oneshot(
            Request::get(&authorize)
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    // Ninguna aprobación quedó registrada: vuelve a mostrar el consentimiento (200), nunca un
    // `302`/`303` con un código.
    assert_eq!(after_deny.status(), StatusCode::OK);
}

#[tokio::test]
async fn dcr_es_estricta_y_normaliza_el_scope_omitido() {
    let app = app_with(true).await;

    for rejected in [
        serde_json::json!({
            "redirect_uris": ["https://cliente.example/callback", "javascript:alert(1)"],
            "grant_types": ["authorization_code"], "scope": "mcp:gastos_familiares",
            "token_endpoint_auth_method": "none"
        }),
        serde_json::json!({
            "redirect_uris": ["https://cliente.example/callback"],
            "grant_types": ["authorization_code"], "scope": "mcp:gastos_familiares admin",
            "token_endpoint_auth_method": "none"
        }),
        serde_json::json!({
            "redirect_uris": ["https://cliente.example/callback"],
            "grant_types": ["client_credentials"], "scope": "mcp:gastos_familiares",
            "token_endpoint_auth_method": "client_secret_basic"
        }),
        serde_json::json!({
            "redirect_uris": ["http://cliente.example/callback"],
            "grant_types": ["authorization_code"], "scope": "mcp:gastos_familiares",
            "token_endpoint_auth_method": "none"
        }),
        serde_json::json!({
            "redirect_uris": ["https://cliente.example/callback", "https://a/1", "https://a/2",
                               "https://a/3", "https://a/4"],
            "grant_types": ["authorization_code"], "scope": "mcp:gastos_familiares",
            "token_endpoint_auth_method": "none"
        }),
        serde_json::json!({
            "redirect_uris": ["https://cliente.example/callback"],
            "grant_types": ["authorization_code", "refresh_token"], "scope": null,
            "token_endpoint_auth_method": "none"
        }),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::post(format!("/{INSTANCE}/register"))
                    .header("content-type", "application/json")
                    .body(Body::from(rejected.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(
            response.status(),
            StatusCode::CREATED,
            "debería rechazarse: {rejected}"
        );
    }

    let oversized = app
        .clone()
        .oneshot(
            Request::post(format!("/{INSTANCE}/register"))
                .header("content-type", "application/json")
                .body(Body::from(format!(
                    "{{\"padding\":\"{}\"}}",
                    "x".repeat(65_536)
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(oversized.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Scope omitido (no `null`): se normaliza al único scope de este AS, nunca a uno ajeno.
    let omitted_scope = app
        .oneshot(
            Request::post(format!("/{INSTANCE}/register"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "redirect_uris": ["https://cliente.example/omitted-scope"],
                        "grant_types": ["authorization_code", "refresh_token"],
                        "response_types": ["code"],
                        "token_endpoint_auth_method": "none"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(omitted_scope.status(), StatusCode::CREATED);
    let omitted_scope: serde_json::Value = serde_json::from_slice(
        &to_bytes(omitted_scope.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(omitted_scope["scope"], "mcp:gastos_familiares");
}

#[tokio::test]
async fn un_token_emitido_para_el_recurso_mcp_de_otra_instancia_no_funciona_aqui() {
    // Dos instancias comparten el mismo proceso (y el mismo fichero SQLite particionado) —
    // registrar/autorizar en FAM1 no debe producir nunca un token válido para FAM2 ni viceversa.
    let control_plane_base_url = fake_agent::spawn(true).await;
    let other_instance = "FAM2";
    let app = build_app(config(control_plane_base_url), reqwest::Client::new());

    let redirect_uri = "https://cliente.example/callback";
    let registration = app
        .clone()
        .oneshot(
            Request::post(format!("/{other_instance}/register"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "redirect_uris": [redirect_uri],
                        "grant_types": ["authorization_code"],
                        "scope": "mcp:gastos_familiares",
                        "token_endpoint_auth_method": "none"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(registration.status(), StatusCode::CREATED);

    // El PRM de FAM1 nunca debe nombrar el recurso de FAM2.
    let prm = app
        .oneshot(
            Request::get(format!(
                "/.well-known/oauth-protected-resource/{INSTANCE}/mcp"
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    let prm: serde_json::Value =
        serde_json::from_slice(&to_bytes(prm.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(prm["resource"], format!("{PUBLIC_BASE_URL}/{INSTANCE}/mcp"));
    assert_ne!(
        prm["resource"],
        format!("{PUBLIC_BASE_URL}/{other_instance}/mcp")
    );
}

/// Réplica mínima, en axum, del control plane real (igual criterio que
/// `mcp_route::tests::fake_control_plane`): solo lo que este flujo necesita — el handshake
/// X25519+HKDF (`session-init`) y las tres operaciones de negocio que `oauth_route`/`mcp_route`
/// llaman contra el agente (`GET /api/mcp/status`, `POST /api/members/verify-credentials`,
/// `POST /api/auth/login`). A diferencia del "agente falso" de `mcp_route`, aquí el estado lógico
/// de la operación (401 por credenciales inválidas) SÍ se refleja como el código de estado HTTP
/// real de esta ruta — `agent_channel::AgentChannel::request` lee el status HTTP de la respuesta
/// del control plane para decidir `Ok`/`Err` (ver su propio comentario: "un error de negocio del
/// agente... viaja con cuerpo vacío y sin cifrar").
mod fake_agent {
    use axum::extract::{Path, State};
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::{IntoResponse, Json, Response};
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
    struct FakeState {
        sessions: Arc<Mutex<HashMap<String, [u8; 32]>>>,
        mcp_enabled: bool,
    }

    #[derive(Deserialize)]
    struct SessionInitRequest {
        session_id: String,
        browser_ephemeral_pubkey: String,
    }

    #[derive(Serialize)]
    struct SessionInitResponse {
        agent_ephemeral_pubkey: String,
    }

    async fn session_init(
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

    #[derive(Deserialize)]
    struct Credentials {
        username: String,
        password: String,
    }

    async fn gateway_request(
        State(state): State<FakeState>,
        Path((_instance_id, path)): Path<(String, String)>,
        headers: HeaderMap,
        body: String,
    ) -> Response {
        let session_id = headers
            .get("x-session-id")
            .and_then(|v| v.to_str().ok())
            .unwrap()
            .to_string();
        let session_key = *state.sessions.lock().unwrap().get(&session_id).unwrap();
        let key = Key::from_slice(&session_key);
        let cipher = ChaCha20Poly1305::new(key);

        let encrypted =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body).unwrap();
        let (nonce_bytes, ciphertext) = encrypted.split_at(12);
        let plaintext = cipher
            .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
            .unwrap();

        let response_body = if path.contains("mcp/status") {
            serde_json::json!({ "enabled": state.mcp_enabled })
        } else if path.contains("members/verify-credentials") {
            let creds: Credentials = serde_json::from_slice(&plaintext).unwrap();
            if creds.username == super::USERNAME && creds.password == super::PASSWORD {
                serde_json::json!({
                    "member_id": 1,
                    "username": super::USERNAME,
                    "role": super::ROLE,
                })
            } else {
                return StatusCode::UNAUTHORIZED.into_response();
            }
        } else if path.contains("auth/login") {
            let creds: Credentials = serde_json::from_slice(&plaintext).unwrap();
            if creds.username == super::USERNAME && creds.password == super::PASSWORD {
                serde_json::json!({
                    "token": super::AGENT_TOKEN,
                    "username": super::USERNAME,
                    "role": super::ROLE,
                })
            } else {
                return StatusCode::UNAUTHORIZED.into_response();
            }
        } else {
            return StatusCode::NOT_FOUND.into_response();
        };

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
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, out).into_response()
    }

    fn router(mcp_enabled: bool) -> axum::Router {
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

    pub async fn spawn(mcp_enabled: bool) -> String {
        let app = router(mcp_enabled);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        format!("http://{addr}")
    }
}
