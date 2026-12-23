//! Agente local de GastosFamiliares (specs/017-remote-local-agent) — binario único, sin runtimes
//! externos (FR-015). Fases implementadas: Setup + Foundational + US1 (login remoto cifrado) +
//! US2/US3 (multiplataforma, reconexión) + US4 (despacho genérico, una capacidad de referencia).
//! El port de las 15 capacidades de negocio restantes (FR-023) queda para rondas futuras — ver la
//! "Nota de alcance" en `tasks.md` y `domain/mod.rs`.

mod auth;
mod crypto;
mod domain;
mod identity;
mod rpc;
mod storage;
mod telegram;
mod transport;

use std::collections::HashMap;
use std::path::PathBuf;

use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tracing_subscriber::EnvFilter;
use x25519_dalek::PublicKey;

use crate::auth::session::SessionSigner;
use crate::crypto::handshake::EphemeralKeyExchange;
use crate::crypto::payload::SessionCipher;
use crate::identity::AgentIdentity;
use crate::rpc::envelope::Envelope;

/// Default del control plane, fijado en tiempo de compilación con `GASTOS_DEFAULT_CONTROL_PLANE`.
/// Sin esa variable queda un placeholder local que no apunta a ningún servicio real.
const DEFAULT_CONTROL_PLANE: &str = match option_env!("GASTOS_DEFAULT_CONTROL_PLANE") {
    Some(url) if !url.is_empty() => url,
    _ => "ws://localhost:8787/agent-connect",
};

#[derive(Parser, Debug)]
#[command(
    name = "gastos-agent",
    about = "Agente local de GastosFamiliares (specs/017-remote-local-agent)"
)]
struct Args {
    /// URL del control plane, p. ej. ws://localhost:8787/agent-connect. Orden de precedencia:
    /// flag `--control-plane`, variable `GASTOS_CONTROL_PLANE_URL` y, por último, el valor
    /// incrustado al compilar con `GASTOS_DEFAULT_CONTROL_PLANE` (`DEFAULT_CONTROL_PLANE`).
    #[arg(long, env = "GASTOS_CONTROL_PLANE_URL", default_value = DEFAULT_CONTROL_PLANE)]
    control_plane: String,

    /// Directorio de datos local (identidad, base de datos, secreto de sesión)
    #[arg(long, default_value = "./data")]
    data_dir: PathBuf,

    /// Contraseña inicial del usuario admin si aún no existe — mismo fallback que
    /// `Admin:InitialPassword` en el sistema .NET actual (D013), por defecto "admin123"
    #[arg(long)]
    initial_admin_password: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    std::fs::create_dir_all(&args.data_dir)?;

    // --- Identidad y arranque local (T008, T009, T016 seed) ---
    let identity = AgentIdentity::load_or_generate(&args.data_dir.join("identity.key"))?;
    let session_secret = identity::load_or_generate_secret(&args.data_dir.join("session.key"))?;
    let instance_id = identity::instance_id::derive_instance_id(&identity);

    tracing::info!(instance_id = %instance_id, "Identidad de agente lista");
    println!("InstanceId: {instance_id}");

    let db_path = args.data_dir.join("gastos-agent.sqlite");
    let conn = storage::open(&db_path)?;
    let initial_password = args.initial_admin_password.as_deref().unwrap_or("admin123");
    storage::seed_admin_if_empty(&conn, initial_password)?;
    // specs/027-agent-seed-data + 065-seed-options: semilla base (categorías, artículos genéricos,
    // equivalencias, prompts MCP) — siempre después del admin. Los datos de demostración
    // (miembros, bancos, proveedores, tickets) solo se cargan bajo demanda.
    storage::seed_data::seed_base_if_empty(&conn)?;

    let session_signer = SessionSigner::new(&session_secret);

    // --- Generación automática de gastos periódicos (specs/023-agent-periodic-expenses T007) ---
    // Tarea independiente de la conexión con el control plane: abre su propia conexión SQLite
    // (research.md R1 de esa spec) y corre indefinidamente, cada hora, mientras el proceso viva.
    tokio::spawn(domain::periodic_expenses::run_hourly_loop(db_path.clone()));

    // --- Copia de seguridad automática diaria (specs/028-agent-backups T010) ---
    tokio::spawn(domain::backups::run_daily_loop(args.data_dir.clone()));

    // --- Bot de Telegram (specs/032-agent-telegram-bot) --- long-polling, en pausa si no hay
    // Telegram:BotToken configurado (mismo criterio "nunca falla al arrancar" que specs/015).
    tokio::spawn(telegram::poller::run_polling_loop(args.data_dir.clone()));

