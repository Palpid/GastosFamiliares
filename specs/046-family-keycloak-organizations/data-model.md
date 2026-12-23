# Data Model: Un email de Keycloak no puede ser administrador de dos familias a la vez

Sin tablas nuevas en SQLite, sin migración — el único dato nuevo vive en Keycloak, como atributo
del `UserRepresentation` que ya existía.

## Keycloak — atributo `familyInstanceId` en `UserRepresentation` (externo, no persistido en SQLite)

| Campo | Valor | Notas |
|---|---|---|
| `familyInstanceId` | `InstanceId` de la familia (p. ej. `7K4M-P9Q2`) | fijado al crear el usuario al activar MCP; si el usuario ya existía sin este atributo, se fija en el primer aprovisionamiento que lo encuentra |

## `mcp-gateway/crates/keycloak-admin` — cambios de forma (Rust, no BD)

```rust
// client.rs
pub async fn ensure_user(
    &self,
    email: &str,
    instance_id: &str,
) -> Result<EnsureUserResult, KeycloakError>

pub struct EnsureUserResult {
    pub created: bool,
    pub sub: String,
}

pub enum KeycloakError {
    // ...variantes ya existentes...
    EmailBelongsToOtherFamily,
}
```

`routes.rs::ensure_user` (handler HTTP de `POST /internal/keycloak/ensure-user`) reenvía
`instance_id` (ya lo recibía autenticado, antes se descartaba tras verificar la firma) —
respuesta `{ "created": bool, "sub": "..." }`, sin ningún campo nuevo.
