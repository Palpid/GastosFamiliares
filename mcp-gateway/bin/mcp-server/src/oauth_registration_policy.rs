//! specs/048-local-oauth21-mcp-activation (T03b-routes): política de DCR (RFC 7591) para el
//! authorization server OAuth 2.1 local — adaptada de
//! `/desarrollo2/pruebas/mcp-oauth-demo/src/registration_policy.rs` (diseño ya validado,
//! `docs/mcp-oauth-implementation.md` checklist "Reuse as design constraints"). Único cambio real
//! respecto a la demo: el scope exacto exigido es `mcp_route::REQUIRED_SCOPE`
//! (`mcp:gastos_familiares`), no `"hello"` — el resto de la política (grants, response_types,
//! auth method, redirect URIs, límite de nombre) es idéntica porque el hilo de amenaza es el
//! mismo: un endpoint de registro abierto a cualquier cliente MCP real (Claude Desktop/Code,
//! etc.), nunca a un operador de confianza.
//!
//! Esta política se construye UNA VEZ POR INSTANCIA (`oauth_route::build_instance_oauth`), así
//! que `approved_attempts` es un techo de por-vida **por instancia/familia**, no por proceso como
//! en la demo (de un solo tenant) — una familia con tráfico de registro no agota el presupuesto
//! de otra.

use std::{
    net::IpAddr,
    sync::atomic::{AtomicUsize, Ordering},
};

use oauth_as::{RegistrationAttempt, RegistrationDecision, RegistrationPolicy};
use url::Url;

use crate::mcp_route::REQUIRED_SCOPE;

pub(crate) struct McpRegistrationPolicy {
    approved_attempts: AtomicUsize,
}

impl McpRegistrationPolicy {
    pub(crate) fn new() -> Self {
        Self {
            approved_attempts: AtomicUsize::new(0),
        }
    }
}

impl RegistrationPolicy for McpRegistrationPolicy {
    fn authorize(&self, attempt: &RegistrationAttempt<'_>) -> RegistrationDecision {
        let metadata = attempt.metadata;
        let grants_are_supported = metadata.grant_types.as_deref().is_none_or(|grants| {
            grants == ["authorization_code"] || grants == ["authorization_code", "refresh_token"]
        });
        let responses_are_code_only = metadata
            .response_types
            .as_deref()
            .is_none_or(|responses| responses == ["code"]);
        let safe_auth_method =
            metadata
                .token_endpoint_auth_method
                .as_deref()
                .is_none_or(|method| {
                    matches!(
                        method,
                        "none" | "client_secret_basic" | "client_secret_post"
                    )
                });
        let safe_redirects = !metadata.redirect_uris.is_empty()
            && metadata.redirect_uris.len() <= 4
            && metadata
                .redirect_uris
                .iter()
                .all(|uri| is_safe_redirect_uri(uri));
        let scope_is_required_scope = metadata.scope.as_deref() == Some(REQUIRED_SCOPE);
        let name_is_bounded = metadata
            .client_name
            .as_deref()
            .is_none_or(|name| !name.is_empty() && name.len() <= 100);

        let reasons = policy_rejection_reasons(
            grants_are_supported,
            responses_are_code_only,
            safe_auth_method,
            safe_redirects,
            scope_is_required_scope,
            name_is_bounded,
        );
        if !reasons.is_empty() {
            if matches!(std::env::var("MCP_LOG_DCR_METADATA").as_deref(), Ok("1")) {
                let values = normalize_metadata_values(
                    metadata.grant_types.as_deref(),
                    metadata.scope.as_deref(),
                );
                tracing::warn!(
                    reason_codes = ?reasons,
                    grant_types = ?values.grant_types,
                    scope = ?values.scope,
                    "registro dinámico de cliente (DCR) denegado por política"
                );
            } else {
                tracing::warn!(
                    reason_codes = ?reasons,
                    "registro dinámico de cliente (DCR) denegado por política"
                );
            }
            return RegistrationDecision::Deny;
        }

        let reserved =
            self.approved_attempts
                .try_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                    (count < 100).then_some(count + 1)
                });
        if reserved.is_ok() {
            RegistrationDecision::Allow
        } else {
            tracing::warn!(
                reason_codes = "registration_lifetime_limit",
                "registro dinámico de cliente (DCR) denegado por política"
            );
            RegistrationDecision::Deny
        }
    }
}

const MAX_DIAGNOSTIC_ITEMS: usize = 8;
const MAX_DIAGNOSTIC_TOKEN_CHARS: usize = 64;

