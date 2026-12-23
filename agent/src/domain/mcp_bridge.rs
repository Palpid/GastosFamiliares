//! specs/037-agent-mcp-server (research.md Decisión 4): originalmente un puente HTTP firmado
//! hacia `/internal/keycloak/{ensure-user,set-password,set-enabled}` del `mcp-gateway`, para
//! aprovisionar o bloquear una cuenta de Keycloak al activar/desactivar MCP para un Member.
//!
//! specs/061: ese aprovisionamiento era código muerto desde que specs/048 reescribió el gate de
//! `/mcp` para validación 100% local (sin Keycloak) — se retiró junto con el resto del puente
//! (`ensure_user`/`set_password`/`set_enabled`, el cliente HTTP firmado y `McpBridgeError`; ver
//! `rpc::dispatch::MemberRoute::SetMcpEnabled`/`SetPassword`). Solo sobrevive
//! `derive_control_plane_http_base`, que sigue haciendo falta en `main.rs` para derivar
//! `control_plane_http_base` a partir de `--control-plane` — ese valor sigue viajando hasta
//! `rpc::dispatch::handle_member_route` por compatibilidad de firma, pero ya no lo usa nadie ahí.

/// `wss://host/agent-connect` → `https://host` (mismo servidor Node, mismo puerto — el control
/// plane sirve tanto la ruta de upgrade a WebSocket como el resto de rutas HTTP, ver
/// `worker/src/server/index.ts`). `None` si `control_plane_ws_url` no tiene un esquema `ws`/`wss`
/// reconocible — no debería pasar nunca en producción (viene de `--control-plane`), pero mejor
/// que hacer panic si algún día se invoca con una URL rara en un test o script.
pub(crate) fn derive_control_plane_http_base(control_plane_ws_url: &str) -> Option<String> {
    let without_scheme = if let Some(rest) = control_plane_ws_url.strip_prefix("wss://") {
        format!("https://{rest}")
    } else {
        let rest = control_plane_ws_url.strip_prefix("ws://")?;
        format!("http://{rest}")
    };
    Some(
        without_scheme
            .strip_suffix("/agent-connect")
            .unwrap_or(&without_scheme)
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deriva_https_desde_wss_quitando_agent_connect() {
        assert_eq!(
            derive_control_plane_http_base("wss://gastosfamiliares.example.com/agent-connect"),
            Some("https://gastosfamiliares.example.com".to_string())
        );
    }

    #[test]
    fn deriva_http_desde_ws_en_local() {
        assert_eq!(
            derive_control_plane_http_base("ws://localhost:8787/agent-connect"),
            Some("http://localhost:8787".to_string())
        );
    }

    #[test]
    fn url_sin_esquema_ws_reconocido_devuelve_none() {
        assert_eq!(derive_control_plane_http_base("not-a-url"), None);
    }
}
