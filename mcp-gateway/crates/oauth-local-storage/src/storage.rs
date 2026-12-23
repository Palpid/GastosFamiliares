//! `impl Storage for SqliteStorage` — ver `oauth_as::store` (vendorizado en
//! `~/.cargo/registry/.../oauth-as-1.0.0/src/store.rs`) para el contrato completo de cada método;
//! los comentarios de aquí solo explican las decisiones de este `impl`, no repiten esa doc.
//!
//! # Por qué un único `Mutex<Connection>` en vez de un pool
//!
//! El propio arnés de conformidad (`storage_conformance.rs`, doc del módulo) es explícito sobre
//! el límite de lo que puede probar: "si la atomicidad de un store viene de un lock local al
//! proceso en vez de la BASE DE DATOS..., este arnés no te lo va a decir — ejecútalo contra el
//! store tal y como se despliega". `mcp-gateway` se despliega como **un solo proceso** (no hay
//! varios nodos compartiendo este fichero SQLite — a diferencia de Postgres, que es justo el caso
//! para el que existe `oauth-as-postgres`), así que un `Mutex` que serializa cada operación de
//! almacenamiento es, aquí, una implementación REAL de la atomicidad que el trait exige, no una
//! aproximación que solo parece atómica en un test de un solo proceso: no hay un segundo proceso
//! con el que competir. `MemoryStorage`, la implementación de referencia del propio crate, hace
//! exactamente esto (`Mutex<MemoryInner>`); la diferencia aquí es que las filas sobreviven a un
//! reinicio del proceso porque viven en el fichero `.sqlite`, no en un `HashMap` en memoria.
//!
//! Cada método de este `impl` mueve su trabajo a `spawn_blocking` (rusqlite es síncrono) y
//! adquiere el `Mutex` DENTRO de esa tarea bloqueante — nunca se mantiene el lock a través de un
//! punto `.await`, así que no hay riesgo de bloquear el runtime de tokio con el lock tomado.
//! Adquirir el lock y hacer todo el trabajo (lectura+comparación+escritura, o la cascada
//! completa de un `delete_client`) en una misma sección crítica es precisamente lo que hace que
//! la comprobación y la escritura sean "un solo paso atómico", tal y como exige el contrato del
//! trait para `compare_and_swap_*`, `put_token`/`put_refresh_token` (barrera) y `rotate_refresh_token`.

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use oauth_as::{
    AuthorizationCodeRecord, AuthorizationCodeState, Client, ClientId, DeviceGrant,
    DeviceGrantState, IssuedToken, RefreshTokenRecord, RevocationWindow, Storage, StorageError,
    WriteOutcome,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::time::to_nanos;

/// `Storage` de `oauth-as` para UNA instancia/familia concreta, respaldado por SQLite. Se
/// construye siempre a través de [`crate::SqliteStorageFactory::for_instance`] — nunca
/// directamente — para que `instance_id` quede fijado en construcción y no sea un parámetro que
/// un caller pudiera pasar equivocado. Ver `crate::schema` para el porqué del particionado.
pub struct SqliteStorage {
    conn: Arc<Mutex<Connection>>,
    instance_id: String,
}

impl SqliteStorage {
    pub(crate) fn new(conn: Arc<Mutex<Connection>>, instance_id: String) -> Self {
        Self { conn, instance_id }
    }
}

/// Ejecuta `f` en el pool bloqueante de tokio, con el `Mutex` tomado durante toda su duración.
/// Ver la doc del módulo para por qué esto basta como sección crítica atómica en un despliegue de
/// un solo proceso.
pub(crate) async fn run_blocking<T, F>(
    conn: Arc<Mutex<Connection>>,
    f: F,
) -> Result<T, StorageError>
where
    F: FnOnce(&mut Connection) -> Result<T, StorageError> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        // Mutex envenenado por un panic anterior: igual que `MemoryStorage::lock`
        // (oauth-as store.rs) seguimos con el guard recuperado en vez de propagar — lo que
        // guarda son filas ya comprometidas por SQLite (o nunca comprometidas, si el panic
        // interrumpió una transacción sin `commit`), nunca un `HashMap` a medio mutar.
        let mut guard = conn.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    })
    .await
    .map_err(|e| StorageError::new(format!("tarea de SQLite interrumpida (panic): {e}")))?
}