    // --- Bucle de conexión con reconexión automática (FR-018, T035) ---
    // Nunca sale por un fallo de conexión: cada caída se registra y se reintenta con backoff
    // exponencial (T035), en vez de terminar el proceso (comportamiento observado y corregido
    // durante la validación manual de la Fase 3 — antes, una caída de red mataba el agente).
    let mut backoff = transport::reconnect::ReconnectBackoff::new();
    loop {
        match run_connection(
            &args.control_plane,
            &identity,
            &instance_id,
            &conn,
            &args.data_dir,
            &session_signer,
            &mut backoff,
        )
        .await
        {
            Ok(()) => {
                tracing::warn!(
                    "Conexión finalizada limpiamente por el control plane; reintentando..."
                );
            }
            Err(e) => {
                tracing::warn!(error = %e, "Conexión perdida; reintentando...");
            }
        }

        let delay = backoff.next_delay();
        tracing::info!(
            delay_secs = delay.as_secs(),
            "Esperando antes de reconectar..."
        );
        tokio::time::sleep(delay).await;
    }
}

/// Conecta, autentica y sirve una única conexión hasta que se corta (por error o por cierre
/// limpio del otro extremo). El llamador (`main`) decide qué hacer con el resultado —
/// normalmente, reintentar (T035).
///
/// La lectura y la escritura del socket viven en tareas dedicadas (`reader_task`/`writer_task`):
/// el bucle principal solo recibe envelopes ya decodificados por `envelope_rx` y emite por
/// `outbound_tx`, sin poseer el socket directamente.
#[allow(clippy::too_many_lines)]
async fn run_connection(
    control_plane: &str,
    identity: &AgentIdentity,
    instance_id: &str,
    conn: &rusqlite::Connection,
    data_dir: &std::path::Path,
    session_signer: &SessionSigner,
    backoff: &mut transport::reconnect::ReconnectBackoff,
) -> anyhow::Result<()> {
    tracing::info!(control_plane = %control_plane, "Conectando al control plane...");
    let (write, read) =
        transport::client::connect_and_authenticate(control_plane, identity, instance_id).await?;
    tracing::info!("Autenticado ante el control plane");
    backoff.reset(); // conexión estable — el próximo fallo reintenta rápido, no arrastra el backoff previo

    // specs/037-agent-mcp-server (T009/T010/T011): se calcula una vez por conexión, no en cada
    // llamada de `dispatch` — `control_plane` no cambia mientras dure esta conexión.
    let control_plane_http_base = domain::mcp_bridge::derive_control_plane_http_base(control_plane);
    if control_plane_http_base.is_none() {
        tracing::warn!(
            control_plane,
            "No se pudo derivar la URL HTTP del control plane a partir de --control-plane; \
             activar/desactivar MCP funcionará localmente pero no se aprovisionará en Keycloak"
        );
    }

    // Cifradores de sesión activos, uno por sesión de navegador conectada (T020, T021) —
    // multiplexados sobre esta única conexión de agente.
    let mut session_ciphers: HashMap<String, SessionCipher> = HashMap::new();

    // --- Tarea de escritura dedicada (ver doc de función) ---
    let (outbound_tx, mut outbound_rx) = mpsc::unbounded_channel::<Message>();
    let writer_task = tokio::spawn(async move {
        let mut write = write;
        while let Some(msg) = outbound_rx.recv().await {
            if write.send(msg).await.is_err() {
                break;
            }
        }
    });

    // --- Tarea de lectura dedicada (ver doc de función) ---
    let (envelope_tx, mut envelope_rx) = mpsc::unbounded_channel::<Envelope>();
    let reader_task = tokio::spawn(async move {
        let mut read = read;
        loop {
            let Some(msg) = read.next().await else { break };
            let Ok(msg) = msg else { break };
            let Message::Text(text) = msg else { continue };
            let Ok(envelope) = serde_json::from_str::<Envelope>(&text) else {
                tracing::warn!(raw = %text, "Mensaje no reconocido, ignorado");
                continue;
            };

            if envelope_tx.send(envelope).is_err() {
                break;
            }
        }
    });

    // Heartbeat periódico (T036, FR-018): detecta conexiones "a medio cerrar" sin esperar a un
    // timeout TCP del sistema operativo.
    let mut heartbeat_interval = tokio::time::interval(transport::heartbeat::HEARTBEAT_INTERVAL);
    heartbeat_interval.tick().await; // el primer tick es inmediato; se descarta

    let result: anyhow::Result<()> = async {
        loop {
            tokio::select! {
                _ = heartbeat_interval.tick() => {
                    let text = serde_json::to_string(&Envelope::Heartbeat)?;
                    outbound_tx.send(Message::Text(text))
                        .map_err(|_| anyhow::anyhow!("el canal de escritura del control plane se cerró"))?;
                }
                envelope = envelope_rx.recv() => {
                    let Some(envelope) = envelope else {
                        anyhow::bail!("el control plane cerró la conexión");
                    };

                    match envelope {
                        Envelope::SessionInit { session_id, instance_id: target, browser_ephemeral_pubkey } => {
                            if target != instance_id {
                                tracing::warn!("SessionInit con instance_id inesperado descartado (FR-013)");
                                continue;
                            }
                            match establish_session(&browser_ephemeral_pubkey) {
                                Ok((cipher, agent_pubkey_hex)) => {
                                    session_ciphers.insert(session_id.clone(), cipher);
                                    let ack = Envelope::SessionInitAck { session_id, agent_ephemeral_pubkey: agent_pubkey_hex };
                                    let text = serde_json::to_string(&ack)?;
                                    outbound_tx.send(Message::Text(text))
                                        .map_err(|_| anyhow::anyhow!("el canal de escritura del control plane se cerró"))?;
                                }
                                Err(e) => {
                                    tracing::warn!(error = %e, "No se pudo establecer la sesión cifrada");
                                }
                            }
                        }

                        Envelope::RpcRequest { request_id, session_id, instance_id: target, operation, payload, .. } => {
                            if target != instance_id {
                                tracing::warn!("RpcRequest con instance_id inesperado descartado (FR-013)");
                                continue;
                            }

                            let (status, body) = match session_ciphers.get(&session_id) {
                                Some(cipher) => {
                                    rpc::dispatch::dispatch(
                                        conn,
                                        data_dir,
                                        session_signer,
                                        cipher,
                                        &operation,
                                        &payload,
                                        identity,
                                        instance_id,
                                        control_plane_http_base.as_deref(),
                                    )
                                    .await
                                }
                                None => (400, String::new()),
                            };

                            let response = Envelope::RpcResponse { request_id, session_id, instance_id: target, status, payload: body };
                            let text = serde_json::to_string(&response)?;
                            outbound_tx.send(Message::Text(text))
                                .map_err(|_| anyhow::anyhow!("el canal de escritura del control plane se cerró"))?;
                        }

                        Envelope::Heartbeat => {
                            // specs/034-agent-self-hosted-control-plane: bug real encontrado
                            // validando el port del control plane — responder aquí con OTRO
                            // heartbeat creaba un ping-pong infinito con el eco simétrico del lado
                            // servidor (`worker/src/registry.ts`/`server/registry.ts`), generando
                            // tráfico sin límite (causa real, con evidencia, del incidente de cuota
                            // de Durable Objects que motivó esta spec). El heartbeat es
                            // agente→servidor, de un solo sentido — detectar una conexión a medio
                            // cerrar no requiere respuesta, solo que el envío/la lectura fallen.
                        }

                        Envelope::AuthChallenge { .. } | Envelope::AuthResponse { .. } => {
                            // Solo relevantes durante el handshake inicial (ya completado antes de este bucle).
                        }
                        Envelope::SessionInitAck { .. } | Envelope::RpcResponse { .. } | Envelope::Error { .. } => {
                            // Mensajes que el agente solo emite, no espera recibir del Worker en este flujo.
                        }
                    }
                }
            }
        }
    }
    .await;

    // La tarea de lectura/escritura ya no tiene sentido una vez decidimos terminar esta conexión
    // (reintentar abrirá una nueva, con sus propias tareas) — evita dejarlas huérfanas.
    reader_task.abort();
    writer_task.abort();

    result
}

