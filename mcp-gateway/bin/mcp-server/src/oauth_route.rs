//! specs/048-local-oauth21-mcp-activation (T03b-routes): authorization server OAuth 2.1 local,
//! multi-instancia — cablea `oauth_as::AuthorizationServer`/`ServiceBuilder` (crate publicado
//! `oauth-as = "=1.0.0"`, features `axum`+`resource-metadata`) con el `Storage` SQLite de
//! `oauth-local-storage` (T03b-storage) a las rutas HTTP reales, adaptando el diseño ya validado
//! de `/desarrollo2/pruebas/mcp-oauth-demo/` (`src/server.rs`+`src/oauth.rs`) — ver
//! `docs/mcp-oauth-implementation.md` de esa demo para el contrato completo que este módulo porta.
//!
//! # Multi-tenencia: un `AuthorizationServer` por instancia, construido perezosamente
//!
//! La demo es de un solo tenant (un único `issuer`/`AuthorizationServer` para todo el proceso).
//! Aquí cada instancia/familia necesita su propio issuer (`.../{instance_id}`), su propio
//! `resource` (`.../{instance_id}/mcp`) y su propio `Storage` particionado
//! (`SqliteStorageFactory::for_instance`, T03b-storage) — así que [`OauthRouteState`] cachea un
//! [`InstanceOauth`] por `instance_id`, construido la primera vez que esa instancia recibe
//! tráfico OAuth y reutilizado después (mismo patrón perezoso que
//! `agent_channel::SessionManager` cachea un canal por sesión MCP).
//!
//! # Qué rutas sirve este módulo, y cuáles reenvía sin tocar
//!
//! - `/{instance_id}/login` (GET+POST) y `/{instance_id}/consent` (POST): enteramente propias de
//!   esta aplicación — `oauth-as` NO tiene modelo de sesión ni UI de login (ver `http.rs` doc de
//!   `ServiceBuilder`), así que esto es exactamente lo que la demo llama "lo que el host todavía
//!   tiene que cablear".
//! - `/{instance_id}/.well-known/oauth-protected-resource`: RFC 9728, propia (la AS NO la sirve,
//!   ver `oauth_as::resource_metadata` doc de módulo: ese documento lo publica el RECURSO, no el
//!   AS).
//! - `/{instance_id}/authorize`: envoltorio propio (decide si hay que redirigir a `/login`) que
//!   reenvía al router interno de `oauth-as` en cuanto hay sujeto autenticado.
//! - TODO LO DEMÁS bajo `/{instance_id}/...` (`/token`, `/register`, `/revoke`,
//!   `/.well-known/oauth-authorization-server`, `/device_authorization`...): servido por
//!   [`fallback`], reenviando sin más al router que `oauth-as` ya construyó a partir de su propio
//!   documento de metadata (`ServiceBuilder::build`, `From<AuthorizationService<_>> for
//!   axum::Router`) — nunca enumerado a mano, por la misma razón que la demo no lo enumera: un
//!   endpoint publicado que este módulo no reenvía sería una ruta anunciada que 404ea.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use agent_channel::SessionManager;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use oauth_as::{
    ApprovalDecision, ApprovalRequest, AuthorizationServer, FixedWindowRateLimiter,
    ProtectedResourceConfig, ProtectedResourceMetadata, RateLimitConfig, RegistrationConfig,
    ScopeSet, ServerConfig, ServiceBuilder,
};
use oauth_local_storage::{SqliteStorage, SqliteStorageFactory};
use serde::Deserialize;
use tower::util::ServiceExt as TowerServiceExt;
use uuid::Uuid;

use crate::mcp_route::REQUIRED_SCOPE;
use crate::oauth_registration_policy::McpRegistrationPolicy;
use crate::oauth_session::{self, Identity, LoginSessions};

/// Estado compartido por todas las instancias — inyectado como `State` de axum, igual que
/// `McpRouteState`/`ToolsState`.
#[derive(Clone)]
pub struct OauthRouteState {
    pub factory: Arc<SqliteStorageFactory>,
    pub sessions: Arc<SessionManager>,
    pub control_plane_base_url: String,
    /// URL pública de ESTE `mcp-gateway`, sin `/{instance_id}` ni barra final (p.ej.
    /// `https://mcp.ejemplo.test` o, en local, `http://127.0.0.1:8090`) — `MCP_SERVER_PUBLIC_URL`
    /// en `main.rs`, el mismo criterio que ya usaba el `mcp_auth` retirado para su propio PRM.
    pub public_base_url: String,
    instances: Arc<StdMutex<HashMap<String, Arc<InstanceOauth>>>>,
}

impl OauthRouteState {
    pub fn new(
        factory: Arc<SqliteStorageFactory>,
        sessions: Arc<SessionManager>,
        control_plane_base_url: String,
        public_base_url: String,
    ) -> Self {
        Self {
            factory,
            sessions,
            control_plane_base_url,
            public_base_url,
            instances: Arc::new(StdMutex::new(HashMap::new())),
        }
    }
}

/// Todo lo que una instancia/familia necesita para servir su propio AS OAuth 2.1 — construido una
/// vez por [`get_or_create`] y compartido (vía `Arc`) por cada petición posterior a esa misma
/// instancia.
pub(crate) struct InstanceOauth {
    pub(crate) server: Arc<AuthorizationServer<SqliteStorage>>,
    /// Router que `oauth-as` ya construyó internamente (discovery, `/authorize`, `/token`,
    /// `/register`...) — nunca montado directamente en el `Router` del proceso: cada handler de
    /// este módulo decide primero si debe intervenir (p.ej. `/authorize` sin sesión) y solo
    /// entonces reenvía la petición ORIGINAL aquí con `.oneshot(..)`.
    router: Router,
    pub(crate) issuer: String,
    pub(crate) resource: String,
    login_sessions: LoginSessions,
}