pub(crate) fn sqlite_err(e: rusqlite::Error) -> StorageError {
    StorageError::new(format!("sqlite: {e}"))
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, StorageError> {
    serde_json::to_string(v).map_err(|e| StorageError::new(format!("serializando registro: {e}")))
}

fn from_json<T: serde::de::DeserializeOwned>(s: &str) -> Result<T, StorageError> {
    serde_json::from_str(s).map_err(|e| StorageError::new(format!("deserializando registro: {e}")))
}

/// Mismo requisito que `oauth_as::store::reject_empty_scope` (privado en ese crate): una barrera
/// de revocación nombra una identidad, y la cadena vacía no nombra ninguna. Replicado aquí porque
/// el original no es `pub`.
fn reject_empty_scope(what: &str, value: &str) -> Result<(), StorageError> {
    if value.is_empty() {
        return Err(StorageError::new(format!(
            "una revocación necesita un {what} no vacío; la cadena vacía no nombra una identidad \
             sobre la que registrar una barrera"
        )));
    }
    Ok(())
}

/// Registra (o amplía) una barrera, fusionando con cualquiera ya registrada para el mismo
/// `(scope_kind, scope_key)`: `recorded_at` avanza al más reciente y `until` al más lejano — una
/// segunda revocación del mismo ámbito nunca debe acortar la protección de la primera. Mismo
/// `MAX()` que `BarrierTimes::merge` hace en Rust, expresado aquí como `ON CONFLICT ... DO UPDATE`
/// porque toda la operación ya vive dentro de la transacción/lock de la llamada que la invoca.
fn record_barrier(
    conn: &Connection,
    instance_id: &str,
    scope_kind: &str,
    scope_key: &str,
    recorded_at_ns: i64,
    until_ns: i64,
) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO oauth_barriers (instance_id, scope_kind, scope_key, recorded_at_ns, until_ns)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(instance_id, scope_kind, scope_key) DO UPDATE SET
            recorded_at_ns = MAX(recorded_at_ns, excluded.recorded_at_ns),
            until_ns = MAX(until_ns, excluded.until_ns)",
        params![instance_id, scope_kind, scope_key, recorded_at_ns, until_ns],
    )
    .map_err(sqlite_err)?;
    Ok(())
}

