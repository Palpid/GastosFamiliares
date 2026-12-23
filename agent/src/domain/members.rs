//! Capacidad completa de gestión de miembros (`specs/019-agent-member-management`), extiende la
//! tabla `members` mínima usada hasta ahora solo por `auth::login` (`specs/017` T008) con el CRUD
//! completo de `specs/012-member-management`. Mismo patrón que `domain::tickets`
//! (`specs/018-agent-ticket-lifecycle`): DTOs `camelCase`, `DomainError` compartido con
//! `dispatch.rs`.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MemberResponse {
    pub id: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub member_type: String,
    pub telegram_id: Option<i64>,
    pub is_active: bool,
    pub permissions: String,
    pub monthly_income: f64,
    pub username: Option<String>,
    pub role: String,
    /// specs/037-agent-mcp-server (data-model.md): columna heredada — specs/061 retiró el
    /// aprovisionamiento en Keycloak que la necesitaba, así que ya no se escribe desde ningún
    /// flujo activo; puede conservar un valor histórico para Members que activaron MCP antes de
    /// ese cambio.
    pub email: Option<String>,
    /// specs/037-agent-mcp-server (FR-001): `false` por defecto. `0`→`1` dispara FR-005a
    /// (aprovisionar en Keycloak); `1`→`0` dispara FR-009 (bloquear en Keycloak).
    pub mcp_enabled: bool,
    /// specs/037-agent-mcp-server: `true` si existe una fila en `member_keycloak_links` para este
    /// Member — no se puede derivar de `mcp_enabled` (activado pero aún no vinculado es un estado
    /// válido, ver `account-linking-page.md`).
    pub mcp_linked: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMemberRequest {
    pub name: String,
    #[serde(default = "default_type")]
    pub r#type: String,
    pub telegram_id: Option<i64>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub permissions: String,
    #[serde(default)]
    pub monthly_income: f64,
    pub username: Option<String>,
    pub password: Option<String>,
    #[serde(default)]
    pub mcp_enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberRequest {
    pub name: String,
    #[serde(default = "default_type")]
    pub r#type: String,
    pub telegram_id: Option<i64>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub permissions: String,
    #[serde(default)]
    pub monthly_income: f64,
    pub username: Option<String>,
    /// El toggle "MCP activado" forma parte del mismo guardado del miembro que `is_active` —
    /// antes vivía en `PUT /api/members/{id}/mcp` (`set_mcp_enabled`, retirada), con su propio
    /// botón "Guardar acceso MCP" en el drawer.
    #[serde(default)]
    pub mcp_enabled: bool,
}

fn default_type() -> String {
    "Adult".to_string()
}
fn default_true() -> bool {
    true
}

// specs/037-agent-mcp-server: `mcp_linked` no vive en `members` — se calcula con una subconsulta
// correlacionada contra `member_keycloak_links` en vez de un `JOIN` para no duplicar filas de
// `members` cuando (en teoría, aunque no debería pasar en la práctica, ver data-model.md) hubiera
// más de una fila vinculada.
const MEMBER_COLUMNS: &str = "id, name, type, telegram_id, is_active, permissions, \
    monthly_income, username, role, email, mcp_enabled, \
    EXISTS(SELECT 1 FROM member_keycloak_links k WHERE k.member_id = members.id) AS mcp_linked";

fn map_member_row(row: &Row) -> rusqlite::Result<MemberResponse> {
    let is_active: i64 = row.get(4)?;
    let mcp_enabled: i64 = row.get(10)?;
    let mcp_linked: i64 = row.get(11)?;
    Ok(MemberResponse {
        id: row.get(0)?,
        name: row.get(1)?,
        member_type: row.get(2)?,
        telegram_id: row.get(3)?,
        is_active: is_active != 0,
        permissions: row.get(5)?,
        monthly_income: row.get(6)?,
        username: row.get(7)?,
        role: row.get(8)?,
        email: row.get(9)?,
        mcp_enabled: mcp_enabled != 0,
        mcp_linked: mcp_linked != 0,
    })
}

fn get_header(conn: &Connection, id: i64) -> Result<Option<MemberResponse>, DomainError> {
    conn.query_row(
        &format!("SELECT {MEMBER_COLUMNS} FROM members WHERE id = ?1"),
        [id],
        map_member_row,
    )
    .optional()
    .map_err(DomainError::from)
}

pub fn list(conn: &Connection) -> Result<Vec<MemberResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!("SELECT {MEMBER_COLUMNS} FROM members ORDER BY id"))?;
    let rows = stmt.query_map([], map_member_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

pub fn get_detail(conn: &Connection, id: i64) -> Result<MemberResponse, DomainError> {
    get_header(conn, id)?.ok_or(DomainError::NotFound)
}

/// Control de acceso del bot de Telegram (`specs/032-agent-telegram-bot` FR-001,
/// `IMemberRepository.GetByTelegramIdAsync` en .NET) — `None` si el identificador de Telegram no
/// está registrado como miembro, sea porque no existe o porque nadie lo ha vinculado todavía.
pub fn get_by_telegram_id(
    conn: &Connection,
    telegram_id: i64,
) -> Result<Option<MemberResponse>, DomainError> {
    conn.query_row(
        &format!("SELECT {MEMBER_COLUMNS} FROM members WHERE telegram_id = ?1"),
        [telegram_id],
        map_member_row,
    )
    .optional()
    .map_err(DomainError::from)
}

/// Crea un miembro; solo obtiene credenciales si `username` y `password` vienen juntos (FR-001).
pub fn create(
    conn: &Connection,
    request: CreateMemberRequest,
) -> Result<MemberResponse, DomainError> {
    let has_credentials = request
        .username
        .as_deref()
        .is_some_and(|u| !u.trim().is_empty())
        && request.password.as_deref().is_some_and(|p| !p.is_empty());

    let (username, password_hash, role) = if has_credentials {
        let hash = bcrypt::hash(
            request.password.as_deref().unwrap_or_default(),
            bcrypt::DEFAULT_COST,
        )
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        (request.username.clone(), Some(hash), "User".to_string())
    } else {
        (None, None, String::new())
    };

    conn.execute(
        "INSERT INTO members (name, type, telegram_id, is_active, permissions, monthly_income, \
         username, password_hash, role, mcp_enabled) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            request.name,
            request.r#type,
            request.telegram_id,
            request.is_active as i64,
            request.permissions,
            request.monthly_income,
            username,
            password_hash,
            role,
            request.mcp_enabled as i64,
        ],
    )?;
    let id = conn.last_insert_rowid();
    get_detail(conn, id)
}