/// Busca el `InstanceOauth` ya cacheado para `instance_id` o lo construye (y lo cachea) si es la
/// primera vez que se ve esta instancia. Fail-closed: un fallo de construcción (no debería
/// ocurrir nunca con esta configuración fija — ver `build_instance_oauth`) se propaga como error
/// en vez de servir un AS a medio configurar.
pub(crate) fn get_or_create(
    state: &OauthRouteState,
    instance_id: &str,
) -> anyhow::Result<Arc<InstanceOauth>> {
    if let Some(existing) = state
        .instances
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(instance_id)
    {
        return Ok(Arc::clone(existing));
    }
    let built = Arc::new(build_instance_oauth(state, instance_id)?);
    let mut guard = state.instances.lock().unwrap_or_else(|e| e.into_inner());
    // Dos primeras peticiones concurrentes a una instancia nueva podrían construir cada una su
    // propio `InstanceOauth` (ver doc de `OauthRouteState`); `entry().or_insert_with` se queda
    // con el primero en llegar aquí y descarta el resto en vez de pisar un `Storage` ya en uso —
    // ambos apuntan al mismo fichero SQLite particionado por `instance_id`, así que no hay
    // pérdida de datos, solo un `AuthorizationServer`/limitador de tasa de más que se descarta.
    let winner = guard
        .entry(instance_id.to_string())
        .or_insert_with(|| built);
    Ok(Arc::clone(winner))
}

fn build_instance_oauth(
    state: &OauthRouteState,
    instance_id: &str,
) -> anyhow::Result<InstanceOauth> {
    let issuer = format!(
        "{}/{instance_id}",
        state.public_base_url.trim_end_matches('/')
    );
    let resource = format!("{issuer}/mcp");

    let mut server_config = ServerConfig::new(issuer.clone(), format!("{issuer}/device"));
    server_config.scopes_supported = Some(vec![REQUIRED_SCOPE.to_owned()]);
    server_config.allowed_resources =
        Some(vec![resource.clone().into_boxed_str()].into_boxed_slice());
    server_config.protected_resources = Some(vec![resource.clone()]);

    let mut registration = RegistrationConfig::new();
    // `allowed_grant_types` ya es `[AuthorizationCode, RefreshToken]` por defecto
    // (`RegistrationConfig::new`) — justo lo que pide T02. Solo el scope necesita fijarse: por
    // defecto es un `ScopeSet` vacío (ningún registro pasaría nunca la validación de la propia
    // librería).
    registration.allowed_scopes = ScopeSet::parse(REQUIRED_SCOPE)?;
    server_config.registration = Some(Box::new(registration));

    let mut rate_limits = RateLimitConfig::default();
    rate_limits.window = Duration::from_secs(60);
    // Cada intento cuesta `ATTEMPT_COST` (1) en la comprobación MÁS, si es rechazado, el
    // `client_registration_failure_cost` completo en el registro del resultado — un rechazo
    // cuesta 10 unidades, no 9 (la demo de referencia documenta "cost ten" en su prosa pero fija
    // 9 en código; aquí se deja explícito el cálculo real en vez de repetir esa discrepancia).
    // 300 (no 60, el valor de la demo de un solo tenant) da margen para varios clientes MCP
    // reales reintentando DCR en la misma ventana de un minuto sin bloquearse entre sí — esta
    // instancia es multi-tenant por familia, pero el límite es per-instancia (ver
    // `McpRegistrationPolicy`), así que una familia con mucho tráfico de registro no agota el
    // presupuesto de otra.
    rate_limits.client_registration_capacity = 300;
    rate_limits.client_registration_failure_cost = 9;
    rate_limits.max_tracked_clients = 256;

    let storage = state.factory.for_instance(instance_id);
    let server = Arc::new(
        AuthorizationServer::new(server_config, storage)
            .with_registration_policy(Box::new(McpRegistrationPolicy::new()))
            .with_rate_limiter(Box::new(FixedWindowRateLimiter::with_config(rate_limits))),
    );

    let login_sessions: LoginSessions = Arc::new(StdMutex::new(HashMap::new()));

    let subject_sessions = login_sessions.clone();
    let approval_sessions = login_sessions.clone();
    let instance_id_for_consent = instance_id.to_string();
    let csrf_issue_sessions = login_sessions.clone();
    let csrf_consume_sessions = login_sessions.clone();

    let service = ServiceBuilder::new(server.clone())
        .with_subject_resolver(move |headers: &HeaderMap| {
            oauth_session::session_for(headers, &subject_sessions)
                .and_then(|session| session.identity)
                .and_then(|identity| oauth_session::encode_subject(&identity))
        })
        .with_approval_resolver(move |request: &ApprovalRequest<'_>| {
            approval_resolver(&approval_sessions, &instance_id_for_consent, request)
        })
        .with_csrf_tokens(
            move |headers: &HeaderMap| {
                let id = oauth_session::session_id(headers)?;
                let mut sessions = csrf_issue_sessions.lock().ok()?;
                let session = sessions.get_mut(&id)?;
                session.oauth_csrf = Uuid::new_v4().to_string();
                Some(session.oauth_csrf.clone())
            },
            move |headers: &HeaderMap| {
                let id = oauth_session::session_id(headers)?;
                let mut sessions = csrf_consume_sessions.lock().ok()?;
                let session = sessions.get_mut(&id)?;
                Some(std::mem::replace(
                    &mut session.oauth_csrf,
                    Uuid::new_v4().to_string(),
                ))
            },
        )
        .build()?;

    Ok(InstanceOauth {
        server,
        router: Router::from(service),
        issuer,
        resource,
        login_sessions,
    })
}

