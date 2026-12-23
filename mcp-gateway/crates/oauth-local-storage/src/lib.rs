//! `Storage` de `oauth-as` respaldado por SQLite, para el authorization server OAuth 2.1 local de
//! `mcp-gateway` (specs/048 T03b — ver `odd/tasks/048-local-oauth21-mcp-activation.md`).
//!
//! Este crate **solo** implementa la persistencia (`oauth_as::store::Storage`): no expone rutas
//! HTTP, discovery, `/authorize`, `/token`, `/login` ni `/consent` — eso es la segunda mitad de
//! T03 (T03c), que consumirá [`SqliteStorageFactory`] desde `bin/mcp-server`.
//!
//! # Punto de entrada
//!
//! ```no_run
//! # async fn doc() -> Result<(), Box<dyn std::error::Error>> {
//! let factory = oauth_local_storage::SqliteStorageFactory::open("mcp-gateway-oauth-as.sqlite")?;
//! let storage_for_family = factory.for_instance("7K4M-P9Q2");
//! // `storage_for_family` implementa `oauth_as::Storage`, ya scopeado a esa instancia.
//! # let _ = storage_for_family;
//! # Ok(())
//! # }
//! ```

mod factory;
mod schema;
mod storage;
mod time;

pub use factory::{SqliteStorageFactory, DEFAULT_FILE_NAME};
pub use storage::SqliteStorage;
