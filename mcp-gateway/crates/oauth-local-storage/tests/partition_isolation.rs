//! El arnés de conformidad de `oauth-as` no sabe nada de `instance_id` (el trait `Storage` no lo
//! recibe en ninguna firma — ver la doc de `crate::schema`), así que el requisito de
//! particionado por instancia (specs/048 T03b, requisito 1: "nunca deben mezclarse entre
//! instancias") necesita su propia prueba, al margen de la conformidad del trait.
//!
//! Dos instancias comparten la MISMA conexión/fichero (como en producción) y registran un
//! `client_id` IDÉNTICO cada una, con datos distintos, para probar que ninguna ve ni puede borrar
//! los datos de la otra.

use oauth_as::{Client, ClientAuth, ClientId, GrantType, ScopeSet, Storage};
use oauth_local_storage::SqliteStorageFactory;

fn client(name: &str) -> Client {
    Client {
        client_id: ClientId::new("shared-client-id"),
        auth: ClientAuth::Public,
        grant_types: vec![GrantType::AuthorizationCode],
        redirect_uris: vec!["https://example.test/cb".to_string()],
        allowed_scopes: ScopeSet::empty(),
        default_scopes: ScopeSet::empty(),
        name: Some(name.to_string()),
        registration: None,
    }
}

#[tokio::test]
async fn el_mismo_client_id_en_dos_instancias_no_se_mezcla() {
    let factory = SqliteStorageFactory::open_in_memory().expect("abrir sqlite en memoria");
    let instance_a = factory.for_instance("AAAA-0001");
    let instance_b = factory.for_instance("BBBB-0002");

    instance_a
        .put_client(client("cliente de la instancia A"))
        .await
        .expect("put_client en A");
    instance_b
        .put_client(client("cliente de la instancia B"))
        .await
        .expect("put_client en B");

    let seen_from_a = instance_a
        .get_client(&ClientId::new("shared-client-id"))
        .await
        .expect("get_client en A")
        .expect("el cliente de A debe existir");
    let seen_from_b = instance_b
        .get_client(&ClientId::new("shared-client-id"))
        .await
        .expect("get_client en B")
        .expect("el cliente de B debe existir");

    assert_eq!(
        seen_from_a.name.as_deref(),
        Some("cliente de la instancia A")
    );
    assert_eq!(
        seen_from_b.name.as_deref(),
        Some("cliente de la instancia B")
    );
}

#[tokio::test]
async fn borrar_un_cliente_en_una_instancia_no_afecta_al_mismo_client_id_en_otra() {
    let factory = SqliteStorageFactory::open_in_memory().expect("abrir sqlite en memoria");
    let instance_a = factory.for_instance("AAAA-0001");
    let instance_b = factory.for_instance("BBBB-0002");

    instance_a
        .put_client(client("cliente de la instancia A"))
        .await
        .expect("put_client en A");
    instance_b
        .put_client(client("cliente de la instancia B"))
        .await
        .expect("put_client en B");

    let window = oauth_as::RevocationWindow {
        recorded_at: std::time::SystemTime::now(),
        until: std::time::SystemTime::now() + std::time::Duration::from_secs(60),
    };
    let existed = instance_a
        .delete_client(&ClientId::new("shared-client-id"), window)
        .await
        .expect("delete_client en A");
    assert!(existed, "el cliente de A debía existir antes de borrarlo");

    let still_in_a = instance_a
        .get_client(&ClientId::new("shared-client-id"))
        .await
        .expect("get_client en A tras borrar");
    assert!(
        still_in_a.is_none(),
        "el cliente de A debe haber desaparecido"
    );

    let still_in_b = instance_b
        .get_client(&ClientId::new("shared-client-id"))
        .await
        .expect("get_client en B tras borrar en A")
        .expect("el cliente de B NO debe verse afectado por el borrado en A");
    assert_eq!(
        still_in_b.name.as_deref(),
        Some("cliente de la instancia B"),
        "el borrado de A no debe tocar los datos de B"
    );
}
