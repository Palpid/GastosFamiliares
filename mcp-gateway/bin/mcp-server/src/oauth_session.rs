//! specs/048-local-oauth21-mcp-activation (T03b-routes): sesión de navegador del flujo
//! `/login`+`/consent` del authorization server OAuth 2.1 local — **no** tiene nada que ver con el
//! `SessionSigner`/`SessionClaims` del agente (`agent/src/auth/session.rs`), ni con el `token`
//! opaco que emite `oauth-as` en `/token`. Es, deliberadamente, el mismo patrón de
//! `/desarrollo2/pruebas/mcp-oauth-demo/src/auth.rs`: un mapa en memoria por instancia
//! (`instance_id` → `LoginSessions`, construido una vez en `oauth_route::build_instance_oauth` y
//! guardado dentro de `InstanceOauth`), identificado por una cookie `HttpOnly`/`SameSite=Strict`
//! con `Path=/{instance_id}` (así una misma familia de cookies del navegador nunca se filtra entre
//! instancias, aunque coincida el nombre).
//!
//! # Qué identidad lleva una sesión, y por qué va también dentro del `subject` del token OAuth
//!
//! [`Identity`] es el resultado de un login válido: `username`/`role` (para mostrarlos en la
//! pantalla de consentimiento y para `AuthSubExt`/`gastos_auth_me`) y `agent_session_token` — el
//! JWT HS256 que el AGENTE ya firma con su propia clave (`SessionSigner::issue`, nunca conocida
//! por `mcp-gateway`) y que `tools.rs::call` sigue necesitando en el cuerpo de TODA llamada de
//! negocio (`require_session` en el agente no tiene otra forma de validar quién llama). Como el
//! AS local solo puede guardar una cosa en `oauth_as::IssuedToken::subject` (una `String` opaca,
//! no una estructura), [`encode_subject`]/[`decode_subject`] la serializan como JSON — eso es
//! justo lo que la decisión de diseño de esta feature llama "la identidad ya embebida en el
//! registro del token": el `gate()` de `mcp_route.rs` la recupera con
//! `Storage::get_token`→`IssuedToken::subject`→`decode_subject`, sin ninguna llamada nueva al
//! agente por request.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Identidad de un Member ya autenticado por `/login` (vía `POST /api/members/verify-credentials`
/// + `POST /api/auth/login` contra el agente — ver `oauth_route::login_submit`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Identity {
    pub username: String,
    pub role: String,
    pub agent_session_token: String,
}

#[derive(Clone, Debug)]
pub struct LoginSession {
    /// `None` hasta que `/login` valida credenciales; a partir de ahí, fijo para el resto de la
    /// vida de esta sesión (un login no "actualiza" la identidad de una sesión ya autenticada —
    /// una reautenticación crea sesión nueva, ver `oauth_route::login_submit`).
    pub identity: Option<Identity>,
    /// CSRF de los formularios propios (`/login`, `/consent`) — nunca el mismo valor que
    /// `oauth_csrf`.
    pub csrf: String,
    /// CSRF que exige `oauth_as::ServiceBuilder::with_csrf_tokens` para el formulario de
    /// verificación del flujo de dispositivo (RFC 8628) — este AS nunca expone esa ruta a un
    /// cliente real (DCR no permite el grant de dispositivo, ver `oauth_registration_policy`),
    /// pero el seam hay que cablearlo igual (la librería lo exige para no "adivinar que silencio
    /// significa sí"; ver `oauth-as` `http.rs` doc de `with_csrf_tokens`).
    pub oauth_csrf: String,
    /// Petición de `/authorize` ya aprobada por el usuario (consentimiento explícito) — se
    /// consume una sola vez (ver el resolver de aprobación en `oauth_route.rs`), igual que la
    /// demo de referencia.
    pub approved_request: Option<String>,
    /// Instante de creación — usado solo por [`sweep_expired`] para expirar sesiones anónimas que
    /// nunca completaron el login. `Instant` (no `SystemTime`) porque esto es estado en memoria,
    /// de un solo proceso, que nunca se serializa ni sobrevive a un reinicio — no hace falta un
    /// tipo de reloj de pared. Un login que completa con éxito sustituye la sesión anónima por
    /// una nueva (ver `oauth_route::login_submit`), así que este campo también se refresca en ese
    /// momento: una sesión ya autenticada recibe otros `SESSION_TTL` completos desde que el login
    /// termina, no desde que empezó la visita anónima a `/login`.
    pub created_at: Instant,
}

pub type LoginSessions = Arc<Mutex<HashMap<String, LoginSession>>>;

/// Tiempo de vida de una sesión de login anónima (sin cookie válida) antes de que
/// [`sweep_expired`] la elimine. Un flujo de login + consentimiento real se completa en segundos;
/// 30 minutos da margen generoso (recarga de página, un usuario distraído, red lenta) sin dejar
/// crecer el mapa indefinidamente — ver el hallazgo de seguridad T11/051 que motivó este límite.
pub const SESSION_TTL: Duration = Duration::from_secs(1800);

