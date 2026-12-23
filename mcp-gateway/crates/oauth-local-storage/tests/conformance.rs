//! Valida `SqliteStorage` contra el arnés de conformidad del propio crate `oauth-as`
//! (`oauth_as::storage_conformance`, feature `test-util`) en vez de reinventar los casos límite
//! de atomicidad/cascada documentados en `store.rs` — ver `odd/tasks/048-local-oauth21-mcp-activation.md`
//! T03b.
//!
//! La factoría abre una base SQLite **en memoria nueva** en cada llamada (`open_in_memory`), que
//! es justo lo que el arnés exige: "la factoría DEBE devolver un store VACÍO cada vez — varias
//! comprobaciones cuentan registros, y una fila sobrante de una comprobación anterior es
//! indistinguible de un store que falló al borrarla".

use oauth_as::storage_conformance::StorageConformance;
use oauth_local_storage::SqliteStorageFactory;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sqlite_storage_pasa_la_conformidad_de_oauth_as() {
    let violations = StorageConformance::new(|| async {
        let factory = SqliteStorageFactory::open_in_memory().expect("abrir sqlite en memoria");
        factory.for_instance("conformance-instance")
    })
    // Con `with_spawn`, los racers corren como tareas reales de tokio en hilos distintos — la
    // forma de carrera más fuerte que el arnés sabe producir (ver su doc de módulo), y la que de
    // verdad ejercita el `Mutex<Connection>` compartido bajo contención real entre hilos del
    // sistema operativo, no solo entre tareas cooperativas de un mismo hilo.
    .with_spawn(|task| {
        tokio::spawn(task);
    })
    .run()
    .await;

    assert!(
        violations.is_empty(),
        "violaciones de conformidad del Storage:\n{violations:#?}"
    );
}
