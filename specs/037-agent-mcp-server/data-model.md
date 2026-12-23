# Data Model: Servidor MCP integrado en la plataforma

## Migración `V11__mcp_keycloak_link.sql` (agente, aditiva)

```sql
ALTER TABLE members ADD COLUMN email TEXT;
ALTER TABLE members ADD COLUMN mcp_enabled INTEGER NOT NULL DEFAULT 0;

CREATE TABLE member_keycloak_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    member_id INTEGER NOT NULL REFERENCES members(id),
    keycloak_sub TEXT NOT NULL UNIQUE,
    linked_at TEXT NOT NULL
);
CREATE INDEX idx_member_keycloak_links_member_id ON member_keycloak_links(member_id);
```

- `members.email`: opcional (`NULL` si el Member nunca activó MCP) — no se exige en el alta normal
  de un Member (fuera de alcance de esta spec cambiar ese flujo).
- `members.mcp_enabled`: `0` por defecto (spec FR-001). Cambiarlo de `0`→`1` dispara FR-005a
  (aprovisionar en Keycloak); de `1`→`0` dispara FR-009 (bloquear en Keycloak).
- `member_keycloak_links`: como mucho una fila por `member_id` en la práctica (un Member vinculado
  a una única cuenta de Keycloak a la vez, ver Assumptions de spec.md) — el `UNIQUE` en
  `keycloak_sub` impide que dos Members (de la misma o distinta instancia) reclamen el mismo `sub`.

## `MemberResponse` (existente, `agent/src/domain/members.rs`) — extendido

```rust
pub struct MemberResponse {
    // ... campos existentes sin cambios ...
    pub email: Option<String>,       // NUEVO
    pub mcp_enabled: bool,           // NUEVO
    pub mcp_linked: bool,            // NUEVO — true si existe fila en member_keycloak_links
}
```

## Nuevas operaciones de dominio (`agent/src/domain/members.rs`)

```rust
/// FR-005: verifica username/password de un Member y, si son válidos, persiste el vínculo con
/// el `sub` de Keycloak recibido. Idempotente si ya estaba vinculado al mismo `sub`.
pub fn link_keycloak_account(
    conn: &Connection,
    username: &str,
    password: &str,
    keycloak_sub: &str,
) -> Result<MemberResponse, DomainError>

/// FR-001/FR-005a/FR-009: activa/desactiva mcp_enabled para un Member y dispara (fuera de esta
/// función, en el llamador async) el aprovisionamiento/bloqueo correspondiente en Keycloak.
pub fn set_mcp_enabled(
    conn: &Connection,
    member_id: i64,
    enabled: bool,
) -> Result<MemberResponse, DomainError>
```

## `mcp-gateway` — estado en memoria (sin persistencia propia)

```rust
/// Una sesión ECDH activa hacia un agente concreto — vive mientras la sesión MCP correspondiente
/// esté abierta (crate agent-channel).
struct AgentSession {
    instance_id: String,
    session_id: String,
    shared_secret: [u8; 32],     // derivado X25519, nunca persistido
}
```

## `keycloak-admin` (crate del `mcp-gateway`) — sin estado propio

Sin entidades de datos propias — todas las operaciones (`ensure_user`, `set_password`,
`set_enabled`) son llamadas directas a la API de administración de Keycloak (`Users` resource del
realm), autenticadas con un client-credentials grant ya emitido a este servicio.
