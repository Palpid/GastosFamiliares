//! Heartbeat periódico del agente hacia el control plane (`contracts/agent-worker-protocol.md` §3).
//!
//! Mantiene viva la conexión y permite detectar caídas antes de que expire cualquier timeout TCP
//! del sistema operativo o de un proxy intermedio — sin esto, una conexión "a medio cerrar" podría
//! tardar minutos en notarse. El Worker simplemente ecoa el heartbeat (`worker/src/registry.ts`).

use std::time::Duration;

/// Frecuencia de envío — suficientemente frecuente para detectar caídas con margen respecto al
/// objetivo de reconexión de FR-018/SC-008 (≤30s), sin generar tráfico innecesario.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(15);