#[derive(Debug)]
struct MetadataDiagnostic {
    grant_types: Option<Vec<String>>,
    scope: Option<Vec<String>>,
}

fn normalize_metadata_values(
    grant_types: Option<&[String]>,
    scope: Option<&str>,
) -> MetadataDiagnostic {
    MetadataDiagnostic {
        grant_types: grant_types.map(|values| bounded_values(values.iter().map(String::as_str))),
        scope: scope.map(|value| bounded_values(value.split_whitespace())),
    }
}

fn bounded_values<'a>(values: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut values = values.peekable();
    let mut bounded = Vec::new();

    for value in values.by_ref().take(MAX_DIAGNOSTIC_ITEMS) {
        bounded.push(bounded_token(value));
    }
    if values.peek().is_some() {
        bounded.push("…".to_owned());
    }
    bounded
}

fn bounded_token(value: &str) -> String {
    let mut chars = value.chars();
    let mut bounded: String = chars.by_ref().take(MAX_DIAGNOSTIC_TOKEN_CHARS).collect();
    if chars.next().is_some() {
        bounded.push('…');
    }
    bounded
}

fn policy_rejection_reasons(
    grants_are_supported: bool,
    responses_are_code_only: bool,
    safe_auth_method: bool,
    safe_redirects: bool,
    scope_is_required_scope: bool,
    name_is_bounded: bool,
) -> Vec<&'static str> {
    [
        (grants_are_supported, "grant_types"),
        (responses_are_code_only, "response_types"),
        (safe_auth_method, "token_endpoint_auth_method"),
        (safe_redirects, "redirect_uris"),
        (scope_is_required_scope, "scope"),
        (name_is_bounded, "client_name"),
    ]
    .into_iter()
    .filter_map(|(valid, code)| (!valid).then_some(code))
    .collect()
}

fn is_safe_redirect_uri(value: &str) -> bool {
    if value.len() > 2048 || value.contains('*') {
        return false;
    }
    let Ok(uri) = Url::parse(value) else {
        return false;
    };
    if !uri.username().is_empty()
        || uri.password().is_some()
        || uri.fragment().is_some()
        || uri.host_str().is_none()
    {
        return false;
    }

    if uri.scheme() == "https" {
        return true;
    }

    uri.scheme() == "http"
        && uri.port().is_some()
        && uri
            .host_str()
            .and_then(|host| {
                host.strip_prefix('[')
                    .and_then(|value| value.strip_suffix(']'))
                    .unwrap_or(host)
                    .parse::<IpAddr>()
                    .ok()
            })
            .is_some_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::{is_safe_redirect_uri, normalize_metadata_values, policy_rejection_reasons};

    #[test]
    fn policy_rejection_reasons_report_each_failed_category() {
        assert_eq!(
            policy_rejection_reasons(false, true, true, true, true, true),
            ["grant_types"]
        );
        assert_eq!(
            policy_rejection_reasons(true, true, true, false, true, false),
            ["redirect_uris", "client_name"]
        );
    }

    #[test]
    fn metadata_diagnostic_is_bounded_and_control_safe() {
        let long_token = "x".repeat(200);
        let grants = vec![
            "authorization_code".to_owned(),
            format!("bad\n{long_token}"),
        ];
        let scope = format!("mcp:gastos_familiares\topenid\n{}", "y".repeat(200));

        let diagnostic = normalize_metadata_values(Some(&grants), Some(&scope));
        let rendered = format!("{diagnostic:?}");

        assert_eq!(
            diagnostic.grant_types.as_ref().unwrap()[0],
            "authorization_code"
        );
        assert!(!rendered.contains('\n'));
        assert!(!rendered.contains('\r'));
        assert!(rendered.len() <= 1200);
    }

    #[test]
    fn redirect_allowlist_accepts_https_and_loopback_literals_only() {
        assert!(is_safe_redirect_uri("https://client.example/callback"));
        assert!(is_safe_redirect_uri("http://127.0.0.1:49152/callback"));
        assert!(is_safe_redirect_uri("http://[::1]:49152/callback"));
        assert!(!is_safe_redirect_uri("http://client.example/callback"));
        assert!(!is_safe_redirect_uri("http://localhost:49152/callback"));
        assert!(!is_safe_redirect_uri("javascript:alert(1)"));
        assert!(!is_safe_redirect_uri("https://*.example/callback"));
        assert!(!is_safe_redirect_uri(
            "https://user@client.example/callback"
        ));
        assert!(!is_safe_redirect_uri(
            "https://client.example/callback#fragment"
        ));
    }
}