pub fn update(
    conn: &Connection,
    id: i64,
    request: UpdateMemberRequest,
) -> Result<MemberResponse, DomainError> {
    if get_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "UPDATE members SET name = ?1, type = ?2, telegram_id = ?3, is_active = ?4, \
         permissions = ?5, monthly_income = ?6, username = ?7, mcp_enabled = ?8 WHERE id = ?9",
        rusqlite::params![
            request.name,
            request.r#type,
            request.telegram_id,
            request.is_active as i64,
            request.permissions,
            request.monthly_income,
            request.username,
            request.mcp_enabled as i64,
            id,
        ],
    )?;
    get_detail(conn, id)
}

/// Cambia la contraseña; exige que el miembro ya tenga `username` asignado (FR-002) — se
/// modela como `DomainError::Conflict` (409, `InvalidOperationException` en el .NET original,
/// `contracts/http-api-gateway.md` §4).
pub fn set_password(conn: &Connection, id: i64, password: &str) -> Result<(), DomainError> {
    let member = get_header(conn, id)?.ok_or(DomainError::NotFound)?;
    if member.username.is_none() {
        return Err(DomainError::Conflict(
            "No se puede establecer contraseña para un miembro sin username".to_string(),
        ));
    }
    let hash = bcrypt::hash(password, bcrypt::DEFAULT_COST)
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    conn.execute(
        "UPDATE members SET password_hash = ?1 WHERE id = ?2",
        rusqlite::params![hash, id],
    )?;
    Ok(())
}

