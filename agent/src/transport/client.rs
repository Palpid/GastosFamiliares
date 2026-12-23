//! Cliente WebSocket saliente del agente (FR-010, research.md R1). Solo conexión saliente — nunca
//! abre un puerto entrante ni actúa como servidor.
//!
//! Alcance de esta tarea (T013, Foundational): conectar y completar el handshake de autenticación
//! de conexión (FR-002a). La lógica de reconexión con backoff (FR-018) es la Fase 5 (US3, T035) —
//! deliberadamente no incluida aquí para mantener cada tarea en el alcance que le corresponde.

use crate::identity::AgentIdentity;
use crate::rpc::envelope::Envelope;
use crate::transport::handshake::sign_challenge;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

pub type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;
pub type WsSink = SplitSink<WsStream, Message>;
pub type WsSource = SplitStream<WsStream>;

/// Conecta al control plane y completa el handshake de autenticación por reto-respuesta
/// (`contracts/agent-worker-protocol.md` §1). Devuelve el sink/source ya separados, listos para
/// el bucle de mensajes de `main`.
pub async fn connect_and_authenticate(
    control_plane_url: &str,
    identity: &AgentIdentity,
    instance_id: &str,
) -> anyhow::Result<(WsSink, WsSource)> {
    let (ws_stream, _response) = connect_async(control_plane_url).await?;
    let (mut write, mut read) = ws_stream.split();

    // Paso 2 del handshake: espera el AuthChallenge del Worker.
    let nonce_hex = loop {
        match read.next().await {
            Some(Ok(Message::Text(text))) => match serde_json::from_str::<Envelope>(&text) {
                Ok(Envelope::AuthChallenge { nonce }) => break nonce,
                _ => continue, // ignora mensajes que no sean el reto esperado en esta fase
            },
            Some(Ok(_)) => continue,
            Some(Err(e)) => return Err(e.into()),
            None => anyhow::bail!("conexión cerrada antes de recibir el reto de autenticación"),
        }
    };
    let nonce_bytes = hex::decode(&nonce_hex)?;

    // Paso 3: firma el reto y responde con la identidad del agente.
    let signature = sign_challenge(&identity.signing_key, &nonce_bytes, instance_id);
    let response = Envelope::AuthResponse {
        instance_id: instance_id.to_string(),
        public_key: hex::encode(identity.verifying_key().to_bytes()),
        signature: hex::encode(signature.to_bytes()),
        platform: current_platform().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    };
    write
        .send(Message::Text(serde_json::to_string(&response)?))
        .await?;

    Ok((write, read))
}

/// Nombre de plataforma tal como lo espera el panel administrativo (FR-020) — mismos tres
/// valores que `data-model.md` (`AgentConnection.platform`).
fn current_platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        other => other,
    }
}