/// Completa el lado agente del intercambio ECDH por sesión de navegador (FR-021a) y devuelve el
/// `SessionCipher` listo para cifrar/descifrar el payload de esa sesión, junto con la clave
/// pública efímera del agente (a enviar en el `SessionInitAck`).
fn establish_session(
    browser_ephemeral_pubkey_hex: &str,
) -> anyhow::Result<(SessionCipher, String)> {
    let browser_pubkey_bytes: [u8; 32] = hex::decode(browser_ephemeral_pubkey_hex)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("clave pública efímera del navegador con tamaño inválido"))?;
    let browser_pubkey = PublicKey::from(browser_pubkey_bytes);

    let agent_exchange = EphemeralKeyExchange::generate();
    let agent_pubkey_hex = hex::encode(agent_exchange.public_key.as_bytes());
    let session_key = agent_exchange.derive_session_key(&browser_pubkey);

    Ok((SessionCipher::new(&session_key), agent_pubkey_hex))
}

// El despacho de operaciones (login, listado de tickets, ...) vive en `rpc::dispatch::dispatch`
// (T041) — `main.rs` solo orquesta la conexión y el cifrado por sesión, no conoce el contenido
// de negocio de ninguna operación (mismo principio de separación que la arquitectura hexagonal
// del sistema .NET, Principio I de la constitución).