/// specs/037-agent-mcp-server (FR-005, T015, `contracts/account-linking-page.md`): vincula la
/// cuenta de Keycloak de la propia sesión del navegador (`keycloak_sub`, ya la trae la página de
/// vinculación — nunca la manda el formulario) con el Member cuyas credenciales LOCALES se
/// verifican aquí, mismo criterio que `auth::login`. Idempotente si ya estaba vinculado al mismo
/// `keycloak_sub`; rechaza si ese `sub` ya pertenece a OTRO Member (`UNIQUE`, 1:1 según
/// spec.md Assumptions) — el mensaje de credenciales inválidas es igual de genérico que el login
/// (RF6.2 de specs/006), nunca revela si el username existe.
pub fn link_keycloak_account(
    conn: &Connection,
    username: &str,
    password: &str,
    keycloak_sub: &str,
) -> Result<MemberResponse, DomainError> {
    let authenticated = crate::auth::login::validate_credentials(conn, username, password)
        .map_err(|_| DomainError::Validation("Credenciales inválidas".to_string()))?;

    let existing_owner: Option<i64> = conn
        .query_row(
            "SELECT member_id FROM member_keycloak_links WHERE keycloak_sub = ?1",
            [keycloak_sub],
            |row| row.get(0),
        )
        .optional()?;

    match existing_owner {
        Some(owner_id) if owner_id == authenticated.member_id => {
            // Ya vinculado a este mismo Member — nada que hacer (FR-005, idempotente).
        }
        Some(_) => {
            return Err(DomainError::Conflict(
                "Esa cuenta de Keycloak ya está vinculada a otro miembro".to_string(),
            ));
        }
        None => {
            conn.execute(
                "INSERT INTO member_keycloak_links (member_id, keycloak_sub, linked_at) \
                 VALUES (?1, ?2, ?3)",
                rusqlite::params![authenticated.member_id, keycloak_sub, now_rfc3339()],
            )?;
        }
    }

    get_detail(conn, authenticated.member_id)
}

/// RFC3339 (`2026-08-25T14:01:47Z`) — mismo criterio que `format_date` en `domain::backups`
/// (bug real de specs/029-032: el `Display` por defecto de `time` da "Invalid Date" en el
/// frontend, que hace `new Date(...)` sobre este valor).
fn now_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| time::OffsetDateTime::now_utc().to_string())
}

/// specs/037-agent-mcp-server (FR-004/FR-005, T018): consultado por `mcp-gateway` (canal de T006)
/// antes de permitir cualquier llamada de herramienta MCP — sin vínculo para el `sub` del token
/// de Keycloak ya validado, la llamada se rechaza con un error explícito que enlaza a
/// `/mcp/link` (eso lo decide `mcp-gateway`, esta función solo responde el hecho).
/// specs/037-agent-mcp-server (T024, "puente de sesión MCP↔local"): hueco arquitectónico real
/// encontrado validando T024 en vivo con un cliente MCP OAuth real — `require_session`
/// (`auth::middleware`) exige un `token` de sesión local emitido por `auth::login` en el cuerpo
/// de TODA operación de negocio (tickets, members, catálogos...), pero el flujo MCP nunca hace
/// ese login (se autentica solo vía Keycloak + vínculo); sin esta función, `mcp-gateway` no tenía
/// forma de obtener un `member_id`/`username`/`role` con los que `SessionSigner::issue` un token
/// equivalente para el Member ya vinculado a ese `sub`. Reutiliza exactamente el mismo criterio
/// que `link_keycloak_account`/`auth::login::validate_credentials` (mismas 3 columnas), solo que
/// sin contraseña — la prueba de identidad aquí es el propio vínculo ya establecido, verificado
/// por `mcp-gateway` (T018, `keycloak_sub_linked`) antes de siquiera llegar hasta este punto.
pub fn find_member_by_keycloak_sub(
    conn: &Connection,
    keycloak_sub: &str,
) -> Result<Option<crate::auth::login::AuthenticatedMember>, DomainError> {
    conn.query_row(
        "SELECT m.id, m.username, m.role \
         FROM members m \
         JOIN member_keycloak_links l ON l.member_id = m.id \
         WHERE l.keycloak_sub = ?1 AND m.is_active = 1",
        [keycloak_sub],
        |row| {
            Ok(crate::auth::login::AuthenticatedMember {
                member_id: row.get(0)?,
                username: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                role: row.get(2)?,
            })
        },
    )
    .optional()
    .map_err(DomainError::from)
}