/// Rutas propias de esta aplicación (login/consent/PRM/envoltorio de `/authorize`) — todo lo
/// demás bajo `/{instance_id}/...` lo sirve [`fallback`], que el llamador (`main.rs`) debe montar
/// como `.fallback(...)` en el `Router` final, una sola vez para todo el proceso (axum no permite
/// fusionar dos routers que ya tengan `fallback` propio).
pub fn router(state: OauthRouteState) -> Router {
    Router::new()
        .route("/{instance_id}/login", get(login_page).post(login_submit))
        .route("/{instance_id}/authorize", get(authorize))
        .route("/{instance_id}/consent", post(consent_submit))
        // RFC 9728 §3.1 / RFC 8414 §3.1: el well-known se INSERTA entre el host y el resto del
        // identificador, no se le añade al final — para `resource = "{public_base_url}/
        // {instance_id}/mcp"` el documento vive en
        // `/.well-known/oauth-protected-resource/{instance_id}/mcp`, NUNCA en
        // `/{instance_id}/.well-known/oauth-protected-resource` (eso rompería el descubrimiento
        // de un cliente MCP real, que aplica esta regla literalmente —
        // `oauth_as::resource_metadata::well_known_path` es la misma función que valida esto en
        // el propio crate). Mismo criterio para la discovery de la propia AS, ver `fallback`:
        // ninguna de las dos vive bajo `/{instance_id}/...`.
        .route(
            "/.well-known/oauth-protected-resource/{instance_id}/mcp",
            get(protected_resource_metadata),
        )
        .route(
            "/.well-known/oauth-authorization-server/{instance_id}",
            get(authorization_server_metadata),
        )
        .with_state(state)
}