/// El predicado de resurrección (ver `store.rs`, sección "A WRITE MUST NOT RESURRECT..."), para
/// las únicas dos barreras que este crate llega a registrar (`client`, `family` — nunca
/// `consent`: ver Cargo.toml, el feature `consent` no está habilitado y por tanto
/// `revoke_consent` no existe en el trait, así que nada en este `impl` construye jamás un ámbito
/// de consentimiento).
///
/// Igual que `MemoryInner::is_revoked`: el ámbito `client` refusa si el grant es anterior o igual
/// a `recorded_at` (empates refusan) O SI EL CLIENTE YA NO EXISTE — esto último es necesario
/// aunque no sea obvio por el nombre del método: `delete_client` borra la fila del cliente Y
/// registra la barrera en el mismo paso, así que un cliente ausente CON una barrera de client
/// viva es, sin excepción, un cliente borrado cuya reprovisión (si la hubo) también habría vuelto
/// a escribir la fila — su ausencia prueba que no ha sido reprovisto todavía. El ámbito `family`
/// refusa incondicionalmente si existe, sin comparar instantes (ver store.rs: la rotación legítima
/// emite registros nuevos DENTRO de una familia existente, así que comparar aquí admitiría
/// exactamente la escritura que esta barrera existe para refusar).
fn is_revoked(
    conn: &Connection,
    instance_id: &str,
    client_id: &str,
    family_id: Option<&str>,
    grant_established_ns: i64,
) -> Result<bool, StorageError> {
    let client_barrier: Option<i64> = conn
        .query_row(
            "SELECT recorded_at_ns FROM oauth_barriers \
             WHERE instance_id = ?1 AND scope_kind = 'client' AND scope_key = ?2",
            params![instance_id, client_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(sqlite_err)?;
    if let Some(recorded_at_ns) = client_barrier {
        let client_exists: bool = conn
            .query_row(
                "SELECT 1 FROM oauth_clients WHERE instance_id = ?1 AND client_id = ?2",
                params![instance_id, client_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(sqlite_err)?
            .unwrap_or(false);
        if grant_established_ns <= recorded_at_ns || !client_exists {
            return Ok(true);
        }
    }
    if let Some(family_id) = family_id {
        let family_barrier_exists: bool = conn
            .query_row(
                "SELECT 1 FROM oauth_barriers \
                 WHERE instance_id = ?1 AND scope_kind = 'family' AND scope_key = ?2",
                params![instance_id, family_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(sqlite_err)?
            .unwrap_or(false);
        if family_barrier_exists {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Upsert compartido por `put_refresh_token` y `rotate_refresh_token` (que escribe DOS registros
/// de refresh token — el `spent` y, si lo hay, el `next` — con la misma forma de escritura).
fn upsert_refresh_token(
    conn: &Connection,
    instance_id: &str,
    record: &RefreshTokenRecord,
) -> Result<(), StorageError> {
    let expires_at_ns = record.expires_at.map(to_nanos).transpose()?;
    let data = to_json(record)?;
    conn.execute(
        "INSERT INTO oauth_refresh_tokens \
            (instance_id, refresh_token, client_id, family_id, expires_at_ns, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(instance_id, refresh_token) DO UPDATE SET
            client_id = excluded.client_id,
            family_id = excluded.family_id,
            expires_at_ns = excluded.expires_at_ns,
            data = excluded.data",
        params![
            instance_id,
            record.refresh_token,
            record.client_id.as_str(),
            record.family_id,
            expires_at_ns,
            data
        ],
    )
    .map_err(sqlite_err)?;
    Ok(())
}

impl Storage for SqliteStorage {
    async fn get_client(&self, client_id: &ClientId) -> Result<Option<Arc<Client>>, StorageError> {
        let instance_id = self.instance_id.clone();
        let client_id = client_id.as_str().to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let data: Option<String> = conn
                .query_row(
                    "SELECT data FROM oauth_clients WHERE instance_id = ?1 AND client_id = ?2",
                    params![instance_id, client_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json::<Client>(&d).map(Arc::new))
                .transpose()
        })
        .await
    }

    async fn put_client(&self, client: Client) -> Result<(), StorageError> {
        let instance_id = self.instance_id.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let client_id = client.client_id.as_str().to_string();
            let data = to_json(&client)?;
            conn.execute(
                "INSERT INTO oauth_clients (instance_id, client_id, data) VALUES (?1, ?2, ?3)
                 ON CONFLICT(instance_id, client_id) DO UPDATE SET data = excluded.data",
                params![instance_id, client_id, data],
            )
            .map_err(sqlite_err)?;
            Ok(())
        })
        .await
    }

    async fn compare_and_swap_client(
        &self,
        expected: &Client,
        updated: Client,
    ) -> Result<bool, StorageError> {
        let instance_id = self.instance_id.clone();
        let expected = expected.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let client_id = updated.client_id.as_str().to_string();
            let current: Option<String> = tx
                .query_row(
                    "SELECT data FROM oauth_clients WHERE instance_id = ?1 AND client_id = ?2",
                    params![instance_id, client_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            let current: Option<Client> = current.map(|d| from_json(&d)).transpose()?;
            // Ausente (borrado) o cambiado (una actualización concurrente llegó antes). Ambos
            // refusan, y la ausencia es el caso que importa: un upsert aquí devolvería viva una
            // registración borrada, con su credencial y su `registration_access_token_hash` viejos.
            match &current {
                Some(c) if *c == expected => {}
                _ => return Ok(false),
            }
            let data = to_json(&updated)?;
            let rows = tx
                .execute(
                    "UPDATE oauth_clients SET data = ?3 WHERE instance_id = ?1 AND client_id = ?2",
                    params![instance_id, client_id, data],
                )
                .map_err(sqlite_err)?;
            tx.commit().map_err(sqlite_err)?;
            Ok(rows > 0)
        })
        .await
    }

    async fn delete_client(
        &self,
        client_id: &ClientId,
        window: RevocationWindow,
    ) -> Result<bool, StorageError> {
        // Antes de tocar nada, para que un refuso deje el store intacto en vez de a medio
        // cascadear (ver store.rs: así se descubrió la divergencia entre los dos backends propios
        // del crate).
        reject_empty_scope("client_id", client_id.as_str())?;
        let instance_id = self.instance_id.clone();
        let client_id = client_id.as_str().to_string();
        let recorded_at_ns = to_nanos(window.recorded_at)?;
        let until_ns = to_nanos(window.until)?;
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let existed = tx
                .execute(
                    "DELETE FROM oauth_clients WHERE instance_id = ?1 AND client_id = ?2",
                    params![instance_id, client_id],
                )
                .map_err(sqlite_err)?
                > 0;
            // La barrera se registra SIEMPRE, incluso si `existed` es `false`: un cliente borrado
            // dos veces, o borrado mientras una primera emisión sigue en vuelo, es un cliente cuyas
            // emisiones en vuelo siguen necesitando ser refusadas (ver store.rs).
            record_barrier(
                &tx,
                &instance_id,
                "client",
                &client_id,
                recorded_at_ns,
                until_ns,
            )?;
            // Todo lo que la registración emitió va con ella (ver store.rs, lista de 6 tipos —
            // aquí solo 4: tokens/refresh/codes/device_grants, porque `consent`/`par` no están
            // habilitados y sus dos tipos no existen en este build; ver Cargo.toml).
            tx.execute(
                "DELETE FROM oauth_tokens WHERE instance_id = ?1 AND client_id = ?2",
                params![instance_id, client_id],
            )
            .map_err(sqlite_err)?;
            tx.execute(
                "DELETE FROM oauth_refresh_tokens WHERE instance_id = ?1 AND client_id = ?2",
                params![instance_id, client_id],
            )
            .map_err(sqlite_err)?;
            tx.execute(
                "DELETE FROM oauth_authorization_codes WHERE instance_id = ?1 AND client_id = ?2",
                params![instance_id, client_id],
            )
            .map_err(sqlite_err)?;
            // Borra también el índice de user_code: es la misma fila, ver `crate::schema`.
            tx.execute(
                "DELETE FROM oauth_device_grants WHERE instance_id = ?1 AND client_id = ?2",
                params![instance_id, client_id],
            )
            .map_err(sqlite_err)?;
            tx.commit().map_err(sqlite_err)?;
            Ok(existed)
        })
        .await
    }

    async fn put_device_grant(&self, grant: DeviceGrant) -> Result<(), StorageError> {
        let instance_id = self.instance_id.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let normalized = oauth_as::device::normalize_user_code(&grant.user_code);
            // (1) El código no puede pertenecer ya a OTRO device_code.
            let owner: Option<String> = tx
                .query_row(
                    "SELECT device_code FROM oauth_device_grants \
                     WHERE instance_id = ?1 AND user_code_normalized = ?2",
                    params![instance_id, normalized],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            if let Some(owner) = &owner {
                if owner != &grant.device_code {
                    return Err(StorageError::new(
                        "user code is already indexed for a different device_code",
                    ));
                }
            }
            // (2) Si el put cambia el user_code de un grant ya existente, no hace falta "retirar
            // la entrada antigua" por separado: es la MISMA fila (ver crate::schema), así que el
            // upsert de abajo ya sobreescribe `user_code_normalized` en el sitio.
            let client_id = grant.client_id.as_str().to_string();
            let expires_at_ns = to_nanos(grant.expires_at)?;
            let device_code = grant.device_code.clone();
            let data = to_json(&grant)?;
            tx.execute(
                "INSERT INTO oauth_device_grants \
                    (instance_id, device_code, user_code_normalized, client_id, expires_at_ns, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(instance_id, device_code) DO UPDATE SET
                    user_code_normalized = excluded.user_code_normalized,
                    client_id = excluded.client_id,
                    expires_at_ns = excluded.expires_at_ns,
                    data = excluded.data",
                params![
                    instance_id,
                    device_code,
                    normalized,
                    client_id,
                    expires_at_ns,
                    data
                ],
            )
            .map_err(sqlite_err)?;
            tx.commit().map_err(sqlite_err)?;
            Ok(())
        })
        .await
    }

    async fn get_device_grant(
        &self,
        device_code: &str,
    ) -> Result<Option<DeviceGrant>, StorageError> {
        let instance_id = self.instance_id.clone();
        let device_code = device_code.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let data: Option<String> = conn
                .query_row(
                    "SELECT data FROM oauth_device_grants \
                     WHERE instance_id = ?1 AND device_code = ?2",
                    params![instance_id, device_code],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json(&d)).transpose()
        })
        .await
    }

    async fn find_device_grant_by_user_code(
        &self,
        normalized_user_code: &str,
    ) -> Result<Option<DeviceGrant>, StorageError> {
        let instance_id = self.instance_id.clone();
        // Se busca EXACTAMENTE con lo recibido, sin normalizar — la normalización la aplica
        // `put_device_grant` al escribir, nunca esta lectura (ver store.rs: normalizar también
        // la consulta volvería "WDJB-MJHT" (forma de visualización, la que controla un
        // atacante) y "WDJBMJHT" (clave) dos formas de la misma entrada).
        let normalized_user_code = normalized_user_code.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let data: Option<String> = conn
                .query_row(
                    "SELECT data FROM oauth_device_grants \
                     WHERE instance_id = ?1 AND user_code_normalized = ?2",
                    params![instance_id, normalized_user_code],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json(&d)).transpose()
        })
        .await
    }

    async fn take_device_grant(
        &self,
        device_code: &str,
    ) -> Result<Option<DeviceGrant>, StorageError> {
        let instance_id = self.instance_id.clone();
        let device_code = device_code.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            // `DELETE ... RETURNING` en una sola sentencia: el "quitar-y-devolver atómico" que
            // store.rs sugiere literalmente como la forma a usar para un backend SQL.
            let data: Option<String> = conn
                .query_row(
                    "DELETE FROM oauth_device_grants \
                     WHERE instance_id = ?1 AND device_code = ?2 RETURNING data",
                    params![instance_id, device_code],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json(&d)).transpose()
        })
        .await
    }

    async fn compare_and_swap_device_grant(
        &self,
        expected: &DeviceGrantState,
        updated: DeviceGrant,
    ) -> Result<bool, StorageError> {
        let instance_id = self.instance_id.clone();
        let expected = expected.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let device_code = updated.device_code.clone();
            let current: Option<String> = tx
                .query_row(
                    "SELECT data FROM oauth_device_grants \
                     WHERE instance_id = ?1 AND device_code = ?2",
                    params![instance_id, device_code],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            let current: Option<DeviceGrant> = current.map(|d| from_json(&d)).transpose()?;
            // Ausente, o ya movido de estado. Ausente es el caso canjeado-o-barrido y debe seguir
            // ausente: un swap que reinstaurase un grant consumido lo haría canjeable dos veces.
            match &current {
                Some(c) if c.state == expected => {}
                _ => return Ok(false),
            }
            let normalized = oauth_as::device::normalize_user_code(&updated.user_code);
            if let Some(owner) = tx
                .query_row(
                    "SELECT device_code FROM oauth_device_grants \
                     WHERE instance_id = ?1 AND user_code_normalized = ?2",
                    params![instance_id, normalized],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(sqlite_err)?
            {
                if owner != device_code {
                    return Err(StorageError::new(
                        "user code is already indexed for a different device_code",
                    ));
                }
            }
            let client_id = updated.client_id.as_str().to_string();
            let expires_at_ns = to_nanos(updated.expires_at)?;
            let data = to_json(&updated)?;
            let rows = tx
                .execute(
                    "UPDATE oauth_device_grants SET
                        user_code_normalized = ?3, client_id = ?4, expires_at_ns = ?5, data = ?6
                     WHERE instance_id = ?1 AND device_code = ?2",
                    params![
                        instance_id,
                        device_code,
                        normalized,
                        client_id,
                        expires_at_ns,
                        data
                    ],
                )
                .map_err(sqlite_err)?;
            tx.commit().map_err(sqlite_err)?;
            Ok(rows > 0)
        })
        .await
    }

    async fn put_authorization_code(
        &self,
        record: AuthorizationCodeRecord,
    ) -> Result<(), StorageError> {
        let instance_id = self.instance_id.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let code = record.code.clone();
            let client_id = record.client_id.as_str().to_string();
            let expires_at_ns = to_nanos(record.expires_at)?;
            let data = to_json(&record)?;
            conn.execute(
                "INSERT INTO oauth_authorization_codes \
                    (instance_id, code, client_id, expires_at_ns, data)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(instance_id, code) DO UPDATE SET
                    client_id = excluded.client_id,
                    expires_at_ns = excluded.expires_at_ns,
                    data = excluded.data",
                params![instance_id, code, client_id, expires_at_ns, data],
            )
            .map_err(sqlite_err)?;
            Ok(())
        })
        .await
    }

    async fn compare_and_swap_authorization_code(
        &self,
        expected: &AuthorizationCodeState,
        updated: AuthorizationCodeRecord,
    ) -> Result<bool, StorageError> {
        let instance_id = self.instance_id.clone();
        let expected = expected.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let code = updated.code.clone();
            let current: Option<String> = tx
                .query_row(
                    "SELECT data FROM oauth_authorization_codes \
                     WHERE instance_id = ?1 AND code = ?2",
                    params![instance_id, code],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            let current: Option<AuthorizationCodeRecord> =
                current.map(|d| from_json(&d)).transpose()?;
            match &current {
                Some(c) if c.state == expected => {}
                _ => return Ok(false),
            }
            let client_id = updated.client_id.as_str().to_string();
            let expires_at_ns = to_nanos(updated.expires_at)?;
            let data = to_json(&updated)?;
            let rows = tx
                .execute(
                    "UPDATE oauth_authorization_codes SET
                        client_id = ?3, expires_at_ns = ?4, data = ?5
                     WHERE instance_id = ?1 AND code = ?2",
                    params![instance_id, code, client_id, expires_at_ns, data],
                )
                .map_err(sqlite_err)?;
            tx.commit().map_err(sqlite_err)?;
            Ok(rows > 0)
        })
        .await
    }

    async fn take_authorization_code(
        &self,
        code: &str,
    ) -> Result<Option<AuthorizationCodeRecord>, StorageError> {
        let instance_id = self.instance_id.clone();
        let code = code.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let data: Option<String> = conn
                .query_row(
                    "DELETE FROM oauth_authorization_codes \
                     WHERE instance_id = ?1 AND code = ?2 RETURNING data",
                    params![instance_id, code],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json(&d)).transpose()
        })
        .await
    }

    async fn put_token(&self, token: IssuedToken) -> Result<WriteOutcome, StorageError> {
        let instance_id = self.instance_id.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let client_id = token.client_id.as_str().to_string();
            let family_id = token.family_id.clone();
            let grant_established_ns = to_nanos(token.grant_established_at)?;
            if is_revoked(
                &tx,
                &instance_id,
                &client_id,
                family_id.as_deref(),
                grant_established_ns,
            )? {
                return Ok(WriteOutcome::RefusedRevoked);
            }
            let access_token = token.access_token.clone();
            let expires_at_ns = to_nanos(token.expires_at)?;
            let data = to_json(&token)?;
            tx.execute(
                "INSERT INTO oauth_tokens \
                    (instance_id, access_token, client_id, family_id, expires_at_ns, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(instance_id, access_token) DO UPDATE SET
                    client_id = excluded.client_id,
                    family_id = excluded.family_id,
                    expires_at_ns = excluded.expires_at_ns,
                    data = excluded.data",
                params![
                    instance_id,
                    access_token,
                    client_id,
                    family_id,
                    expires_at_ns,
                    data
                ],
            )
            .map_err(sqlite_err)?;
            tx.commit().map_err(sqlite_err)?;
            Ok(WriteOutcome::Applied)
        })
        .await
    }

    async fn get_token(
        &self,
        access_token: &str,
    ) -> Result<Option<Arc<IssuedToken>>, StorageError> {
        let instance_id = self.instance_id.clone();
        let access_token = access_token.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let data: Option<String> = conn
                .query_row(
                    "SELECT data FROM oauth_tokens WHERE instance_id = ?1 AND access_token = ?2",
                    params![instance_id, access_token],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json::<IssuedToken>(&d).map(Arc::new))
                .transpose()
        })
        .await
    }

    async fn delete_token(&self, access_token: &str) -> Result<(), StorageError> {
        let instance_id = self.instance_id.clone();
        let access_token = access_token.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            // Idempotente por construcción: borrar una fila ausente no es un error en SQL.
            conn.execute(
                "DELETE FROM oauth_tokens WHERE instance_id = ?1 AND access_token = ?2",
                params![instance_id, access_token],
            )
            .map_err(sqlite_err)?;
            Ok(())
        })
        .await
    }

    async fn put_refresh_token(
        &self,
        record: RefreshTokenRecord,
    ) -> Result<WriteOutcome, StorageError> {
        let instance_id = self.instance_id.clone();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let client_id = record.client_id.as_str().to_string();
            let grant_established_ns = to_nanos(record.grant_established_at)?;
            if is_revoked(
                &tx,
                &instance_id,
                &client_id,
                Some(&record.family_id),
                grant_established_ns,
            )? {
                return Ok(WriteOutcome::RefusedRevoked);
            }
            upsert_refresh_token(&tx, &instance_id, &record)?;
            tx.commit().map_err(sqlite_err)?;
            Ok(WriteOutcome::Applied)
        })
        .await
    }

    async fn get_refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<Option<Arc<RefreshTokenRecord>>, StorageError> {
        let instance_id = self.instance_id.clone();
        let refresh_token = refresh_token.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let data: Option<String> = conn
                .query_row(
                    "SELECT data FROM oauth_refresh_tokens \
                     WHERE instance_id = ?1 AND refresh_token = ?2",
                    params![instance_id, refresh_token],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json::<RefreshTokenRecord>(&d).map(Arc::new))
                .transpose()
        })
        .await
    }

    async fn rotate_refresh_token(
        &self,
        expected: &RefreshTokenRecord,
        spent: &RefreshTokenRecord,
        access: &IssuedToken,
        next: Option<&RefreshTokenRecord>,
    ) -> Result<bool, StorageError> {
        let instance_id = self.instance_id.clone();
        let expected = expected.clone();
        let spent = spent.clone();
        let access = access.clone();
        let next = next.cloned();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let refresh_token = expected.refresh_token.clone();
            let current: Option<String> = tx
                .query_row(
                    "SELECT data FROM oauth_refresh_tokens \
                     WHERE instance_id = ?1 AND refresh_token = ?2",
                    params![instance_id, refresh_token],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            let current: Option<RefreshTokenRecord> = current.map(|d| from_json(&d)).transpose()?;
            let client_id = expected.client_id.as_str().to_string();
            let grant_established_ns = to_nanos(expected.grant_established_at)?;
            // Compara el registro ENTERO contra `expected`, igual que `compare_and_swap_client`
            // compara el `Client` entero: el predecesor es el que el llamador leyó, no solo su
            // `refresh_token`.
            let matches = matches!(&current, Some(c) if *c == expected);
            let revoked = is_revoked(
                &tx,
                &instance_id,
                &client_id,
                Some(&expected.family_id),
                grant_established_ns,
            )?;
            if !matches || revoked {
                return Ok(false);
            }
            // Las tres escrituras (spent, access, next) se comprometen juntas en la misma
            // transacción — "todo o nada" tal y como exige la doc de `rotate_refresh_token` — sin
            // volver a consultar la barrera para `access`/`next`: la comprobación de arriba ya
            // cubre el mismo cliente/familia para la operación completa, y repetirla abriría una
            // ventana entre comprobar y escribir que la transacción ya cierra.
            upsert_refresh_token(&tx, &instance_id, &spent)?;
            let access_token = access.access_token.clone();
            let access_client_id = access.client_id.as_str().to_string();
            let access_family_id = access.family_id.clone();
            let access_expires_at_ns = to_nanos(access.expires_at)?;
            let access_data = to_json(&access)?;
            tx.execute(
                "INSERT INTO oauth_tokens \
                    (instance_id, access_token, client_id, family_id, expires_at_ns, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(instance_id, access_token) DO UPDATE SET
                    client_id = excluded.client_id,
                    family_id = excluded.family_id,
                    expires_at_ns = excluded.expires_at_ns,
                    data = excluded.data",
                params![
                    instance_id,
                    access_token,
                    access_client_id,
                    access_family_id,
                    access_expires_at_ns,
                    access_data
                ],
            )
            .map_err(sqlite_err)?;
            if let Some(next) = &next {
                upsert_refresh_token(&tx, &instance_id, next)?;
            }
            tx.commit().map_err(sqlite_err)?;
            Ok(true)
        })
        .await
    }

    async fn take_refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<Option<RefreshTokenRecord>, StorageError> {
        let instance_id = self.instance_id.clone();
        let refresh_token = refresh_token.to_string();
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let data: Option<String> = conn
                .query_row(
                    "DELETE FROM oauth_refresh_tokens \
                     WHERE instance_id = ?1 AND refresh_token = ?2 RETURNING data",
                    params![instance_id, refresh_token],
                    |row| row.get(0),
                )
                .optional()
                .map_err(sqlite_err)?;
            data.map(|d| from_json(&d)).transpose()
        })
        .await
    }

    async fn revoke_token_family(
        &self,
        family_id: &str,
        window: RevocationWindow,
    ) -> Result<u64, StorageError> {
        reject_empty_scope("family_id", family_id)?;
        let instance_id = self.instance_id.clone();
        let family_id = family_id.to_string();
        let recorded_at_ns = to_nanos(window.recorded_at)?;
        let until_ns = to_nanos(window.until)?;
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            // Antes de los borrados, bajo la misma transacción: un fallo a mitad dejaría la
            // barrera sin el borrado o viceversa, y la barrera es la que importa más (ver
            // store.rs: una rotación que ya tomó su refresh token no puede verla si solo
            // escaneamos, así que la barrera es lo único que la alcanza).
            record_barrier(
                &tx,
                &instance_id,
                "family",
                &family_id,
                recorded_at_ns,
                until_ns,
            )?;
            let mut removed = 0u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_tokens WHERE instance_id = ?1 AND family_id = ?2",
                    params![instance_id, family_id],
                )
                .map_err(sqlite_err)? as u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_refresh_tokens WHERE instance_id = ?1 AND family_id = ?2",
                    params![instance_id, family_id],
                )
                .map_err(sqlite_err)? as u64;
            tx.commit().map_err(sqlite_err)?;
            Ok(removed)
        })
        .await
    }

    async fn sweep_expired(&self, now: SystemTime) -> Result<u64, StorageError> {
        let instance_id = self.instance_id.clone();
        let now_ns = to_nanos(now)?;
        run_blocking(Arc::clone(&self.conn), move |conn| {
            let tx = conn.transaction().map_err(sqlite_err)?;
            let mut removed = 0u64;
            // Device grants primero (como MemoryStorage): aquí no hay una pasada de índice
            // aparte que limpiar después, porque el índice es la misma fila (ver crate::schema).
            removed += tx
                .execute(
                    "DELETE FROM oauth_device_grants \
                     WHERE instance_id = ?1 AND expires_at_ns <= ?2",
                    params![instance_id, now_ns],
                )
                .map_err(sqlite_err)? as u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_authorization_codes \
                     WHERE instance_id = ?1 AND expires_at_ns <= ?2",
                    params![instance_id, now_ns],
                )
                .map_err(sqlite_err)? as u64;
            removed += tx
                .execute(
                    "DELETE FROM oauth_tokens WHERE instance_id = ?1 AND expires_at_ns <= ?2",
                    params![instance_id, now_ns],
                )
                .map_err(sqlite_err)? as u64;
            // `NULL` = sin caducidad absoluta y por tanto NUNCA muerto (ver
            // RefreshTokenRecord::expires_at / crate::schema).
            removed += tx
                .execute(
                    "DELETE FROM oauth_refresh_tokens \
                     WHERE instance_id = ?1 AND expires_at_ns IS NOT NULL AND expires_at_ns <= ?2",
                    params![instance_id, now_ns],
                )
                .map_err(sqlite_err)? as u64;
            // Barreras: SÍ contadas (a diferencia del índice de user_code), una fila por ámbito —
            // ver store.rs y crate::schema.
            removed += tx
                .execute(
                    "DELETE FROM oauth_barriers WHERE instance_id = ?1 AND until_ns <= ?2",
                    params![instance_id, now_ns],
                )
                .map_err(sqlite_err)? as u64;
            tx.commit().map_err(sqlite_err)?;
            Ok(removed)
        })
        .await
    }
}
