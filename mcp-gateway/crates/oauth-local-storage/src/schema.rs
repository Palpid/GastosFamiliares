//! Esquema SQLite para el `Storage` de `oauth-as` (specs/048 T03b).
//!
//! # Decisión de particionado: una sola base de datos, columna `instance_id` + índices
//! (compuestos) en cada tabla — en vez de un fichero SQLite por instancia.
//!
//! `mcp-gateway` es **un solo proceso** que enruta todas las familias por el segmento de ruta
//! `{instance_id}` (ver `bin/mcp-server/src/mcp_route.rs:79-107`, `extract_instance_id` /
//! `route_service("/{instance_id}/mcp", ...)`): no hay un proceso o conexión por instancia hoy,
//! así que un fichero por instancia obligaría a mantener un *pool* de conexiones abierto
//! dinámicamente por `instance_id` (abrir bajo demanda, cerrar en desuso, vigilar fugas de
//! descriptores) solo para replicar lo que una columna + índice ya resuelve sin estado adicional.
//! El trait `Storage` de `oauth-as` (`store.rs:476`) no recibe un `instance_id` en ninguna firma
//! — está diseñado para UN solo tenant — así que el aislamiento entre familias no lo da la forma
//! del trait: lo da que [`crate::SqliteStorage`] fija su `instance_id` en el momento de
//! construcción (`SqliteStorageFactory::for_instance`) y lo añade como predicado `WHERE` en
//! *todas* las consultas de este módulo. Ninguna familia puede ver ni pisar los clientes,
//! códigos, tokens o grants de otra porque el valor de `instance_id` nunca llega desde una
//! petición externa a esta capa: lo fija el host al construir el `Storage` de esa instancia, no
//! un parámetro que un caller pudiera confundir.
//!
//! # Por qué el índice de `user_code` del device flow NO es una tabla aparte
//!
//! `oauth-as::store` dedica una nota extensa (`store.rs:33-45`, `MemoryInner::user_code_index`) a
//! que un índice de user-code *desincronizado* de su grant es una clase entera de bugs de
//! seguridad (un código caducado o re-emitido que sigue resolviendo). Aquí ese índice es
//! simplemente la columna `user_code_normalized` de la propia fila de `oauth_device_grants`: no
//! existe un mapa aparte que retirar, así que la mitad del contrato de
//! `put_device_grant`/`compare_and_swap_device_grant` ("retira la entrada antigua si cambia el
//! user_code") queda satisfecha por construcción con un simple `UPDATE` de esa fila — no hay
//! ventana en la que la fila exista pero el índice no, ni al revés.

use rusqlite::Connection;