pub fn is_keycloak_sub_linked(conn: &Connection, keycloak_sub: &str) -> Result<bool, DomainError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM member_keycloak_links WHERE keycloak_sub = ?1)",
        [keycloak_sub],
        |row| row.get::<_, bool>(0),
    )
    .map_err(DomainError::from)
}

/// specs/037-agent-mcp-server (FR-002, T013): si ningún Member de esta instancia tiene MCP
/// activado, `mcp-gateway` responde "MCP no disponible" en vez de intentar servir el protocolo —
/// consultado por `mcp-gateway` vía el canal cifrado de T006, sin sesión (como `auth::login`: el
/// llamador no es ningún Member concreto, es el propio `mcp-gateway`).
pub fn any_mcp_enabled(conn: &Connection) -> Result<bool, DomainError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM members WHERE mcp_enabled = 1)",
        [],
        |row| row.get::<_, bool>(0),
    )
    .map_err(DomainError::from)
}

pub fn delete(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute("DELETE FROM members WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
impl From<CreateMemberRequest> for UpdateMemberRequest {
    fn from(c: CreateMemberRequest) -> Self {
        UpdateMemberRequest {
            name: c.name,
            r#type: c.r#type,
            telegram_id: c.telegram_id,
            is_active: c.is_active,
            permissions: c.permissions,
            monthly_income: c.monthly_income,
            username: c.username,
            mcp_enabled: c.mcp_enabled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn
    }

    fn base_request() -> CreateMemberRequest {
        CreateMemberRequest {
            name: "Ana".into(),
            r#type: "Adult".into(),
            telegram_id: None,
            is_active: true,
            permissions: String::new(),
            monthly_income: 0.0,
            username: None,
            password: None,
            mcp_enabled: false,
        }
    }

    #[test]
    fn crea_miembro_sin_credenciales_fr001() {
        let conn = conn_with_schema();
        let member = create(&conn, base_request()).unwrap();
        assert!(member.username.is_none());
        assert_eq!(member.role, "");
    }

    /// specs/037-agent-mcp-server (T005): un Member recién creado nunca activó MCP —
    /// `email`/`mcp_enabled`/`mcp_linked` deben salir en sus valores por defecto de la migración
    /// V11, no `NULL`/error de tipo.
    #[test]
    fn miembro_recien_creado_no_tiene_mcp_activado_ni_vinculado() {
        let conn = conn_with_schema();
        let member = create(&conn, base_request()).unwrap();
        assert_eq!(member.email, None);
        assert!(!member.mcp_enabled);
        assert!(!member.mcp_linked);
    }

    /// `mcp_linked` se calcula desde `member_keycloak_links`, no desde una columna de `members` —
    /// esta prueba falla si algún día se intenta "optimizar" quitando la subconsulta correlacionada.
    #[test]
    fn mcp_linked_refleja_una_fila_en_member_keycloak_links() {
        let conn = conn_with_schema();
        let member = create(&conn, base_request()).unwrap();

        conn.execute(
            "INSERT INTO member_keycloak_links (member_id, keycloak_sub, linked_at) \
             VALUES (?1, 'sub-123', datetime('now'))",
            rusqlite::params![member.id],
        )
        .unwrap();

        let updated = get_detail(&conn, member.id).unwrap();
        assert!(updated.mcp_linked);
    }

    #[test]
    fn crea_miembro_con_credenciales_completas_fr001() {
        let conn = conn_with_schema();
        let mut request = base_request();
        request.username = Some("ana".into());
        request.password = Some("secreto123".into());
        let member = create(&conn, request).unwrap();
        assert_eq!(member.username.as_deref(), Some("ana"));
        assert_eq!(member.role, "User");

        let auth = crate::auth::login::validate_credentials(&conn, "ana", "secreto123");
        assert!(auth.is_ok());
    }

    #[test]
    fn crea_miembro_solo_con_username_no_obtiene_credenciales() {
        let conn = conn_with_schema();
        let mut request = base_request();
        request.username = Some("solo-user".into());
        let member = create(&conn, request).unwrap();
        assert!(member.username.is_none());
    }

    #[test]
    fn get_detail_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(get_detail(&conn, 999), Err(DomainError::NotFound)));
    }

    #[test]
    fn list_incluye_miembros_creados() {
        let conn = conn_with_schema();
        create(&conn, base_request()).unwrap();
        let mut second = base_request();
        second.name = "Bruno".into();
        create(&conn, second).unwrap();

        let members = list(&conn).unwrap();
        assert_eq!(members.len(), 2);
    }

    #[test]
    fn update_persiste_cambios() {
        let conn = conn_with_schema();
        let created = create(&conn, base_request()).unwrap();
        let mut request: UpdateMemberRequest = base_request().into();
        request.name = "Ana Actualizada".into();
        request.monthly_income = 1500.0;
        let updated = update(&conn, created.id, request).unwrap();
        assert_eq!(updated.name, "Ana Actualizada");
        assert_eq!(updated.monthly_income, 1500.0);
    }

    #[test]
    fn update_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        let request: UpdateMemberRequest = base_request().into();
        assert!(matches!(
            update(&conn, 999, request),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn set_password_rechaza_sin_username_fr002() {
        let conn = conn_with_schema();
        let created = create(&conn, base_request()).unwrap();
        assert!(matches!(
            set_password(&conn, created.id, "nueva123"),
            Err(DomainError::Conflict(_))
        ));
    }

    #[test]
    fn set_password_con_username_funciona() {
        let conn = conn_with_schema();
        let mut request = base_request();
        request.username = Some("carla".into());
        request.password = Some("inicial123".into());
        let created = create(&conn, request).unwrap();

        set_password(&conn, created.id, "nueva123").unwrap();

        assert!(crate::auth::login::validate_credentials(&conn, "carla", "inicial123").is_err());
        assert!(crate::auth::login::validate_credentials(&conn, "carla", "nueva123").is_ok());
    }

    #[test]
    fn set_password_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(
            set_password(&conn, 999, "x"),
            Err(DomainError::NotFound)
        ));
    }

    /// El toggle "MCP activado" se guarda ahora como parte del mismo `update()` que el resto del
    /// miembro (`is_active`, permisos, etc.) en vez de una ruta/función propia — activar MCP ya
    /// no exige (ni guarda) ningún email, ese requisito solo existía para el alta en Keycloak,
    /// aprovisionamiento retirado en specs/061.
    #[test]
    fn update_con_mcp_enabled_true_activa_sin_necesitar_email() {
        let conn = conn_with_schema();
        let member = create(&conn, base_request()).unwrap();
        let mut request: UpdateMemberRequest = base_request().into();
        request.mcp_enabled = true;

        let updated = update(&conn, member.id, request).unwrap();

        assert!(updated.mcp_enabled);
        assert_eq!(updated.email, None);
    }

    #[test]
    fn update_con_mcp_enabled_false_desactiva_fr009() {
        let conn = conn_with_schema();
        let member = create(&conn, base_request()).unwrap();
        let mut activar: UpdateMemberRequest = base_request().into();
        activar.mcp_enabled = true;
        update(&conn, member.id, activar).unwrap();

        let mut desactivar: UpdateMemberRequest = base_request().into();
        desactivar.mcp_enabled = false;
        let updated = update(&conn, member.id, desactivar).unwrap();

        assert!(!updated.mcp_enabled);
    }

    #[test]
    fn update_con_mcp_enabled_miembro_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        let mut request: UpdateMemberRequest = base_request().into();
        request.mcp_enabled = true;
        assert!(matches!(
            update(&conn, 999, request),
            Err(DomainError::NotFound)
        ));
    }

    fn member_with_credentials(
        conn: &Connection,
        username: &str,
        password: &str,
    ) -> MemberResponse {
        let mut request = base_request();
        request.username = Some(username.into());
        request.password = Some(password.into());
        create(conn, request).unwrap()
    }

    #[test]
    fn link_keycloak_account_con_credenciales_correctas_vincula_fr005() {
        let conn = conn_with_schema();
        let member = member_with_credentials(&conn, "ana", "secreto123");

        let linked = link_keycloak_account(&conn, "ana", "secreto123", "sub-de-keycloak").unwrap();
        assert_eq!(linked.id, member.id);
        assert!(linked.mcp_linked);
    }

    #[test]
    fn link_keycloak_account_es_idempotente_para_el_mismo_sub_y_miembro_fr005() {
        let conn = conn_with_schema();
        member_with_credentials(&conn, "ana", "secreto123");

        link_keycloak_account(&conn, "ana", "secreto123", "sub-de-keycloak").unwrap();
        let second = link_keycloak_account(&conn, "ana", "secreto123", "sub-de-keycloak");
        assert!(second.is_ok());
    }

    #[test]
    fn link_keycloak_account_rechaza_sub_ya_vinculado_a_otro_miembro() {
        let conn = conn_with_schema();
        member_with_credentials(&conn, "ana", "secreto123");
        member_with_credentials(&conn, "bruno", "otrosecreto");

        link_keycloak_account(&conn, "ana", "secreto123", "sub-compartido").unwrap();
        assert!(matches!(
            link_keycloak_account(&conn, "bruno", "otrosecreto", "sub-compartido"),
            Err(DomainError::Conflict(_))
        ));
    }

    #[test]
    fn link_keycloak_account_credenciales_invalidas_no_revela_si_el_usuario_existe() {
        let conn = conn_with_schema();
        member_with_credentials(&conn, "ana", "secreto123");

        assert!(matches!(
            link_keycloak_account(&conn, "ana", "incorrecta", "sub-x"),
            Err(DomainError::Validation(_))
        ));
        assert!(matches!(
            link_keycloak_account(&conn, "no-existe", "lo-que-sea", "sub-x"),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn is_keycloak_sub_linked_falso_hasta_vincular_fr004() {
        let conn = conn_with_schema();
        member_with_credentials(&conn, "ana", "secreto123");
        assert!(!is_keycloak_sub_linked(&conn, "sub-de-keycloak").unwrap());

        link_keycloak_account(&conn, "ana", "secreto123", "sub-de-keycloak").unwrap();
        assert!(is_keycloak_sub_linked(&conn, "sub-de-keycloak").unwrap());
    }

    #[test]
    fn any_mcp_enabled_falso_por_defecto_y_verdadero_tras_activar_uno_fr002() {
        let conn = conn_with_schema();
        let member = create(&conn, base_request()).unwrap();
        assert!(!any_mcp_enabled(&conn).unwrap());

        let mut request: UpdateMemberRequest = base_request().into();
        request.mcp_enabled = true;
        update(&conn, member.id, request).unwrap();
        assert!(any_mcp_enabled(&conn).unwrap());
    }

    #[test]
    fn delete_borra_miembro() {
        let conn = conn_with_schema();
        let created = create(&conn, base_request()).unwrap();
        delete(&conn, created.id).unwrap();
        assert!(matches!(
            get_detail(&conn, created.id),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn delete_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(delete(&conn, 999), Err(DomainError::NotFound)));
    }

    #[test]
    fn get_by_telegram_id_encuentra_al_miembro_registrado_fr001() {
        let conn = conn_with_schema();
        let mut request = base_request();
        request.telegram_id = Some(123456);
        let member = create(&conn, request).unwrap();

        let found = get_by_telegram_id(&conn, 123456).unwrap().unwrap();
        assert_eq!(found.id, member.id);
    }

    #[test]
    fn get_by_telegram_id_desconocido_devuelve_none_fr001() {
        let conn = conn_with_schema();
        assert!(get_by_telegram_id(&conn, 999999).unwrap().is_none());
    }
}
