//! Conversión `SystemTime` <-> nanosegundos-desde-epoch, para las columnas que SQLite necesita
//! comparar en `WHERE` (expiries, barreras) sin deserializar el JSON completo de cada fila.
//!
//! El valor con precisión real (incluida la que estas columnas redondean) vive en el blob JSON de
//! cada registro — `serde` serializa `SystemTime` con su propia precisión de nanosegundo, así que
//! estas columnas son un *índice* derivado para `WHERE`, nunca la fuente de verdad del campo.

use oauth_as::StorageError;
use std::time::{SystemTime, UNIX_EPOCH};

/// `i64` nanosegundos desde epoch. Cabe hasta el año 2262 — muy por encima de cualquier
/// caducidad real que este servidor vaya a emitir — y falla explícitamente (nunca trunca en
/// silencio) si alguna vez no cupiera, porque una caducidad que se guarda truncada podría leerse
/// más corta o más larga de lo real según el truncamiento, y ninguna de las dos direcciones es
/// segura para un control de acceso.
pub fn to_nanos(t: SystemTime) -> Result<i64, StorageError> {
    let dur = t
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StorageError::new("instante anterior al epoch Unix; no representable"))?;
    i64::try_from(dur.as_nanos())
        .map_err(|_| StorageError::new("instante demasiado lejano en el futuro para representar"))
}