/// Crea (si no existen) las tablas e índices de este crate. Idempotente — se ejecuta en cada
/// apertura de conexión, igual que `agent::storage::migrations::run_migrations` hace con las
/// suyas (`agent/src/storage/migrations.rs`). No hay migraciones previas que versionar: este es
/// el esquema inicial, así que un único `CREATE TABLE IF NOT EXISTS` por tabla basta; un cambio
/// de esquema posterior deberá introducir aquí (o en un módulo `migrations.rs` hermano) un
/// mecanismo de versión, siguiendo el mismo patrón que `agent/`.
pub fn init(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS oauth_clients (
            instance_id TEXT NOT NULL,
            client_id   TEXT NOT NULL,
            data        TEXT NOT NULL,
            PRIMARY KEY (instance_id, client_id)
        );

        CREATE TABLE IF NOT EXISTS oauth_device_grants (
            instance_id          TEXT NOT NULL,
            device_code          TEXT NOT NULL,
            -- Índice de user-code embebido en la propia fila del grant — ver doc del módulo.
            user_code_normalized TEXT NOT NULL,
            client_id            TEXT NOT NULL,
            expires_at_ns        INTEGER NOT NULL,
            data                 TEXT NOT NULL,
            PRIMARY KEY (instance_id, device_code)
        );
        CREATE INDEX IF NOT EXISTS idx_device_grants_user_code
            ON oauth_device_grants (instance_id, user_code_normalized);
        CREATE INDEX IF NOT EXISTS idx_device_grants_client
            ON oauth_device_grants (instance_id, client_id);
        CREATE INDEX IF NOT EXISTS idx_device_grants_expiry
            ON oauth_device_grants (instance_id, expires_at_ns);

        CREATE TABLE IF NOT EXISTS oauth_authorization_codes (
            instance_id   TEXT NOT NULL,
            code          TEXT NOT NULL,
            client_id     TEXT NOT NULL,
            expires_at_ns INTEGER NOT NULL,
            data          TEXT NOT NULL,
            PRIMARY KEY (instance_id, code)
        );
        CREATE INDEX IF NOT EXISTS idx_codes_client
            ON oauth_authorization_codes (instance_id, client_id);
        CREATE INDEX IF NOT EXISTS idx_codes_expiry
            ON oauth_authorization_codes (instance_id, expires_at_ns);

        CREATE TABLE IF NOT EXISTS oauth_tokens (
            instance_id   TEXT NOT NULL,
            access_token  TEXT NOT NULL,
            client_id     TEXT NOT NULL,
            family_id     TEXT,
            expires_at_ns INTEGER NOT NULL,
            data          TEXT NOT NULL,
            PRIMARY KEY (instance_id, access_token)
        );
        CREATE INDEX IF NOT EXISTS idx_tokens_client
            ON oauth_tokens (instance_id, client_id);
        CREATE INDEX IF NOT EXISTS idx_tokens_family
            ON oauth_tokens (instance_id, family_id);
        CREATE INDEX IF NOT EXISTS idx_tokens_expiry
            ON oauth_tokens (instance_id, expires_at_ns);

        CREATE TABLE IF NOT EXISTS oauth_refresh_tokens (
            instance_id    TEXT NOT NULL,
            refresh_token  TEXT NOT NULL,
            client_id      TEXT NOT NULL,
            family_id      TEXT NOT NULL,
            -- NULL = cadena sin caducidad absoluta (ver Storage::put_refresh_token /
            -- RefreshTokenRecord::expires_at): sweep_expired NUNCA debe reclamar estas filas.
            expires_at_ns  INTEGER,
            data           TEXT NOT NULL,
            PRIMARY KEY (instance_id, refresh_token)
        );
        CREATE INDEX IF NOT EXISTS idx_refresh_client
            ON oauth_refresh_tokens (instance_id, client_id);
        CREATE INDEX IF NOT EXISTS idx_refresh_family
            ON oauth_refresh_tokens (instance_id, family_id);
        CREATE INDEX IF NOT EXISTS idx_refresh_expiry
            ON oauth_refresh_tokens (instance_id, expires_at_ns);

        -- Una fila por (instance_id, scope_kind, scope_key): a diferencia de
        -- `MemoryInner::ScopeBarriers` (que empaqueta 3 sub-ámbitos bajo una misma clave para
        -- evitar un segundo mapa), aquí cada ámbito es su propia fila porque SQL ya resuelve la
        -- consulta por índice sin ese empaquetado. `scope_kind` es 'client' o 'family' en este
        -- crate (sin features `consent`/`par` habilitadas no existe `revoke_consent`, así que
        -- nunca se construye un ámbito de consentimiento — ver Cargo.toml).
        CREATE TABLE IF NOT EXISTS oauth_barriers (
            instance_id    TEXT NOT NULL,
            scope_kind     TEXT NOT NULL,
            scope_key      TEXT NOT NULL,
            recorded_at_ns INTEGER NOT NULL,
            until_ns       INTEGER NOT NULL,
            PRIMARY KEY (instance_id, scope_kind, scope_key)
        );
        CREATE INDEX IF NOT EXISTS idx_barriers_expiry
            ON oauth_barriers (instance_id, until_ns);
        ",
    )
}