/// Tope de sesiones de login simultáneas por instancia/familia. Esto NO es un SaaS multi-tenant
/// con miles de logins concurrentes: es, como mucho, un puñado de miembros de una familia
/// iniciando sesión en su propia instancia. 1000 deja margen de sobra para tráfico legítimo
/// (varios dispositivos, reintentos, varios clientes MCP) mientras sigue acotando la memoria que
/// un atacante sin cookie podría forzar a reservar golpeando `/login` repetidamente.
pub const MAX_SESSIONS_PER_INSTANCE: usize = 1000;

pub fn new_session() -> (String, LoginSession) {
    (
        Uuid::new_v4().to_string(),
        LoginSession {
            identity: None,
            csrf: Uuid::new_v4().to_string(),
            oauth_csrf: Uuid::new_v4().to_string(),
            approved_request: None,
            created_at: Instant::now(),
        },
    )
}

/// Elimina del mapa toda sesión cuya antigüedad (`now - created_at`) sea al menos `ttl`. Recibe
/// `now` como parámetro (en vez de llamar a `Instant::now()` internamente) para que los tests
/// puedan simular el paso del tiempo sin dormir de verdad ni depender de un reloj mockeable —
/// mismo criterio de diseño que separa el cálculo puro de backoff de su uso real en
/// `agent/src/transport/reconnect.rs`. Se espera invocar con el `Mutex` de [`LoginSessions`] ya
/// bloqueado (ver `oauth_route::session_or_create`), así el barrido no necesita tarea de fondo ni
/// temporizador propio: viaja gratis en el mismo lock que ya hace falta para leer/insertar.
pub fn sweep_expired(sessions: &mut HashMap<String, LoginSession>, now: Instant, ttl: Duration) {
    sessions.retain(|_, session| now.saturating_duration_since(session.created_at) < ttl);
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(axum::http::header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|pair| {
            let (key, value) = pair.trim().split_once('=')?;
            (key == name).then(|| value.to_owned())
        })
}

/// Nombre de cookie fijo — el aislamiento entre instancias lo da `Path=/{instance_id}` (ver
/// `oauth_route::session_cookie`), no el nombre.
pub const SESSION_COOKIE_NAME: &str = "mcp_oauth_session";

pub fn session_id(headers: &HeaderMap) -> Option<String> {
    cookie_value(headers, SESSION_COOKIE_NAME)
}

pub fn session_for(headers: &HeaderMap, sessions: &LoginSessions) -> Option<LoginSession> {
    let id = session_id(headers)?;
    sessions.lock().ok()?.get(&id).cloned()
}

/// `oauth_as::ServiceBuilder::with_subject_resolver` solo puede devolver una `String` — esto la
/// construye a partir de la identidad ya resuelta por `/login`. Un fallo de serialización (no
/// debería ocurrir nunca: `Identity` son tres `String` llanas) se trata como "sin sujeto", igual
/// de estricto que el resto de resolvers de este módulo.
pub fn encode_subject(identity: &Identity) -> Option<String> {
    serde_json::to_string(identity).ok()
}

/// Inverso de [`encode_subject`] — usado por el `gate()` de `mcp_route.rs` al introspeccionar un
/// token ya emitido. Un `subject` que no deserializa a [`Identity`] (token de otra build, dato
/// corrupto) se trata como "sin identidad", nunca como un 500: el llamador decide fail-closed.
pub fn decode_identity(subject: &str) -> Option<Identity> {
    serde_json::from_str(subject).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_subject_es_round_trip() {
        let identity = Identity {
            username: "ana".to_string(),
            role: "Admin".to_string(),
            agent_session_token: "token-de-prueba".to_string(),
        };
        let encoded = encode_subject(&identity).unwrap();
        let decoded = decode_identity(&encoded).unwrap();
        assert_eq!(decoded.username, identity.username);
        assert_eq!(decoded.role, identity.role);
        assert_eq!(decoded.agent_session_token, identity.agent_session_token);
    }

    #[test]
    fn decode_identity_rechaza_basura_sin_panic() {
        assert!(decode_identity("no es json").is_none());
        assert!(decode_identity("{}").is_none());
    }

    #[test]
    fn sweep_expired_elimina_sesiones_mas_antiguas_que_el_ttl() {
        let mut sessions = HashMap::new();
        let (id, mut session) = new_session();
        // Simula una sesión anónima creada hace más tiempo que el TTL retrocediendo su
        // `created_at` — así el test no necesita dormir de verdad.
        session.created_at = Instant::now() - Duration::from_secs(10);
        sessions.insert(id.clone(), session);

        sweep_expired(&mut sessions, Instant::now(), Duration::from_secs(5));

        assert!(
            !sessions.contains_key(&id),
            "una sesión más vieja que el TTL debe desaparecer del mapa"
        );
    }

    #[test]
    fn sweep_expired_conserva_sesiones_dentro_del_ttl() {
        let mut sessions = HashMap::new();
        let (id, session) = new_session();
        sessions.insert(id.clone(), session);

        sweep_expired(&mut sessions, Instant::now(), SESSION_TTL);

        assert!(
            sessions.contains_key(&id),
            "una sesión recién creada no debe expirar"
        );
    }

    #[test]
    fn cookie_value_localiza_la_cookie_correcta_entre_varias() {
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            "otra=1; mcp_oauth_session=abc-123; tercera=2"
                .parse()
                .unwrap(),
        );
        assert_eq!(
            cookie_value(&headers, SESSION_COOKIE_NAME),
            Some("abc-123".to_string())
        );
    }
}
