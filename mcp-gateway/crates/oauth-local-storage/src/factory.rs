//! Apertura de la base de datos compartida y construcción de los `Storage` por instancia.

use std::path::Path;
use std::sync::{Arc, Mutex};

use oauth_as::StorageError;
use rusqlite::Connection;

use crate::schema;
use crate::storage::SqliteStorage;

/// Nombre de fichero por defecto, bajo el directorio de datos que el host (bin/mcp-server, T03c)
/// decida — mismo criterio de nombrado que `agent/src/main.rs:76` (`gastos-agent.sqlite`): un
/// nombre propio del proceso que lo escribe, no genérico.
pub const DEFAULT_FILE_NAME: &str = "mcp-gateway-oauth-as.sqlite";

/// Punto de entrada: abre (o crea) la base de datos SQLite compartida por **todas** las
/// instancias/familias de este proceso y aplica el esquema. Un solo fichero, particionado por
/// columna `instance_id` — ver el porqué en `schema` — en vez de un fichero por instancia, porque
/// `mcp-gateway` ya es un único proceso que enruta todas las familias por `{instance_id}` en la
/// URL (`bin/mcp-server/src/mcp_route.rs`), no un proceso por familia.
///
/// Este crate no lee variables de entorno por sí mismo (fuera de su alcance: la ruta la decide el
/// host en T03c). El criterio ya existente en `mcp-gateway` para "dónde vive mi propio estado
/// local" es `MCP_DCR_DIR` (`bin/mcp-server/src/main.rs:137`, hoy usado por
/// `mcp-auth::dcr::DcrPersistence` para su fichero de registro DCR contra Keycloak); T03c debería
/// introducir una variable hermana — p.ej. `MCP_OAUTH_DATA_DIR` (por defecto `.`, mismo patrón) —
/// y pasar `<ese_dir>/mcp-gateway-oauth-as.sqlite` (o [`DEFAULT_FILE_NAME`]) a [`open`].
pub struct SqliteStorageFactory {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteStorageFactory {
    /// Abre (o crea) el fichero en `db_path` y aplica el esquema.
    pub fn open(db_path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let conn = Connection::open(db_path)?;
        schema::init(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Variante en memoria — pensada para tests (incluido el arnés de conformidad, que exige una
    /// factoría capaz de devolver un store nuevo y vacío en cada llamada).
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        schema::init(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Construye el `Storage` de una instancia/familia concreta, compartiendo la misma conexión
    /// (y por tanto el mismo `Mutex` de serialización) que cualquier otra instancia abierta desde
    /// esta factoría. El aislamiento entre instancias lo da que `instance_id` queda fijado aquí,
    /// en construcción — nunca llega como parámetro reescribible desde una petición HTTP.
    pub fn for_instance(&self, instance_id: impl Into<String>) -> SqliteStorage {
        SqliteStorage::new(Arc::clone(&self.conn), instance_id.into())
    }

    /// Purga registros caducados de **todas** las instancias en un único barrido. `sweep_expired`
    /// del trait `Storage` (`store.rs:1345`) no recibe `instance_id` — es una obligación del host,
    /// "una tarea por proceso" según su propia doc — y como aquí todas las instancias comparten un
    /// único fichero, un barrido por instancia duplicaría trabajo sin motivo: esta es la variante
    /// que T03c debería enganchar al temporizador único del proceso, en vez de iterar
    /// `for_instance(..).sweep_expired(..)` una vez por familia activa.
    pub async fn sweep_expired_all_instances(
        &self,
        now: std::time::SystemTime,
    ) -> Result<u64, StorageError> {
        let now_ns = crate::time::to_nanos(now)?;
        let conn = Arc::clone(&self.conn);
        crate::storage::run_blocking(conn, move |conn| {
            let tx = conn.transaction().map_err(crate::storage::sqlite_err)?;
            let mut removed: u64 = 0;
            removed += tx
                .execute(
                    "DELETE FROM oauth_device_grants WHERE expires_at_ns <= ?1",
                    rusqlite::params![now_ns],
                )
                .map_err(crate::storage::sqlite_err)? as u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_authorization_codes WHERE expires_at_ns <= ?1",
                    rusqlite::params![now_ns],
                )
                .map_err(crate::storage::sqlite_err)? as u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_tokens WHERE expires_at_ns <= ?1",
                    rusqlite::params![now_ns],
                )
                .map_err(crate::storage::sqlite_err)? as u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_refresh_tokens WHERE expires_at_ns IS NOT NULL AND expires_at_ns <= ?1",
                    rusqlite::params![now_ns],
                )
                .map_err(crate::storage::sqlite_err)? as u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_barriers WHERE until_ns <= ?1",
                    rusqlite::params![now_ns],
                )
                .map_err(crate::storage::sqlite_err)? as u64;
            tx.commit().map_err(crate::storage::sqlite_err)?;
            Ok(removed)
        })
        .await
    }
}