/// Discovery RFC 8414 (`/.well-known/oauth-authorization-server/{instance_id}`, ver el comentario
/// de [`router`]) — reenviada tal cual al router interno de `oauth-as`, que la sirve de verdad
/// (a diferencia del PRM de RFC 9728, que esta aplicación sí construye a mano: ver el comentario
/// de módulo, "oauth-as NO la sirve" solo aplica al PRM, la discovery de la propia AS SÍ es suya).
async fn authorization_server_metadata(
    State(state): State<OauthRouteState>,
    Path(instance_id): Path<String>,
    request: Request<Body>,
) -> Response {
    let instance_oauth = match get_or_create(&state, &instance_id) {
        Ok(instance) => instance,
        Err(error) => return internal_error(&instance_id, error),
    };
    instance_oauth
        .router
        .clone()
        .oneshot(request)
        .await
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Todo lo que no es una de las 4 rutas de [`router`] y cae bajo `/{instance_id}/...` — reenviado
/// tal cual (salvo la normalización de DCR de `normalize_dcr_registration_request`) al router
/// interno de `oauth-as` de esa instancia. Ver el comentario de módulo.
pub async fn fallback(State(state): State<OauthRouteState>, request: Request<Body>) -> Response {
    let Some((instance_id, _rest)) = split_first_segment(request.uri().path()) else {
        return (StatusCode::NOT_FOUND, "").into_response();
    };
    let instance_id = instance_id.to_string();
    let instance_oauth = match get_or_create(&state, &instance_id) {
        Ok(instance) => instance,
        Err(error) => return internal_error(&instance_id, error),
    };
    let request = match normalize_dcr_registration_request(request).await {
        Ok(request) => request,
        Err(status) => return status.into_response(),
    };
    instance_oauth
        .router
        .clone()
        .oneshot(request)
        .await
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn internal_error(instance_id: &str, error: anyhow::Error) -> Response {
    tracing::error!(
        instance_id,
        %error,
        "no se pudo inicializar el authorization server OAuth local de esta instancia"
    );
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "No se pudo inicializar el authorization server OAuth local",
    )
        .into_response()
}

/// Separa `/<primer-segmento>/<resto>` — igual criterio que `mcp_route::extract_instance_id`,
/// pero sin filtrar por sufijo `mcp`: aquí cualquier ruta bajo una instancia es candidata.
fn split_first_segment(path: &str) -> Option<(&str, &str)> {
    let rest = path.strip_prefix('/')?;
    rest.split_once('/')
}

/// ChatGPT (y otros clientes MCP reales, según la demo de referencia) a veces omiten `scope` en
/// DCR — la propia librería `oauth-as` rechazaría esa ausencia contra una política que exige
/// scope exacto. Igual que la demo: una ausencia (nunca un `null` explícito, que sigue denegado)
/// se normaliza al único scope que este AS concede, ANTES de que `oauth-as` vea la petición.
async fn normalize_dcr_registration_request(
    request: Request<Body>,
) -> Result<Request<Body>, StatusCode> {
    if request.method() != axum::http::Method::POST || !request.uri().path().ends_with("/register")
    {
        return Ok(request);
    }

    const MAX_REGISTRATION_BODY_BYTES: usize = 65_536;
    let (mut parts, body) = request.into_parts();
    let body = axum::body::to_bytes(body, MAX_REGISTRATION_BODY_BYTES)
        .await
        .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;
    let Ok(mut metadata) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return Ok(Request::from_parts(parts, Body::from(body)));
    };
    let Some(object) = metadata.as_object_mut() else {
        return Ok(Request::from_parts(parts, Body::from(body)));
    };

    let changed = match object.get("scope") {
        None => {
            object.insert(
                "scope".to_owned(),
                serde_json::Value::String(REQUIRED_SCOPE.to_owned()),
            );
            true
        }
        Some(serde_json::Value::Null) => {
            object.insert("scope".to_owned(), serde_json::Value::String(String::new()));
            true
        }
        _ => false,
    };
    if !changed {
        return Ok(Request::from_parts(parts, Body::from(body)));
    }

    let normalized = serde_json::to_vec(&metadata).map_err(|_| StatusCode::BAD_REQUEST)?;
    if normalized.len() > MAX_REGISTRATION_BODY_BYTES {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    parts.headers.remove(axum::http::header::CONTENT_LENGTH);
    Ok(Request::from_parts(parts, Body::from(normalized)))
}

async fn protected_resource_metadata(
    State(state): State<OauthRouteState>,
    Path(instance_id): Path<String>,
) -> Response {
    let instance_oauth = match get_or_create(&state, &instance_id) {
        Ok(instance) => instance,
        Err(error) => return internal_error(&instance_id, error),
    };
    let mut config = ProtectedResourceConfig::new(
        instance_oauth.resource.clone(),
        instance_oauth.issuer.clone(),
    );
    config.scopes_supported = Some(vec![REQUIRED_SCOPE.to_owned()]);
    axum::Json(ProtectedResourceMetadata::from_config(&config)).into_response()
}

async fn authorize(
    State(state): State<OauthRouteState>,
    Path(instance_id): Path<String>,
    headers: HeaderMap,
    request: Request<Body>,
) -> Response {
    let instance_oauth = match get_or_create(&state, &instance_id) {
        Ok(instance) => instance,
        Err(error) => return internal_error(&instance_id, error),
    };
    let authenticated = oauth_session::session_for(&headers, &instance_oauth.login_sessions)
        .is_some_and(|session| session.identity.is_some());
    if authenticated {
        return instance_oauth
            .router
            .clone()
            .oneshot(request)
            .await
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let target = request.uri().to_string();
    if !is_local_authorize_target(&instance_id, &target) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let login_location = format!(
        "/{instance_id}/login?{}",
        url::form_urlencoded::Serializer::new(String::new())
            .append_pair("return_to", &target)
            .finish()
    );
    Redirect::to(&login_location).into_response()
}

/// `target` es siempre `request.uri().to_string()` de ESTA instancia (el path incluye
/// `/{instance_id}/authorize`, axum no reescribe `request.uri()` al extraer `Path`) — exigir el
/// prefijo exacto, no solo `/authorize?`, es lo que impide que una sesión de la instancia A sea
/// arrastrada a aprobar algo bajo la instancia B con un `return_to` cruzado.
fn is_local_authorize_target(instance_id: &str, target: &str) -> bool {
    const MAX_RETURN_TARGET_BYTES: usize = 4096;
    let prefix = format!("/{instance_id}/authorize?");
    if target.len() > MAX_RETURN_TARGET_BYTES
        || !target.starts_with(&prefix)
        || target.starts_with("//")
        || target.contains(['\\', '#'])
        || target.bytes().any(|byte| byte.is_ascii_control())
    {
        return false;
    }
    let expected_path = format!("/{instance_id}/authorize");
    target
        .parse::<Uri>()
        .is_ok_and(|uri| uri.path() == expected_path && uri.query().is_some())
}

fn login_return_target(instance_id: &str, uri: &Uri) -> Result<Option<String>, ()> {
    let mut targets = url::form_urlencoded::parse(uri.query().unwrap_or_default().as_bytes())
        .filter(|(key, _)| key == "return_to")
        .map(|(_, value)| value.into_owned());
    let Some(target) = targets.next() else {
        return Ok(None);
    };
    if targets.next().is_some() || !is_local_authorize_target(instance_id, &target) {
        return Err(());
    }
    Ok(Some(target))
}

async fn login_page(
    State(state): State<OauthRouteState>,
    Path(instance_id): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let instance_oauth = match get_or_create(&state, &instance_id) {
        Ok(instance) => instance,
        Err(error) => return internal_error(&instance_id, error),
    };
    let return_to = match login_return_target(&instance_id, &uri) {
        Ok(return_to) => return_to,
        Err(()) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let (id, session, created) =
        match session_or_create(&headers, &instance_oauth.login_sessions) {
            SessionLookup::Found(id, session) => (id, session, false),
            SessionLookup::Created(id, session) => (id, session, true),
            // T11/051: el mapa de esta instancia ya tiene `MAX_SESSIONS_PER_INSTANCE` sesiones
            // vivas tras el barrido de expiradas — nunca se inserta una sesión más sin límite,
            // se rechaza la visita con 503 en vez de crecer indefinidamente.
            SessionLookup::AtCapacity => return session_capacity_exceeded_response(),
        };
    let return_field = return_to
        .as_deref()
        .map(|target| {
            format!(
                "<input type=hidden name=return_to value=\"{}\">",
                escape_html_attribute(target)
            )
        })
        .unwrap_or_default();
    let html = render_login_page(&session.csrf, &return_field);
    let mut response = Html(html).into_response();
    if created {
        response.headers_mut().insert(
            header::SET_COOKIE,
            session_cookie(&id, &instance_id, &state.public_base_url)
                .parse()
                .unwrap(),
        );
    }
    response
}

#[derive(Deserialize)]
struct LoginForm {
    username: String,
    password: String,
    csrf: String,
    return_to: Option<String>,
}

async fn login_submit(
    State(state): State<OauthRouteState>,
    Path(instance_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    let instance_oauth = match get_or_create(&state, &instance_id) {
        Ok(instance) => instance,
        Err(error) => return internal_error(&instance_id, error),
    };
    let Some(id) = oauth_session::session_id(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let csrf_ok = {
        let Ok(sessions) = instance_oauth.login_sessions.lock() else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        match sessions.get(&id) {
            Some(session) => constant_time_eq(form.csrf.as_bytes(), session.csrf.as_bytes()),
            None => return StatusCode::FORBIDDEN.into_response(),
        }
    };
    if !csrf_ok {
        return StatusCode::FORBIDDEN.into_response();
    }

    let return_to = match form.return_to.as_deref() {
        Some(target) if is_local_authorize_target(&instance_id, target) => Some(target.to_owned()),
        Some(_) => return StatusCode::BAD_REQUEST.into_response(),
        None => None,
    };

    // specs/048-local-oauth21-mcp-activation (T03b-routes, desviación documentada — ver el
    // informe de cierre de esta tarea): `POST /api/members/verify-credentials` (T03a) decide
    // 401/200 aquí, tal como pide el diseño — pero su contrato deliberadamente NO minta un
    // `SessionSigner` del agente (solo `{member_id,username,role}`), y `tools.rs::call` sigue
    // necesitando ese token firmado en CADA llamada de negocio posterior
    // (`require_session` en el agente no tiene otra vía de validación). Como el gate ya no puede
    // volver a llamar al agente por request (ver `mcp_route::gate`), el único momento en que
    // `mcp-gateway` todavía tiene la contraseña en claro es ESTA petición — así que, solo tras
    // validar con `verify-credentials`, se llama TAMBIÉN (sin retener la contraseña más allá de
    // este `async fn`) a `POST /api/auth/login` — la misma ruta que ya usa el login normal de la
    // app (`handle_login` en `agent/src/rpc/dispatch.rs`) — para obtener en una sola llamada el
    // `token` firmado y el `role`. `agent/` no se toca: ambas rutas ya existían antes de esta
    // tarea.
    if verify_credentials(&state, &instance_id, &form.username, &form.password)
        .await
        .is_none()
    {
        rotate_csrf(&instance_oauth.login_sessions, &id);
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some((agent_session_token, role)) =
        mint_agent_session(&state, &instance_id, &form.username, &form.password).await
    else {
        // Las credenciales ya se confirmaron válidas arriba — un fallo aquí es de red/del agente,
        // nunca "contraseña incorrecta", pero el fail-closed es el mismo: sin token de sesión del
        // agente no hay forma de que `tools.rs` satisfaga `require_session` después.
        rotate_csrf(&instance_oauth.login_sessions, &id);
        return StatusCode::UNAUTHORIZED.into_response();
    };

    let identity = Identity {
        username: form.username.clone(),
        role,
        agent_session_token,
    };
    let (new_id, mut new_session) = oauth_session::new_session();
    new_session.identity = Some(identity);
    {
        let mut sessions = instance_oauth
            .login_sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        sessions.remove(&id);
        sessions.insert(new_id.clone(), new_session);
    }
    let mut response = Redirect::to(return_to.as_deref().unwrap_or("/")).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        session_cookie(&new_id, &instance_id, &state.public_base_url)
            .parse()
            .unwrap(),
    );
    response
}

fn rotate_csrf(sessions: &LoginSessions, id: &str) {
    if let Ok(mut sessions) = sessions.lock() {
        if let Some(session) = sessions.get_mut(id) {
            session.csrf = Uuid::new_v4().to_string();
        }
    }
}

/// `POST /api/members/verify-credentials` (T03a) por `agent_channel::SessionManager`, mismo
/// patrón de sesión MCP efímera que `mcp_route::mcp_enabled_for_instance` — esta no es una sesión
/// MCP real, se descarta inmediatamente después de la única llamada que necesita.
async fn verify_credentials(
    state: &OauthRouteState,
    instance_id: &str,
    username: &str,
    password: &str,
) -> Option<()> {
    let mcp_session_id = Uuid::new_v4().to_string();
    let body = serde_json::json!({ "username": username, "password": password });
    let result = state
        .sessions
        .send(
            &mcp_session_id,
            &state.control_plane_base_url,
            instance_id,
            "POST",
            "/api/members/verify-credentials",
            Some(&body),
        )
        .await;
    state.sessions.discard(&mcp_session_id).await;
    // Cualquier fallo (credenciales inválidas → 401 del agente, instancia inalcanzable, timeout)
    // se trata igual: sin identidad confirmada. El contrato de T03a es 401 idéntico en todo
    // fallo — esto no distingue más de lo que el propio agente ya decidió no distinguir.
    result.ok().flatten()?;
    Some(())
}

/// `POST /api/auth/login` (ya existente, sin tocar `agent/` — ver la nota de `login_submit`) para
/// obtener el `token` que el agente firma con su `SessionSigner` y el `role` del Member.
async fn mint_agent_session(
    state: &OauthRouteState,
    instance_id: &str,
    username: &str,
    password: &str,
) -> Option<(String, String)> {
    let mcp_session_id = Uuid::new_v4().to_string();
    let body = serde_json::json!({ "username": username, "password": password });
    let result = state
        .sessions
        .send(
            &mcp_session_id,
            &state.control_plane_base_url,
            instance_id,
            "POST",
            "/api/auth/login",
            Some(&body),
        )
        .await;
    state.sessions.discard(&mcp_session_id).await;
    let value = result.ok().flatten()?;
    let token = value.get("token")?.as_str()?.to_owned();
    let role = value.get("role")?.as_str()?.to_owned();
    Some((token, role))
}

#[derive(Deserialize)]
struct ConsentForm {
    csrf: String,
    return_to: String,
    decision: String,
}

async fn consent_submit(
    State(state): State<OauthRouteState>,
    Path(instance_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<ConsentForm>,
) -> Response {
    let instance_oauth = match get_or_create(&state, &instance_id) {
        Ok(instance) => instance,
        Err(error) => return internal_error(&instance_id, error),
    };
    let Some(id) = oauth_session::session_id(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let expected_prefix = format!("/{instance_id}/authorize?");
    if !form.return_to.starts_with(&expected_prefix)
        || form.return_to.starts_with("//")
        || form.return_to.contains('\\')
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Ok(mut sessions) = instance_oauth.login_sessions.lock() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Some(session) = sessions.get_mut(&id) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if !constant_time_eq(form.csrf.as_bytes(), session.csrf.as_bytes()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    session.csrf = Uuid::new_v4().to_string();
    if form.decision != "approve" {
        return (StatusCode::FORBIDDEN, "Consentimiento denegado").into_response();
    }
    session.approved_request = Some(form.return_to.clone());
    Redirect::to(&form.return_to).into_response()
}

fn approval_resolver(
    sessions: &LoginSessions,
    instance_id: &str,
    request: &ApprovalRequest<'_>,
) -> ApprovalDecision {
    let Some(id) = oauth_session::session_id(request.headers) else {
        return ApprovalDecision::Respond(Box::new(oauth_text_response(
            StatusCode::UNAUTHORIZED,
            "Se requiere haber iniciado sesión",
        )));
    };
    let Ok(mut guard) = sessions.lock() else {
        return ApprovalDecision::Respond(Box::new(oauth_text_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Sesión no disponible",
        )));
    };
    let Some(session) = guard.get_mut(&id) else {
        return ApprovalDecision::Respond(Box::new(oauth_text_response(
            StatusCode::UNAUTHORIZED,
            "Se requiere haber iniciado sesión",
        )));
    };
    let original = request.uri.to_string();
    if session.approved_request.as_deref() == Some(original.as_str()) {
        session.approved_request = None;
        return ApprovalDecision::Approve;
    }
    let identity_label = session
        .identity
        .as_ref()
        .map(|identity| identity.username.clone())
        .unwrap_or_default();
    let page = render_consent_page(
        request,
        &session.csrf,
        &original,
        instance_id,
        &identity_label,
    );
    let mut response = oauth_text_response(StatusCode::OK, &page);
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        "text/html; charset=utf-8".parse().unwrap(),
    );
    ApprovalDecision::Respond(Box::new(response))
}

fn oauth_text_response(status: StatusCode, body: &str) -> oauth_as::Response {
    let mut response = oauth_as::Response::new(oauth_as::Body::from(body.as_bytes().to_vec()));
    *response.status_mut() = status;
    response
}

/// Resultado de [`session_or_create`]. `AtCapacity` señala que, incluso tras barrer las sesiones
/// expiradas, el mapa de esta instancia sigue en `oauth_session::MAX_SESSIONS_PER_INSTANCE` o
/// más — el llamador (`login_page`) debe responder 503 en vez de insertar una sesión más.
enum SessionLookup {
    Found(String, oauth_session::LoginSession),
    Created(String, oauth_session::LoginSession),
    AtCapacity,
}

/// Localiza la sesión de la cookie entrante o crea una nueva. Una sesión ya existente localizada
/// por cookie (`Found`) devuelve de inmediato, sin tocar el barrido ni el límite de capacidad —
/// ninguno de los dos afecta a una sesión ya autenticada o en curso, solo al camino de "sesión
/// anónima nueva". Para ese camino, antes de insertar: barre (dentro del mismo lock, sin tarea de
/// fondo) las sesiones de esta instancia más viejas que `oauth_session::SESSION_TTL` y, si tras
/// el barrido el mapa sigue en `oauth_session::MAX_SESSIONS_PER_INSTANCE` o más, rechaza la
/// creación en vez de crecer sin límite (hallazgo de seguridad T11/051: antes de este cambio, un
/// atacante sin cookie podía golpear `/login` indefinidamente y agotar la memoria del proceso).
fn session_or_create(headers: &HeaderMap, sessions: &LoginSessions) -> SessionLookup {
    if let Some(id) = oauth_session::session_id(headers) {
        if let Ok(guard) = sessions.lock() {
            if let Some(session) = guard.get(&id) {
                return SessionLookup::Found(id, session.clone());
            }
        }
    }
    // Mismo criterio de recuperación de un lock envenenado que `get_or_create`/`login_submit`:
    // un panic previo bajo este `Mutex` no debe tirar abajo el barrido/límite de capacidad.
    let mut guard = sessions.lock().unwrap_or_else(|e| e.into_inner());
    oauth_session::sweep_expired(&mut guard, Instant::now(), oauth_session::SESSION_TTL);
    if guard.len() >= oauth_session::MAX_SESSIONS_PER_INSTANCE {
        return SessionLookup::AtCapacity;
    }
    let (id, session) = oauth_session::new_session();
    guard.insert(id.clone(), session.clone());
    SessionLookup::Created(id, session)
}

/// Respuesta cuando [`session_or_create`] devuelve `AtCapacity` — mismo estilo que
/// `internal_error`/los `StatusCode::UNAUTHORIZED` ya existentes en este módulo: texto plano en
/// español, sin detalle interno.
fn session_capacity_exceeded_response() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        "Demasiadas sesiones de inicio de sesión activas en este momento. Inténtalo de nuevo en unos minutos.",
    )
        .into_response()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = (a.len() ^ b.len()) as u64;
    for i in 0..a.len().max(b.len()) {
        diff |= u64::from(
            a.get(i).copied().unwrap_or_default() ^ b.get(i).copied().unwrap_or_default(),
        );
    }
    diff == 0
}

fn session_cookie(id: &str, instance_id: &str, public_base_url: &str) -> String {
    let secure = if public_base_url.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{}={id}; Path=/{instance_id}; HttpOnly; SameSite=Strict{secure}",
        oauth_session::SESSION_COOKIE_NAME
    )
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn escape_html_attribute(value: &str) -> String {
    escape_html(value)
}

const PAGE_STYLE: &str = r#"
    :root { color-scheme: light; font-family: Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; color: #18233b; background: #f4f6fb; }
    * { box-sizing: border-box; }
    body { min-width: 320px; min-height: 100vh; margin: 0; background: radial-gradient(ellipse at 50% 0%, #e8ebff 0, transparent 48%), #f4f6fb; }
    .page { min-height: 100vh; display: grid; place-items: center; padding: 28px 18px; }
    .card { width: min(100%, 440px); padding: 40px; border: 1px solid rgba(255,255,255,.9); border-radius: 24px; background: rgba(255,255,255,.94); box-shadow: 0 24px 70px rgba(36,49,87,.12), 0 2px 8px rgba(36,49,87,.04); }
    .brand { display: flex; align-items: center; gap: 11px; margin-bottom: 34px; color: #263453; font-size: 14px; font-weight: 700; letter-spacing: .01em; }
    .brand-mark { display: grid; width: 38px; height: 38px; place-items: center; border-radius: 13px; background: linear-gradient(145deg, #2f9e6b, #1f7a51); color: #fff; font-size: 17px; font-weight: 800; }
    .eyebrow { margin: 0 0 9px; color: #2f9e6b; font-size: 11px; font-weight: 750; letter-spacing: .13em; }
    h1 { margin: 0; color: #18233b; font-size: clamp(25px, 7vw, 30px); letter-spacing: -.04em; line-height: 1.15; }
    .intro { margin: 11px 0 28px; color: #707b91; font-size: 14px; line-height: 1.55; }
    .field { display: grid; gap: 8px; margin-top: 18px; }
    .field label { color: #35415a; font-size: 13px; font-weight: 650; }
    .field input { width: 100%; height: 48px; padding: 0 14px; border: 1px solid #dce1ec; border-radius: 12px; outline: none; background: #fff; color: #18233b; font: inherit; font-size: 14px; }
    .submit { display: flex; width: 100%; min-height: 49px; align-items: center; justify-content: center; gap: 9px; margin-top: 26px; border: 0; border-radius: 13px; background: #237d54; color: #fff; cursor: pointer; font: inherit; font-size: 14px; font-weight: 700; }
    .deny { background: #b4253a; }
    .scope { margin: 18px 0; padding: 14px 16px; border-radius: 12px; background: #f1f4fa; color: #35415a; font-size: 13px; }
    .buttons { display: flex; gap: 12px; }
"#;

fn render_login_page(csrf: &str, return_field: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Iniciar sesión · Gastos Familiares</title>
  <style>{PAGE_STYLE}</style>
</head>
<body>
  <main class="page">
    <section class="card" aria-labelledby="login-title">
      <div class="brand"><span class="brand-mark" aria-hidden="true">GF</span><span>Gastos Familiares</span></div>
      <p class="eyebrow">CONEXIÓN MCP</p>
      <h1 id="login-title">Inicia sesión</h1>
      <p class="intro">Autoriza a tu cliente MCP a conectarse con tu instancia de Gastos Familiares.</p>
      <form method="post" action="login">
        <input type=hidden name=csrf value="{csrf}">{return_field}
        <div class="field"><label for="username">Usuario</label><input id="username" name="username" autocomplete="username" required autofocus></div>
        <div class="field"><label for="password">Contraseña</label><input id="password" type="password" name="password" autocomplete="current-password" required></div>
        <button class="submit" type="submit">Entrar</button>
      </form>
    </section>
  </main>
</body>
</html>"#
    )
}

fn render_consent_page(
    request: &ApprovalRequest<'_>,
    csrf: &str,
    return_to: &str,
    instance_id: &str,
    username: &str,
) -> String {
    let client = escape_html(&request.client_id.to_string());
    let scope = escape_html(&request.scope.to_string());
    let resource = request
        .resource
        .first()
        .map(|r| escape_html(r))
        .unwrap_or_default();
    format!(
        r#"<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Autorizar acceso · Gastos Familiares</title>
  <style>{PAGE_STYLE}</style>
</head>
<body>
  <main class="page">
    <section class="card" aria-labelledby="consent-title">
      <div class="brand"><span class="brand-mark" aria-hidden="true">GF</span><span>Gastos Familiares</span></div>
      <p class="eyebrow">CONSENTIMIENTO EXPLÍCITO</p>
      <h1 id="consent-title">Autorizar «{client}»</h1>
      <p class="intro">Conectado como <strong>{username_escaped}</strong>. Esta aplicación pide:</p>
      <div class="scope">Scope: <code>{scope}</code><br>Recurso: <code>{resource}</code></div>
      <form method="post" action="/{instance_id}/consent">
        <input type=hidden name=csrf value="{csrf}">
        <input type=hidden name=return_to value="{return_to_escaped}">
        <div class="buttons">
          <button class="submit" type="submit" name="decision" value="approve">Permitir</button>
          <button class="submit deny" type="submit" name="decision" value="deny">Denegar</button>
        </div>
      </form>
    </section>
  </main>
</body>
</html>"#,
        username_escaped = escape_html(username),
        return_to_escaped = escape_html_attribute(return_to),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_or_create_rechaza_al_alcanzar_el_limite_de_capacidad() {
        let sessions: LoginSessions = Arc::new(StdMutex::new(HashMap::new()));
        {
            let mut guard = sessions.lock().unwrap();
            for _ in 0..oauth_session::MAX_SESSIONS_PER_INSTANCE {
                let (id, session) = oauth_session::new_session();
                guard.insert(id, session);
            }
        }
        let headers = HeaderMap::new();

        match session_or_create(&headers, &sessions) {
            SessionLookup::AtCapacity => {}
            _ => panic!("se esperaba AtCapacity al alcanzar el límite de capacidad"),
        }
    }

    #[test]
    fn session_or_create_barre_expiradas_antes_de_comprobar_el_limite() {
        let sessions: LoginSessions = Arc::new(StdMutex::new(HashMap::new()));
        {
            let mut guard = sessions.lock().unwrap();
            for _ in 0..oauth_session::MAX_SESSIONS_PER_INSTANCE {
                let (id, mut session) = oauth_session::new_session();
                // Todas las sesiones existentes están expiradas: el barrido debe vaciarlas antes
                // de comprobar el límite, dejando sitio para la sesión nueva.
                session.created_at =
                    Instant::now() - oauth_session::SESSION_TTL - Duration::from_secs(1);
                guard.insert(id, session);
            }
        }
        let headers = HeaderMap::new();

        match session_or_create(&headers, &sessions) {
            SessionLookup::Created(_, _) => {}
            SessionLookup::Found(_, _) => panic!("no había cookie: no debía encontrar sesión"),
            SessionLookup::AtCapacity => {
                panic!("tras barrer las expiradas debía quedar sitio para crear una sesión nueva")
            }
        }
    }

    #[test]
    fn session_or_create_no_afecta_una_sesion_existente_aunque_otras_hayan_expirado() {
        let sessions: LoginSessions = Arc::new(StdMutex::new(HashMap::new()));
        let (id, session) = oauth_session::new_session();
        {
            let mut guard = sessions.lock().unwrap();
            guard.insert(id.clone(), session.clone());
            // Sesión anónima no relacionada, ya expirada — no debe afectar a la búsqueda por
            // cookie de la sesión de arriba.
            let (other_id, mut other_session) = oauth_session::new_session();
            other_session.created_at =
                Instant::now() - oauth_session::SESSION_TTL - Duration::from_secs(1);
            guard.insert(other_id, other_session);
        }
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            format!("{}={id}", oauth_session::SESSION_COOKIE_NAME)
                .parse()
                .unwrap(),
        );

        match session_or_create(&headers, &sessions) {
            SessionLookup::Found(found_id, found_session) => {
                assert_eq!(found_id, id);
                assert_eq!(found_session.csrf, session.csrf);
            }
            _ => panic!("se esperaba encontrar la sesión existente localizada por cookie"),
        }
    }

    #[test]
    fn split_first_segment_separa_instancia_y_resto() {
        assert_eq!(
            split_first_segment("/7K4M-P9Q2/token"),
            Some(("7K4M-P9Q2", "token"))
        );
        assert_eq!(split_first_segment("/sola/"), Some(("sola", "")));
        assert_eq!(split_first_segment("/sola"), None);
        assert_eq!(split_first_segment(""), None);
    }

    #[test]
    fn is_local_authorize_target_exige_el_prefijo_exacto_de_la_instancia() {
        assert!(is_local_authorize_target(
            "7K4M-P9Q2",
            "/7K4M-P9Q2/authorize?client_id=x"
        ));
        // Mismo path pero de OTRA instancia — debe rechazarse (evita que una sesión de A
        // reenvíe su aprobación hacia un `/authorize` de B).
        assert!(!is_local_authorize_target(
            "7K4M-P9Q2",
            "/OTRA-INSTANCIA/authorize?client_id=x"
        ));
        assert!(!is_local_authorize_target(
            "7K4M-P9Q2",
            "https://evil.example/7K4M-P9Q2/authorize?x=1"
        ));
        assert!(!is_local_authorize_target(
            "7K4M-P9Q2",
            "//7K4M-P9Q2/authorize?x=1"
        ));
        assert!(!is_local_authorize_target(
            "7K4M-P9Q2",
            "/7K4M-P9Q2/authorize"
        ));
    }

    #[test]
    fn constant_time_eq_distingue_longitud_y_contenido() {
        assert!(constant_time_eq(b"same", b"same"));
        assert!(!constant_time_eq(b"same", b"samf"));
        assert!(!constant_time_eq(b"same", b"short"));
    }

    #[test]
    fn session_cookie_incluye_path_por_instancia_y_secure_solo_en_https() {
        let http = session_cookie("abc", "7K4M-P9Q2", "http://127.0.0.1:8090");
        assert!(http.contains("Path=/7K4M-P9Q2"));
        assert!(!http.contains("Secure"));
        let https = session_cookie("abc", "7K4M-P9Q2", "https://mcp.ejemplo.test");
        assert!(https.contains("; Secure"));
    }

    #[test]
    fn escape_html_neutraliza_marcado_y_comillas() {
        assert_eq!(
            escape_html("<script>&\"'"),
            "&lt;script&gt;&amp;&quot;&#39;"
        );
    }
}
