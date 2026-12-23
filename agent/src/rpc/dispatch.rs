//! Despacho genérico `operation` → handler (FR-011, FR-023, FR-024).
//!
//! Punto único de entrada para toda operación de negocio que llega por el canal cifrado: decide
//! si la operación exige sesión válida (todas salvo el login, FR-024) y delega en el puerto de
//! dominio correspondiente (`crate::domain`). Añadir una nueva capacidad de las 14 restantes
//! (ver `specs/017-remote-local-agent/tasks.md` T044) es añadir un `match` más aquí, no tocar
//! `main.rs`.

use crate::auth::middleware::require_session;
use crate::auth::session::SessionSigner;
use crate::crypto::payload::SessionCipher;
use crate::domain;
use crate::domain::tickets::DomainError;
use crate::identity::AgentIdentity;

/// Descifra el payload, despacha por `operation`, cifra la respuesta. Nunca hace panic — todo
/// fallo se traduce a un código de estado HTTP explícito, con cuerpo vacío en caso de error
/// (el cuerpo de error no necesita cifrarse: no lleva datos de negocio, y el navegador ya sabe
/// interpretar los códigos de estado sin descifrar nada — ver `contracts/http-api-gateway.md`).
#[allow(clippy::too_many_arguments)]
pub async fn dispatch(
    conn: &rusqlite::Connection,
    data_dir: &std::path::Path,
    session_signer: &SessionSigner,
    cipher: &SessionCipher,
    operation: &str,
    encrypted_payload_b64: &str,
    // specs/037-agent-mcp-server (T009/T010/T011): se seguían pasando hasta specs/061 solo para
    // que `handle_member_route` llamara de forma firmada a `/internal/keycloak/*` tras activar/
    // desactivar MCP o cambiar contraseña — ese puente era código muerto (specs/048 ya validaba
    // `/mcp` 100% en local) y se retiró. `handle_member_route` ya no los usa; se mantienen en esta
    // firma pública solo porque quitarlos cascadea a `main.rs` (fuera del alcance de specs/061).
    identity: &AgentIdentity,
    instance_id: &str,
    control_plane_http_base: Option<&str>,
) -> (u16, String) {
    let Ok(encrypted) = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        encrypted_payload_b64,
    ) else {
        return (400, String::new());
    };
    let Ok(plaintext) = cipher.decrypt(&encrypted) else {
        return (400, String::new());
    };

    let result: Result<Vec<u8>, u16> = if operation == "POST /api/auth/login" {
        handle_login(conn, session_signer, &plaintext).await
    } else if operation == "GET /api/auth/me" {
        handle_me(conn, session_signer, &plaintext)
    } else if operation == "GET /api/mcp/status" {
        handle_mcp_status(conn)
    } else if let Some(sub) = operation.strip_prefix("GET /api/mcp/link-status?sub=") {
        handle_mcp_link_status(conn, sub)
    } else if let Some(sub) = operation.strip_prefix("GET /api/mcp/mint-session?sub=") {
        handle_mcp_mint_session(conn, session_signer, sub)
    } else if operation == "POST /api/members/link-keycloak" {
        handle_link_keycloak(conn, &plaintext)
    } else if operation == "POST /api/members/verify-credentials" {
        handle_verify_credentials(conn, &plaintext)
    } else if let Some(route) = parse_ticket_route(operation) {
        handle_ticket_route(conn, data_dir, session_signer, route, &plaintext).await
    } else if let Some(route) = parse_member_route(operation) {
        handle_member_route(
            conn,
            session_signer,
            route,
            &plaintext,
            identity,
            instance_id,
            control_plane_http_base,
        )
        .await
    } else if let Some(route) = parse_provider_route(operation) {
        handle_provider_route(conn, session_signer, route, &plaintext).await
    } else if let Some(route) = parse_catalog_route(operation) {
        handle_catalog_route(conn, session_signer, route, &plaintext)
    } else if operation == "GET /api/settings" || operation == "PUT /api/settings" {
        handle_settings_route(conn, session_signer, operation, &plaintext)
    } else if let Some(route) = parse_periodic_expense_route(operation) {
        handle_periodic_expense_route(conn, session_signer, route, &plaintext)
    } else if let Some(route) = parse_bank_route(operation) {
        handle_bank_route(conn, data_dir, session_signer, route, &plaintext).await
    } else if operation == "GET /api/dashboard/summary" {
        handle_dashboard_route(conn, session_signer, &plaintext)
    } else if let Some(route) = parse_report_route(operation) {
        handle_report_route(conn, session_signer, route, &plaintext)
    } else if operation == "GET /api/recurring-expenses" {
        handle_recurring_expenses_route(conn, session_signer, &plaintext)
    } else if let Some(route) = parse_price_index_route(operation) {
        handle_price_index_route(conn, session_signer, route, &plaintext)
    } else if let Some(route) = parse_backup_route(operation) {
        handle_backup_route(conn, data_dir, session_signer, route, &plaintext).await
    } else if let Some(route) = parse_seed_route(operation) {
        handle_seed_route(conn, data_dir, session_signer, route, &plaintext)
    } else if let Some(route) = parse_family_contribution_route(operation) {
        handle_family_contribution_route(conn, session_signer, route, &plaintext)
    } else if let Some(route) = parse_mcp_prompts_route(operation) {
        handle_mcp_prompts_route(conn, session_signer, route, &plaintext)
    } else {
        Err(501) // capacidad de negocio aún no portada — 501 explícito, no un error opaco
    };

    match result {
        Ok(body) => match cipher.encrypt(&body) {
            Ok(encrypted) => (
                200,
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted),
            ),
            Err(_) => (500, String::new()),
        },
        Err(status) => (status, String::new()),
    }
}

async fn handle_login(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    #[derive(serde::Deserialize)]
    struct LoginRequest {
        username: String,
        password: String,
    }
    let req: LoginRequest = serde_json::from_slice(plaintext).map_err(|_| 400u16)?;

    let member = crate::auth::login::validate_credentials(conn, &req.username, &req.password)
        .map_err(|_| 401u16)?;
    let token = session_signer
        .issue(member.member_id, &member.username, &member.role)
        .map_err(|_| 500u16)?;

    #[derive(serde::Serialize)]
    struct LoginResponse {
        token: String,
        username: String,
        role: String,
    }
    serde_json::to_vec(&LoginResponse {
        token,
        username: member.username,
        role: member.role,
    })
    .map_err(|_| 500u16)
}

/// `GET /api/auth/me` (specs/006-rest-api-and-auth FR-001): perfil del usuario identificado por el
/// token de sesión — mismo `CurrentUserResponse` (id, name, username, role) que
/// `AuthUseCases.GetCurrentUserAsync` en .NET.
fn handle_me(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    let claims = require_session(session_signer, plaintext)?;
    let member = domain::members::get_detail(conn, claims.sub).map_err(domain_error_to_status)?;

    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct CurrentUserResponse {
        id: i64,
        name: String,
        username: String,
        role: String,
    }
    serde_json::to_vec(&CurrentUserResponse {
        id: member.id,
        name: member.name,
        username: member.username.unwrap_or_default(),
        role: member.role,
    })
    .map_err(|_| 500u16)
}

/// specs/037-agent-mcp-server (T013): sin sesión, igual que el login — quien pregunta es el
/// propio `mcp-gateway`, no ningún Member concreto.
fn handle_mcp_status(conn: &rusqlite::Connection) -> Result<Vec<u8>, u16> {
    let enabled = domain::members::any_mcp_enabled(conn).map_err(domain_error_to_status)?;
    serde_json::to_vec(&serde_json::json!({ "enabled": enabled })).map_err(|_| 500u16)
}

/// specs/037-agent-mcp-server (T018): sin sesión, igual que `handle_mcp_status` — quien pregunta
/// es `mcp-gateway`, ya con un `sub` de un token de Keycloak que él mismo validó. El `sub` viaja
/// en la query string tal cual lo construye `mcp-gateway` (mismo proceso que arma la operación,
/// nunca pasa por un formulario HTML) — un `sub` real de Keycloak es un UUID sin caracteres que
/// necesiten percent-decoding, así que no hace falta.
fn handle_mcp_link_status(conn: &rusqlite::Connection, keycloak_sub: &str) -> Result<Vec<u8>, u16> {
    let linked = domain::members::is_keycloak_sub_linked(conn, keycloak_sub)
        .map_err(domain_error_to_status)?;
    serde_json::to_vec(&serde_json::json!({ "linked": linked })).map_err(|_| 500u16)
}

/// specs/037-agent-mcp-server (T024, puente de sesión MCP↔local): sin sesión, mismo criterio que
/// `handle_mcp_link_status` — `mcp-gateway` solo llama aquí DESPUÉS de que su propio `gate()` ya
/// comprobó `keycloak_sub_linked` (T018), así que esta función confía en que el vínculo existe;
/// si por alguna carrera ya no existiera, `find_member_by_keycloak_sub` devuelve `None` y se
/// responde 404 explícito en vez de mintar un token para nadie. El token resultante es UN
/// `SessionClaims` normal (`auth::session::SessionSigner::issue`, 24h de validez) — indistinguible
/// para el resto del dispatch (`require_session`) de uno emitido por un login real de navegador;
/// eso es intencional, es justo la pieza que faltaba para que las ~77 herramientas MCP puedan
/// invocar la misma lógica de negocio que ya usa el backoffice web sin duplicar nada.
fn handle_mcp_mint_session(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    keycloak_sub: &str,
) -> Result<Vec<u8>, u16> {
    let member = domain::members::find_member_by_keycloak_sub(conn, keycloak_sub)
        .map_err(domain_error_to_status)?
        .ok_or(404u16)?;
    let token = session_signer
        .issue(member.member_id, &member.username, &member.role)
        .map_err(|_| 500u16)?;
    serde_json::to_vec(&serde_json::json!({ "token": token })).map_err(|_| 500u16)
}

/// specs/037-agent-mcp-server (T016, `contracts/account-linking-page.md`): sin sesión, igual que
/// el login — las credenciales locales del propio cuerpo son la prueba de identidad (paso 4 del
/// contrato: nunca exige que el Member ya tenga sesión abierta en este dispositivo/cliente MCP).
/// Nota de ruta: el contrato/tasks.md escriben `POST /api/Members/link-keycloak` (con mayúscula);
/// aquí se usa `members` en minúscula para ser consistente con el resto de rutas de esta misma
/// spec (`/api/members/{id}/mcp`, T009) y con el resto del contrato ya existente
/// (`contracts/rpc-operations.md`), que es enteramente en minúsculas.
fn handle_link_keycloak(conn: &rusqlite::Connection, plaintext: &[u8]) -> Result<Vec<u8>, u16> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct LinkKeycloakRequest {
        username: String,
        password: String,
        keycloak_sub: String,
    }
    let req: LinkKeycloakRequest = parse_body(plaintext)?;
    let member = domain::members::link_keycloak_account(
        conn,
        &req.username,
        &req.password,
        &req.keycloak_sub,
    )
    .map_err(domain_error_to_status)?;
    serde_json::to_vec(&member).map_err(|_| 500u16)
}

/// specs/048-local-oauth21-mcp-activation (T03a): ruta de solo verificación de credenciales,
/// llamada por `mcp-gateway` (otro proceso, vía el canal cifrado de control-plane ya existente,
/// no por un navegador) durante el paso `/login` del nuevo authorization server OAuth 2.1 local
/// descrito en la decisión de diseño T02 de esta feature. Sin sesión, igual que `handle_login` y
/// `handle_link_keycloak` — esta operación es, como el login normal, el punto de entrada que
/// crea identidad, nunca uno que la exija de antemano.
///
/// Reutiliza exactamente `crate::auth::login::validate_credentials` — la misma función que ya usa
/// `handle_login` y `domain::members::link_keycloak_account` — para no reimplementar ni el hash
/// ni la comparación de contraseña: mismo criterio de "credenciales inválidas" genérico (no
/// distingue usuario inexistente de contraseña incorrecta) y mismo filtro `is_active = 1` que ya
/// excluye Members deshabilitados.
fn handle_verify_credentials(
    conn: &rusqlite::Connection,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    #[derive(serde::Deserialize)]
    struct VerifyCredentialsRequest {
        username: String,
        password: String,
    }
    let req: VerifyCredentialsRequest = parse_body(plaintext)?;

    let member = crate::auth::login::validate_credentials(conn, &req.username, &req.password)
        .map_err(|_| 401u16)?;

    #[derive(serde::Serialize)]
    struct VerifyCredentialsResponse {
        member_id: i64,
        username: String,
        role: String,
    }
    serde_json::to_vec(&VerifyCredentialsResponse {
        member_id: member.member_id,
        username: member.username,
        role: member.role,
    })
    .map_err(|_| 500u16)
}

// --- Ciclo de vida de tickets (specs/018-agent-ticket-lifecycle) ---------------------------------

/// Operación de negocio de tickets ya resuelta a partir de `operation` (research.md R1): el
/// Worker reenvía `"<MÉTODO> <ruta-REST-con-id-real>"` tal cual (`contracts/http-api-gateway.md`
/// §1), así que aquí se parsea sin regex — split por `/` y `match`, ninguna dependencia nueva.
enum TicketRoute {
    List,
    ListIds,
    GetDetail(i64),
    GetImage(i64),
    CreateManualExpense,
    SaveReview(i64),
    Delete(i64),
    UpdateStatus(i64),
    Normalize,
    // specs/031-agent-ticket-capture-vision — ruta interina sin equivalente REST en el baseline
    // .NET (allí solo Telegram dispara el procesado); ver domain::vision_processing.
    ProcessImage,
    // specs/038-bank-reconciliation FR-011
    GetReconciliation(i64),
    // specs/039-advanced-bank-reconciliation
    SetPaymentAccount(i64),
    // specs/040-family-contributions US3: `lineId`, no `ticketId` — la línea ya identifica su
    // ticket sin ambigüedad, y `domain::ticket_line_attributions` no necesita el segundo.
    SetLineAttributions(i64),
}

fn parse_ticket_route(operation: &str) -> Option<TicketRoute> {
    let (method, path) = operation.split_once(' ')?;
    let rest = path.strip_prefix("/api/tickets")?;

    match (method, rest) {
        ("GET", "") | ("GET", "/") => Some(TicketRoute::List),
        ("GET", "/ids") => Some(TicketRoute::ListIds),
        ("POST", "") => Some(TicketRoute::CreateManualExpense),
        ("POST", "/normalize") => Some(TicketRoute::Normalize),
        ("POST", "/process-image") => Some(TicketRoute::ProcessImage),
        ("GET", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/image")
            .and_then(|id| id.parse().ok())
            .map(TicketRoute::GetImage)
            .or_else(|| {
                id_path
                    .strip_prefix('/')?
                    .strip_suffix("/reconciliation")
                    .and_then(|id| id.parse().ok())
                    .map(TicketRoute::GetReconciliation)
            })
            .or_else(|| {
                id_path
                    .strip_prefix('/')?
                    .parse()
                    .ok()
                    .map(TicketRoute::GetDetail)
            }),
        ("POST", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/payment-account")
            .and_then(|id| id.parse().ok())
            .map(TicketRoute::SetPaymentAccount),
        ("PUT", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/review")
            .and_then(|id| id.parse().ok())
            .map(TicketRoute::SaveReview)
            .or_else(|| {
                let after_id = id_path.strip_prefix('/')?;
                let (_ticket_id, tail) = after_id.split_once("/lines/")?;
                tail.strip_suffix("/attributions")?
                    .parse()
                    .ok()
                    .map(TicketRoute::SetLineAttributions)
            }),
        ("DELETE", id_path) => id_path
            .strip_prefix('/')?
            .parse()
            .ok()
            .map(TicketRoute::Delete),
        ("PATCH", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/status")
            .and_then(|id| id.parse().ok())
            .map(TicketRoute::UpdateStatus),
        _ => None,
    }
}

fn domain_error_to_status(e: DomainError) -> u16 {
    match e {
        DomainError::NotFound => 404,
        DomainError::Validation(msg) => {
            tracing::warn!(error = %msg, "Validación de negocio fallida");
            400
        }
        DomainError::Conflict(msg) => {
            tracing::warn!(error = %msg, "Conflicto de estado");
            409
        }
        DomainError::Internal(msg) => {
            tracing::error!(error = %msg, "Error interno de dominio");
            500
        }
    }
}

/// Todas las operaciones de tickets exigen sesión válida, sin excepciones (FR-024/FR-008 de
/// `specs/018-agent-ticket-lifecycle`).
async fn handle_ticket_route(
    conn: &rusqlite::Connection,
    data_dir: &std::path::Path,
    session_signer: &SessionSigner,
    route: TicketRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        TicketRoute::List => {
            let filter = parse_body_or_default(plaintext)?;
            serde_json::to_vec(
                &domain::tickets::list(conn, &filter).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        TicketRoute::ListIds => {
            let filter = parse_body_or_default(plaintext)?;
            serde_json::to_vec(
                &domain::tickets::list_ids(conn, &filter).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        TicketRoute::GetDetail(id) => serde_json::to_vec(
            &domain::tickets::get_detail(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        TicketRoute::GetImage(id) => {
            // Directorio raíz de contenido: junto a la base de datos del agente (research.md R3);
            // el propio agente no depende de un IWebHostEnvironment como el backend .NET.
            let content_root = std::env::current_dir().unwrap_or_default();
            serde_json::to_vec(
                &domain::tickets::get_image(conn, id, &content_root)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        TicketRoute::CreateManualExpense => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::tickets::create_manual_expense(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        TicketRoute::SaveReview(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::tickets::save_review(conn, id, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        TicketRoute::Delete(id) => {
            domain::tickets::delete(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        TicketRoute::UpdateStatus(id) => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct StatusTransitionRequest {
                status: String,
            }
            let request: StatusTransitionRequest = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::tickets::update_validation_status(conn, id, &request.status)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        TicketRoute::Normalize => {
            // Corrección descubierta al validar en vivo (specs/018-agent-ticket-lifecycle): sin
            // `rename_all = "camelCase"` este struct exigía `specific_text`/`generic_article_name`
            // en el JSON, pero el contrato (y el frontend) usan `specificText`/
            // `genericArticleName` — la petición fallaba con 400 en vez de despachar.
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct NormalizeRequest {
                specific_text: String,
                generic_article_name: Option<String>,
            }
            let request: NormalizeRequest = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::tickets::normalize_line(
                    conn,
                    &request.specific_text,
                    request.generic_article_name.as_deref(),
                )
                .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        TicketRoute::ProcessImage => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct ProcessImageRequest {
                image_base64: String,
                registered_by_member_id: i64,
                ticket_date: Option<String>,
            }
            let request: ProcessImageRequest = parse_body(plaintext)?;

            let image_bytes = base64::Engine::decode(
                &base64::engine::general_purpose::STANDARD,
                &request.image_base64,
            )
            .map_err(|_| 400u16)?;

            let content_root = std::env::current_dir().unwrap_or_default();
            let uploads_dir = content_root.join("uploads").join("tickets");
            std::fs::create_dir_all(&uploads_dir).map_err(|_| 500u16)?;
            let filename = format!("{}.jpg", uuid::Uuid::new_v4());
            std::fs::write(uploads_dir.join(&filename), &image_bytes).map_err(|_| 500u16)?;
            let image_path = format!("uploads/tickets/{filename}");

            let ticket_date = request.ticket_date.unwrap_or_else(chrono_today);

            let ticket_id = domain::tickets::create_pending(
                conn,
                &image_path,
                request.registered_by_member_id,
                &ticket_date,
            )
            .map_err(domain_error_to_status)?;

            let config =
                domain::vision_processing::resolve_config(conn).map_err(domain_error_to_status)?;

            // `process_ticket` toma la conexión por valor (no `&Connection`) para poder
            // ejecutarse dentro de un `tokio::spawn` desde el disparador real
            // (`crate::telegram::poller`, FR-004) — aquí, en una ruta no spawneada, basta con
            // abrir una conexión nueva sobre el mismo fichero (WAL, seguro entre conexiones).
            let own_conn =
                crate::storage::open(&data_dir.join("gastos-agent.sqlite")).map_err(|_| 500u16)?;
            let result = domain::vision_processing::process_ticket(
                own_conn,
                ticket_id,
                &request.image_base64,
                &config,
            )
            .await
            .map_err(domain_error_to_status)?;

            serde_json::to_vec(&result).map_err(|_| 500u16)?
        }
        TicketRoute::GetReconciliation(ticket_id) => serde_json::to_vec(
            &domain::bank_reconciliation::get_by_ticket(conn, ticket_id)
                .map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        TicketRoute::SetPaymentAccount(ticket_id) => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct SetPaymentAccountRequest {
                account_id: Option<i64>,
            }
            let request: SetPaymentAccountRequest = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::tickets::set_payment_account(conn, ticket_id, request.account_id)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        // specs/040-family-contributions US3 (T013): la respuesta del contrato es
        // `TicketLineResponse` con `attributions`, pero `ticket_lines` no expone hoy ese campo en
        // ninguna otra ruta — devolver directamente el array de atribuciones resultante evita
        // inventar un DTO más amplio que nada más consume todavía.
        TicketRoute::SetLineAttributions(line_id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::ticket_line_attributions::set_attributions(conn, line_id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
    };

    Ok(body)
}

fn chrono_today() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}",
        now.year(),
        now.month() as u8,
        now.day()
    )
}

// --- Gestión de miembros (specs/019-agent-member-management) -------------------------------------

enum MemberRoute {
    List,
    GetDetail(i64),
    Create,
    Update(i64),
    SetPassword(i64),
    Delete(i64),
}

fn parse_member_route(operation: &str) -> Option<MemberRoute> {
    let (method, path) = operation.split_once(' ')?;
    let rest = path.strip_prefix("/api/members")?;

    match (method, rest) {
        ("GET", "") | ("GET", "/") => Some(MemberRoute::List),
        ("POST", "") => Some(MemberRoute::Create),
        ("GET", id_path) => id_path
            .strip_prefix('/')?
            .parse()
            .ok()
            .map(MemberRoute::GetDetail),
        ("PUT", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/password")
            .and_then(|id| id.parse().ok())
            .map(MemberRoute::SetPassword)
            .or_else(|| {
                id_path
                    .strip_prefix('/')?
                    .parse()
                    .ok()
                    .map(MemberRoute::Update)
            }),
        ("DELETE", id_path) => id_path
            .strip_prefix('/')?
            .parse()
            .ok()
            .map(MemberRoute::Delete),
        _ => None,
    }
}

/// Todas las operaciones de miembros exigen sesión válida, sin excepciones (FR-004 de
/// `specs/019-agent-member-management`).
#[allow(clippy::too_many_arguments)]
async fn handle_member_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: MemberRoute,
    plaintext: &[u8],
    // specs/061: ya no se usan — ver el comentario de `dispatch()` sobre por qué se mantienen en
    // la firma.
    _identity: &AgentIdentity,
    _instance_id: &str,
    _control_plane_http_base: Option<&str>,
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        MemberRoute::List => {
            serde_json::to_vec(&domain::members::list(conn).map_err(domain_error_to_status)?)
                .map_err(|_| 500u16)?
        }
        MemberRoute::GetDetail(id) => serde_json::to_vec(
            &domain::members::get_detail(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        MemberRoute::Create => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::members::create(conn, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        MemberRoute::Update(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::members::update(conn, id, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        MemberRoute::SetPassword(id) => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct SetPasswordRequest {
                password: String,
            }
            let request: SetPasswordRequest = parse_body(plaintext)?;
            domain::members::set_password(conn, id, &request.password)
                .map_err(domain_error_to_status)?;

            Vec::new()
        }
        MemberRoute::Delete(id) => {
            domain::members::delete(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
    };

    Ok(body)
}

// --- Proveedores y ubicaciones (specs/020-agent-providers-locations) -----------------------------

enum ProviderRoute {
    ListProviders,
    GetProvider(i64),
    CreateProvider,
    UpdateProvider(i64),
    DeleteProvider(i64),
    ListLocations,
    GetLocation(i64),
    CreateLocation,
    UpdateLocation(i64),
    DeleteLocation(i64),
    // Catálogo de proveedores de IA (specs/030-agent-ai-vision-text-services) — mismo prefijo de
    // ruta que los proveedores de negocio de arriba, igual que en el `ProvidersController` .NET.
    ListVisionProviders,
    ListTextProviders,
    TestConnection,
}

fn parse_provider_route(operation: &str) -> Option<ProviderRoute> {
    let (method, path) = operation.split_once(' ')?;

    if let Some(rest) = path.strip_prefix("/api/providers") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(ProviderRoute::ListProviders),
            ("POST", "") => Some(ProviderRoute::CreateProvider),
            ("GET", "/vision") => Some(ProviderRoute::ListVisionProviders),
            ("GET", "/text") => Some(ProviderRoute::ListTextProviders),
            ("POST", "/test-connection") => Some(ProviderRoute::TestConnection),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(ProviderRoute::GetProvider),
            ("PUT", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(ProviderRoute::UpdateProvider),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(ProviderRoute::DeleteProvider),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/locations") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(ProviderRoute::ListLocations),
            ("POST", "") => Some(ProviderRoute::CreateLocation),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(ProviderRoute::GetLocation),
            ("PUT", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(ProviderRoute::UpdateLocation),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(ProviderRoute::DeleteLocation),
            _ => None,
        };
    }

    None
}

/// Todas las operaciones de proveedores/ubicaciones exigen sesión válida (FR-004 de
/// `specs/020-agent-providers-locations`). El catálogo de IA y el test de conexión
/// (`specs/030-agent-ai-vision-text-services`) también, aunque en el baseline .NET
/// `ProvidersController` no tiene `[Authorize]` — mismo criterio que el resto de rondas (FR-024
/// de `specs/017`: el hueco de autorización se corrige, no se reproduce).
async fn handle_provider_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: ProviderRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        ProviderRoute::ListProviders => serde_json::to_vec(
            &domain::providers::list_providers(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        ProviderRoute::GetProvider(id) => serde_json::to_vec(
            &domain::providers::get_provider(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        ProviderRoute::CreateProvider => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::providers::create_provider(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        ProviderRoute::UpdateProvider(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::providers::update_provider(conn, id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        ProviderRoute::DeleteProvider(id) => {
            domain::providers::delete_provider(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        ProviderRoute::ListLocations => {
            let filter = parse_body_or_default(plaintext)?;
            serde_json::to_vec(
                &domain::providers::list_locations(conn, &filter)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        ProviderRoute::GetLocation(id) => serde_json::to_vec(
            &domain::providers::get_location(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        ProviderRoute::CreateLocation => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::providers::create_location(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        ProviderRoute::UpdateLocation(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::providers::update_location(conn, id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        ProviderRoute::DeleteLocation(id) => {
            domain::providers::delete_location(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        ProviderRoute::ListVisionProviders => {
            serde_json::to_vec(&domain::ai_providers::list_vision_providers())
                .map_err(|_| 500u16)?
        }
        ProviderRoute::ListTextProviders => {
            serde_json::to_vec(&domain::ai_providers::list_text_providers()).map_err(|_| 500u16)?
        }
        ProviderRoute::TestConnection => {
            let request = parse_body(plaintext)?;
            let response = domain::ai_providers::test_connection(request)
                .await
                .map_err(|e| {
                    tracing::warn!(error = %e.0, "Validación de negocio fallida");
                    400u16
                })?;
            serde_json::to_vec(&response).map_err(|_| 500u16)?
        }
    };

    Ok(body)
}

// --- Catálogo de productos (specs/021-agent-product-catalog) -------------------------------------

enum CatalogRoute {
    ListCategories,
    GetCategory(i64),
    CreateCategory,
    UpdateCategory(i64),
    DeleteCategory(i64),
    ListArticles,
    GetArticle(i64),
    CreateArticle,
    UpdateArticle(i64),
    DeleteArticle(i64),
    ListEquivalences,
    CreateEquivalence,
    DeleteEquivalence(i64),
}

fn parse_catalog_route(operation: &str) -> Option<CatalogRoute> {
    let (method, path) = operation.split_once(' ')?;

    if let Some(rest) = path.strip_prefix("/api/categories") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(CatalogRoute::ListCategories),
            ("POST", "") => Some(CatalogRoute::CreateCategory),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(CatalogRoute::GetCategory),
            ("PUT", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(CatalogRoute::UpdateCategory),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(CatalogRoute::DeleteCategory),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/genericarticles") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(CatalogRoute::ListArticles),
            ("POST", "") => Some(CatalogRoute::CreateArticle),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(CatalogRoute::GetArticle),
            ("PUT", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(CatalogRoute::UpdateArticle),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(CatalogRoute::DeleteArticle),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/articleequivalences") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(CatalogRoute::ListEquivalences),
            ("POST", "") => Some(CatalogRoute::CreateEquivalence),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(CatalogRoute::DeleteEquivalence),
            _ => None,
        };
    }

    None
}

/// Todas las operaciones del catálogo exigen sesión válida (FR-005 de
/// `specs/021-agent-product-catalog`).
fn handle_catalog_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: CatalogRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        CatalogRoute::ListCategories => serde_json::to_vec(
            &domain::catalog::list_categories(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        CatalogRoute::GetCategory(id) => serde_json::to_vec(
            &domain::catalog::get_category(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        CatalogRoute::CreateCategory => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::catalog::create_category(conn, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        CatalogRoute::UpdateCategory(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::catalog::update_category(conn, id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        CatalogRoute::DeleteCategory(id) => {
            domain::catalog::delete_category(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        CatalogRoute::ListArticles => serde_json::to_vec(
            &domain::catalog::list_generic_articles(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        CatalogRoute::GetArticle(id) => serde_json::to_vec(
            &domain::catalog::get_generic_article(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        CatalogRoute::CreateArticle => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::catalog::create_generic_article(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        CatalogRoute::UpdateArticle(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::catalog::update_generic_article(conn, id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        CatalogRoute::DeleteArticle(id) => {
            domain::catalog::delete_generic_article(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        CatalogRoute::ListEquivalences => {
            let filter = parse_body_or_default(plaintext)?;
            serde_json::to_vec(
                &domain::catalog::list_equivalences(conn, &filter)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        CatalogRoute::CreateEquivalence => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::catalog::create_equivalence(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        CatalogRoute::DeleteEquivalence(id) => {
            domain::catalog::delete_equivalence(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
    };

    Ok(body)
}

// --- Ajustes generales (specs/022-agent-settings) -------------------------------------------------

/// Exige sesión válida (FR-002 de `specs/022-agent-settings`). Sin `{id}` que parsear — solo dos
/// operaciones fijas, resueltas por comparación exacta en la llamada de `dispatch`.
fn handle_settings_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    operation: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body = if operation == "GET /api/settings" {
        domain::settings::get_all(conn).map_err(domain_error_to_status)?
    } else {
        let payload = parse_body_or_default(plaintext)?;
        domain::settings::set_many(conn, payload).map_err(domain_error_to_status)?
    };

    serde_json::to_vec(&body).map_err(|_| 500u16)
}

// --- Gastos periódicos (specs/023-agent-periodic-expenses) ----------------------------------------

enum PeriodicExpenseRoute {
    List,
    Get(i64),
    Create,
    Update(i64),
    Delete(i64),
}

fn parse_periodic_expense_route(operation: &str) -> Option<PeriodicExpenseRoute> {
    let (method, path) = operation.split_once(' ')?;
    let rest = path.strip_prefix("/api/periodicexpenses")?;

    match (method, rest) {
        ("GET", "") | ("GET", "/") => Some(PeriodicExpenseRoute::List),
        ("POST", "") => Some(PeriodicExpenseRoute::Create),
        ("GET", id_path) => id_path
            .strip_prefix('/')?
            .parse()
            .ok()
            .map(PeriodicExpenseRoute::Get),
        ("PUT", id_path) => id_path
            .strip_prefix('/')?
            .parse()
            .ok()
            .map(PeriodicExpenseRoute::Update),
        ("DELETE", id_path) => id_path
            .strip_prefix('/')?
            .parse()
            .ok()
            .map(PeriodicExpenseRoute::Delete),
        _ => None,
    }
}

fn handle_periodic_expense_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: PeriodicExpenseRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        PeriodicExpenseRoute::List => serde_json::to_vec(
            &domain::periodic_expenses::list(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        PeriodicExpenseRoute::Get(id) => serde_json::to_vec(
            &domain::periodic_expenses::get(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        PeriodicExpenseRoute::Create => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::periodic_expenses::create(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        PeriodicExpenseRoute::Update(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::periodic_expenses::update(conn, id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        PeriodicExpenseRoute::Delete(id) => {
            domain::periodic_expenses::delete(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
    };

    Ok(body)
}

// --- Importación bancaria (specs/024-agent-bank-import) -------------------------------------------

enum BankRoute {
    ListBanks,
    GetBank(i64),
    CreateBank,
    UpdateBank(i64),
    DeleteBank(i64),
    ListAccounts,
    GetAccount(i64),
    CreateAccount,
    UpdateAccount(i64),
    UpdateAccountMembers(i64),
    DeleteAccount(i64),
    GetBalance(i64),
    ListImports,
    Upload,
    // specs/052-net-retirement-and-landing-routing T02
    LearnFormat(i64),
    GetImport(i64),
    GetRecords(i64),
    GetReview(i64),
    Confirm(i64),
    DeleteImport(i64),
    // specs/038-bank-reconciliation
    GetCandidates(i64),
    Reconcile(i64),
    DeleteReconciliation(i64),
    // specs/039-advanced-bank-reconciliation
    GetCreditCardBalance(i64),
    GetSettleableItems(i64),
    CreateSettlement,
    DeleteSettlement(i64),
    CreateInternalTransfer,
    DeleteInternalTransfer(i64),
    CreateReconciliationGroup,
    GetReconciliationGroup(i64),
    DeleteReconciliationGroup(i64),
    GetGroupCandidates(i64),
    GetQualityOverview,
}

fn parse_bank_route(operation: &str) -> Option<BankRoute> {
    let (method, path) = operation.split_once(' ')?;

    if let Some(rest) = path.strip_prefix("/api/banks") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(BankRoute::ListBanks),
            ("POST", "") => Some(BankRoute::CreateBank),
            // specs/052-net-retirement-and-landing-routing T02: equivalente a `POST
            // /api/banks/{id}/learn-format` (.NET, `BanksController.LearnFormat`) — literal antes
            // de la rama `id_path` genérica de más abajo, mismo orden que GET/PUT/DELETE.
            ("POST", id_path) => id_path
                .strip_prefix('/')?
                .strip_suffix("/learn-format")
                .and_then(|id| id.parse().ok())
                .map(BankRoute::LearnFormat),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::GetBank),
            ("PUT", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::UpdateBank),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::DeleteBank),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/bankaccounts") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(BankRoute::ListAccounts),
            ("POST", "") => Some(BankRoute::CreateAccount),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .strip_suffix("/balance")
                .and_then(|id| id.parse().ok())
                .map(BankRoute::GetBalance)
                .or_else(|| {
                    id_path
                        .strip_prefix('/')?
                        .strip_suffix("/credit-card-balance")
                        .and_then(|id| id.parse().ok())
                        .map(BankRoute::GetCreditCardBalance)
                })
                .or_else(|| {
                    id_path
                        .strip_prefix('/')?
                        .strip_suffix("/settleable-items")
                        .and_then(|id| id.parse().ok())
                        .map(BankRoute::GetSettleableItems)
                })
                .or_else(|| {
                    id_path
                        .strip_prefix('/')?
                        .parse()
                        .ok()
                        .map(BankRoute::GetAccount)
                }),
            ("PUT", id_path) => id_path
                .strip_prefix('/')?
                .strip_suffix("/members")
                .and_then(|id| id.parse().ok())
                .map(BankRoute::UpdateAccountMembers)
                .or_else(|| {
                    id_path
                        .strip_prefix('/')?
                        .parse()
                        .ok()
                        .map(BankRoute::UpdateAccount)
                }),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::DeleteAccount),
            _ => None,
        };
    }

    // specs/038-bank-reconciliation: "/records/{recordId}/..." en vez de
    // "/{importId}/records" (ya usado por BankRoute::GetRecords, plural, para listar los
    // registros de UN import) — evita colisión de forma deliberada.
    if let Some(rest) = path.strip_prefix("/api/bank-imports/records/") {
        return match method {
            "GET" => rest
                .strip_suffix("/candidates")
                .and_then(|id| id.parse().ok())
                .map(BankRoute::GetCandidates)
                .or_else(|| {
                    rest.strip_suffix("/group-candidates")
                        .and_then(|id| id.parse().ok())
                        .map(BankRoute::GetGroupCandidates)
                }),
            "POST" => rest
                .strip_suffix("/reconcile")
                .and_then(|id| id.parse().ok())
                .map(BankRoute::Reconcile),
            _ => None,
        };
    }

    if path == "/api/reconciliation-quality-overview" && method == "GET" {
        return Some(BankRoute::GetQualityOverview);
    }

    if let Some(rest) = path.strip_prefix("/api/credit-card-settlements") {
        return match (method, rest) {
            ("POST", "") | ("POST", "/") => Some(BankRoute::CreateSettlement),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::DeleteSettlement),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/internal-transfers") {
        return match (method, rest) {
            ("POST", "") | ("POST", "/") => Some(BankRoute::CreateInternalTransfer),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::DeleteInternalTransfer),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/reconciliation-groups") {
        return match (method, rest) {
            ("POST", "") | ("POST", "/") => Some(BankRoute::CreateReconciliationGroup),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::GetReconciliationGroup),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::DeleteReconciliationGroup),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/bank-reconciliations") {
        return match (method, rest) {
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::DeleteReconciliation),
            _ => None,
        };
    }

    if let Some(rest) = path.strip_prefix("/api/bank-imports") {
        return match (method, rest) {
            ("GET", "") | ("GET", "/") => Some(BankRoute::ListImports),
            ("POST", "/upload") => Some(BankRoute::Upload),
            ("GET", id_path) => id_path
                .strip_prefix('/')?
                .strip_suffix("/records")
                .and_then(|id| id.parse().ok())
                .map(BankRoute::GetRecords)
                .or_else(|| {
                    id_path
                        .strip_prefix('/')?
                        .strip_suffix("/review")
                        .and_then(|id| id.parse().ok())
                        .map(BankRoute::GetReview)
                })
                .or_else(|| {
                    id_path
                        .strip_prefix('/')?
                        .parse()
                        .ok()
                        .map(BankRoute::GetImport)
                }),
            ("POST", id_path) => id_path
                .strip_prefix('/')?
                .strip_suffix("/confirm")
                .and_then(|id| id.parse().ok())
                .map(BankRoute::Confirm),
            ("DELETE", id_path) => id_path
                .strip_prefix('/')?
                .parse()
                .ok()
                .map(BankRoute::DeleteImport),
            _ => None,
        };
    }

    None
}

/// Todas las operaciones exigen sesión válida (FR-011 de `specs/024-agent-bank-import`).
/// `async` desde specs/052 T02 (antes síncrona) — solo `BankRoute::LearnFormat` necesita el
/// `.await` de la llamada a IA; el resto de ramas no cambian de comportamiento.
async fn handle_bank_route(
    conn: &rusqlite::Connection,
    data_dir: &std::path::Path,
    session_signer: &SessionSigner,
    route: BankRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    let claims = require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        BankRoute::ListBanks => {
            serde_json::to_vec(&domain::banks::list_banks(conn).map_err(domain_error_to_status)?)
                .map_err(|_| 500u16)?
        }
        BankRoute::GetBank(id) => {
            serde_json::to_vec(&domain::banks::get_bank(conn, id).map_err(domain_error_to_status)?)
                .map_err(|_| 500u16)?
        }
        BankRoute::CreateBank => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::banks::create_bank(conn, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::UpdateBank(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::banks::update_bank(conn, id, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::DeleteBank(id) => {
            domain::banks::delete_bank(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        BankRoute::ListAccounts => {
            let filter = parse_body_or_default(plaintext)?;
            serde_json::to_vec(
                &domain::banks::list_accounts(conn, &filter).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::GetAccount(id) => serde_json::to_vec(
            &domain::banks::get_account(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::CreateAccount => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::banks::create_account(conn, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::UpdateAccount(id) => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::banks::update_account(conn, id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::UpdateAccountMembers(id) => {
            let request = parse_body_or_default(plaintext)?;
            serde_json::to_vec(
                &domain::banks::update_account_members(conn, id, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::DeleteAccount(id) => {
            domain::banks::delete_account(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        BankRoute::GetBalance(id) => serde_json::to_vec(
            &domain::banks::get_balance(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::ListImports => serde_json::to_vec(
            &domain::bank_import::list_imports(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::Upload => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::bank_import::upload(conn, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::LearnFormat(id) => {
            let request: domain::bank_import::LearnFormatRequest = parse_body(plaintext)?;
            // `learn_format` toma la conexión por valor (evita que el futuro no sea `Send` por
            // mantener viva una `&Connection` a través del `.await` de la llamada a IA) — se
            // abre una conexión nueva sobre el mismo fichero (WAL, seguro entre conexiones),
            // mismo patrón que `TicketRoute::ProcessImage`.
            let own_conn =
                crate::storage::open(&data_dir.join("gastos-agent.sqlite")).map_err(|_| 500u16)?;
            serde_json::to_vec(
                &domain::bank_import::learn_format(own_conn, id, &request.content_base64)
                    .await
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::GetImport(id) => serde_json::to_vec(
            &domain::bank_import::get_import(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::GetRecords(id) => serde_json::to_vec(
            &domain::bank_import::list_records(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::GetReview(id) => serde_json::to_vec(
            &domain::bank_import::get_review(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::Confirm(id) => {
            let request = parse_body_or_default(plaintext)?;
            serde_json::to_vec(
                &domain::bank_import::confirm(conn, id, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::DeleteImport(id) => {
            domain::bank_import::delete_import(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        BankRoute::GetCandidates(record_id) => serde_json::to_vec(
            &domain::bank_reconciliation::suggest_candidates(conn, record_id)
                .map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::Reconcile(record_id) => {
            let request: domain::bank_reconciliation::ReconcileRequest = parse_body(plaintext)?;
            let response = match (request.ticket_id, request.periodic_expense_id) {
                (Some(ticket_id), None) => domain::bank_reconciliation::link_ticket(
                    conn,
                    record_id,
                    ticket_id,
                    &request.match_type,
                    request.match_confidence,
                ),
                (None, Some(periodic_expense_id)) => {
                    let Some(expected_next_date) = request.periodic_expense_next_date.as_deref()
                    else {
                        return Err(400);
                    };
                    domain::bank_reconciliation::link_periodic_expense(
                        conn,
                        record_id,
                        periodic_expense_id,
                        expected_next_date,
                        &request.match_type,
                        request.match_confidence,
                        claims.sub,
                    )
                }
                _ => return Err(400),
            }
            .map_err(domain_error_to_status)?;
            serde_json::to_vec(&response).map_err(|_| 500u16)?
        }
        BankRoute::DeleteReconciliation(id) => {
            domain::bank_reconciliation::unlink(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        BankRoute::GetCreditCardBalance(id) => serde_json::to_vec(
            &domain::credit_card_settlements::pending_balance(conn, id)
                .map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::GetSettleableItems(id) => serde_json::to_vec(
            &domain::credit_card_settlements::settleable_items(conn, id)
                .map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::CreateSettlement => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::credit_card_settlements::create(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::DeleteSettlement(id) => {
            domain::credit_card_settlements::delete(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        BankRoute::CreateInternalTransfer => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::internal_transfers::create(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::DeleteInternalTransfer(id) => {
            domain::internal_transfers::delete(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        BankRoute::CreateReconciliationGroup => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::reconciliation_groups::create(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BankRoute::GetReconciliationGroup(id) => serde_json::to_vec(
            &domain::reconciliation_groups::get(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::DeleteReconciliationGroup(id) => {
            domain::reconciliation_groups::delete(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
        BankRoute::GetGroupCandidates(record_id) => serde_json::to_vec(
            &domain::reconciliation_groups::suggest_group_candidates(conn, record_id)
                .map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BankRoute::GetQualityOverview => serde_json::to_vec(
            &domain::reconciliation_groups::quality_overview(conn)
                .map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
    };

    Ok(body)
}

// --- Dashboard (specs/025-agent-dashboard) --------------------------------------------------------

fn handle_dashboard_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;
    let query = parse_body(plaintext)?;
    serde_json::to_vec(
        &domain::dashboard::get_summary(conn, &query).map_err(domain_error_to_status)?,
    )
    .map_err(|_| 500u16)
}

// --- Informes (specs/026-agent-reports) -----------------------------------------------------------

enum ReportRoute {
    Get(String),
    Export(String),
}

fn parse_report_route(operation: &str) -> Option<ReportRoute> {
    let (method, path) = operation.split_once(' ')?;
    if method != "GET" {
        return None;
    }
    let rest = path.strip_prefix("/api/reports/")?;
    if let Some(report_type) = rest.strip_suffix("/export") {
        return Some(ReportRoute::Export(report_type.to_string()));
    }
    Some(ReportRoute::Get(rest.to_string()))
}

fn handle_report_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: ReportRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;
    let filter = parse_body_or_default(plaintext)?;

    match route {
        ReportRoute::Get(report_type) => {
            let report = domain::reports::get_report(conn, &report_type, &filter)
                .map_err(domain_error_to_status)?;
            serde_json::to_vec(&report).map_err(|_| 500u16)
        }
        ReportRoute::Export(report_type) => {
            let csv = domain::reports::export_csv(conn, &report_type, &filter)
                .map_err(domain_error_to_status)?;
            serde_json::to_vec(&serde_json::json!({ "csv": csv })).map_err(|_| 500u16)
        }
    }
}

// --- Gastos recurrentes (specs/041-common-report-filters, US4) ---------------------------------

fn handle_recurring_expenses_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;
    let proposals =
        domain::recurring_expenses::list_proposals(conn).map_err(domain_error_to_status)?;
    serde_json::to_vec(&proposals).map_err(|_| 500u16)
}

// --- Evolución de precios e IPC personal (specs/042-personal-price-index) ----------------------

enum PriceIndexRoute {
    GetEvolution,
    GetSpendDecomposition,
    GetSettings,
    SetSettings,
    GetIpc,
    CompareEstablishments,
}

fn parse_price_index_route(operation: &str) -> Option<PriceIndexRoute> {
    match operation {
        "GET /api/price-index/evolution" => Some(PriceIndexRoute::GetEvolution),
        "GET /api/price-index/spend-decomposition" => Some(PriceIndexRoute::GetSpendDecomposition),
        "GET /api/price-index/settings" => Some(PriceIndexRoute::GetSettings),
        "PUT /api/price-index/settings" => Some(PriceIndexRoute::SetSettings),
        "GET /api/price-index/ipc" => Some(PriceIndexRoute::GetIpc),
        "GET /api/price-index/establishment-comparison" => {
            Some(PriceIndexRoute::CompareEstablishments)
        }
        _ => None,
    }
}

/// FR-002/FR-004: sin `fromDate`/`toDate`, todo el histórico disponible (mismo criterio que el
/// resto de rutas de fecha opcional del sistema).
const PRICE_INDEX_MIN_DATE: &str = "0000-01-01";
const PRICE_INDEX_MAX_DATE: &str = "9999-12-31";

fn handle_price_index_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: PriceIndexRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;
    match route {
        PriceIndexRoute::GetEvolution => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Query {
                generic_article_id: i64,
                from_date: Option<String>,
                to_date: Option<String>,
            }
            let q: Query = parse_body(plaintext)?;
            let from = q
                .from_date
                .unwrap_or_else(|| PRICE_INDEX_MIN_DATE.to_string());
            let to = q
                .to_date
                .unwrap_or_else(|| PRICE_INDEX_MAX_DATE.to_string());
            let evolution = domain::price_index::article_price_evolution(
                conn,
                q.generic_article_id,
                &from,
                &to,
            )
            .map_err(domain_error_to_status)?;
            serde_json::to_vec(&evolution).map_err(|_| 500u16)
        }
        PriceIndexRoute::GetSpendDecomposition => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Query {
                generic_article_id: Option<i64>,
                category_id: Option<i64>,
                period1_from: String,
                period1_to: String,
                period2_from: String,
                period2_to: String,
            }
            let q: Query = parse_body(plaintext)?;
            let period1 = (q.period1_from.as_str(), q.period1_to.as_str());
            let period2 = (q.period2_from.as_str(), q.period2_to.as_str());
            match (q.generic_article_id, q.category_id) {
                (Some(generic_article_id), None) => {
                    let d = domain::price_index::decompose_article_spend(
                        conn,
                        generic_article_id,
                        period1,
                        period2,
                    )
                    .map_err(domain_error_to_status)?;
                    serde_json::to_vec(&d).map_err(|_| 500u16)
                }
                (None, Some(category_id)) => {
                    let d = domain::price_index::decompose_category_spend(
                        conn,
                        category_id,
                        period1,
                        period2,
                    )
                    .map_err(domain_error_to_status)?;
                    serde_json::to_vec(&d).map_err(|_| 500u16)
                }
                // FR-005: exactamente uno de los dos identificadores, nunca ambos ni ninguno.
                _ => Err(400u16),
            }
        }
        PriceIndexRoute::GetSettings => {
            let s = domain::price_index::get_price_index_settings(conn)
                .map_err(domain_error_to_status)?;
            serde_json::to_vec(&s).map_err(|_| 500u16)
        }
        PriceIndexRoute::SetSettings => {
            let new_settings: domain::price_index::PriceIndexSettings = parse_body(plaintext)?;
            let s = domain::price_index::set_price_index_settings(conn, new_settings)
                .map_err(domain_error_to_status)?;
            serde_json::to_vec(&s).map_err(|_| 500u16)
        }
        PriceIndexRoute::GetIpc => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Query {
                to_date: String,
            }
            let q: Query = parse_body(plaintext)?;
            let ipc = domain::price_index::compute_personal_ipc(conn, &q.to_date)
                .map_err(domain_error_to_status)?;
            serde_json::to_vec(&ipc).map_err(|_| 500u16)
        }
        PriceIndexRoute::CompareEstablishments => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Query {
                generic_article_id: i64,
                from_date: Option<String>,
                to_date: Option<String>,
            }
            let q: Query = parse_body(plaintext)?;
            let from = q
                .from_date
                .unwrap_or_else(|| PRICE_INDEX_MIN_DATE.to_string());
            let to = q
                .to_date
                .unwrap_or_else(|| PRICE_INDEX_MAX_DATE.to_string());
            let comparison = domain::price_index::compare_establishment_prices(
                conn,
                q.generic_article_id,
                &from,
                &to,
            )
            .map_err(domain_error_to_status)?;
            serde_json::to_vec(&comparison).map_err(|_| 500u16)
        }
    }
}

// --- Copias de seguridad (specs/028-agent-backups) ------------------------------------------------

enum BackupRoute {
    List,
    Trigger,
    Restore(String),
    GetSettings,
    UpdateSettings,
    GetStatus,
}

fn parse_backup_route(operation: &str) -> Option<BackupRoute> {
    let (method, path) = operation.split_once(' ')?;
    let rest = path.strip_prefix("/api/backups")?;

    match (method, rest) {
        ("GET", "") | ("GET", "/") => Some(BackupRoute::List),
        ("POST", "/trigger") => Some(BackupRoute::Trigger),
        ("GET", "/settings") => Some(BackupRoute::GetSettings),
        ("PUT", "/settings") => Some(BackupRoute::UpdateSettings),
        ("GET", "/status") => Some(BackupRoute::GetStatus),
        ("POST", rest) => rest
            .strip_prefix('/')?
            .strip_suffix("/restore")
            .map(|filename| BackupRoute::Restore(filename.to_string())),
        _ => None,
    }
}

async fn handle_backup_route(
    conn: &rusqlite::Connection,
    data_dir: &std::path::Path,
    session_signer: &SessionSigner,
    route: BackupRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        // FR-... : el baseline .NET envuelve la lista en `{ backups: [...] }`
        // (`BackupListResponse`, `BackupsController.List`), no un array desnudo — el frontend
        // (`types.ts::BackupListResponse`, compartido con el modo self-hosted) lee `.backups`
        // directamente. Bug real encontrado en la UAT combinada de specs/029-032: el array
        // desnudo original rompía la pestaña "Copias de seguridad" con
        // "Cannot read properties of undefined (reading 'length')".
        BackupRoute::List => {
            let backups =
                domain::backups::list_backups(conn, data_dir).map_err(domain_error_to_status)?;
            serde_json::to_vec(&serde_json::json!({ "backups": backups })).map_err(|_| 500u16)?
        }
        // Mismo motivo: el baseline .NET añade `message` (`TriggerBackupResponse`), no solo el
        // `BackupInfo` — el frontend lo espera aunque no rompa si falta (a diferencia de `List`).
        BackupRoute::Trigger => {
            let info =
                domain::backups::create_backup(conn, data_dir).map_err(domain_error_to_status)?;
            // specs/035-agent-telegram-backup-upload: `resolve_telegram_upload_target` es
            // síncrona y se llama aquí, ANTES del único `.await` de este bloque — mismo patrón
            // que `run_daily_loop` (ver la nota en `domain::backups::create_backup`: un
            // `&Connection` no puede cruzar un `.await` sin arriesgar romper `Send` si esta ruta
            // llegara a ejecutarse alguna vez dentro de una tarea spawneada).
            if let Some((channel_id, bot_token)) =
                domain::backups::resolve_telegram_upload_target(conn, &info.filename)
            {
                if let Ok(backup_dir) = domain::backups::resolve_backup_dir(conn, data_dir) {
                    let path = backup_dir.join(&info.filename);
                    domain::backups::upload_backup_to_telegram(
                        channel_id,
                        bot_token,
                        info.filename.clone(),
                        path,
                    )
                    .await;
                }
            }
            serde_json::to_vec(&serde_json::json!({
                "filename": info.filename,
                "date": info.date,
                "sizeBytes": info.size_bytes,
                "message": "Backup created successfully",
            }))
            .map_err(|_| 500u16)?
        }
        BackupRoute::Restore(filename) => {
            domain::backups::restore_backup(conn, data_dir, &filename)
                .map_err(domain_error_to_status)?;
            Vec::new()
        }
        BackupRoute::GetSettings => serde_json::to_vec(
            &domain::backups::get_settings(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        BackupRoute::UpdateSettings => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::backups::update_settings(conn, request).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        BackupRoute::GetStatus => {
            serde_json::to_vec(&domain::backups::get_status(conn).map_err(domain_error_to_status)?)
                .map_err(|_| 500u16)?
        }
    };

    Ok(body)
}

// --- Semillas y reinicio (odd/tasks/065-seed-options.md) ----------------------------------------

enum SeedRoute {
    Status,
    LoadBase,
    LoadDemo,
    Reset,
}

fn parse_seed_route(operation: &str) -> Option<SeedRoute> {
    match operation {
        "GET /api/seed/status" => Some(SeedRoute::Status),
        "POST /api/seed/base" => Some(SeedRoute::LoadBase),
        "POST /api/seed/demo" => Some(SeedRoute::LoadDemo),
        "POST /api/seed/reset" => Some(SeedRoute::Reset),
        _ => None,
    }
}

/// Las cuatro operaciones son solo para administradores: sesión válida (401) y rol `Admin` (403).
fn handle_seed_route(
    conn: &rusqlite::Connection,
    data_dir: &std::path::Path,
    session_signer: &SessionSigner,
    route: SeedRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    let claims = require_session(session_signer, plaintext)?;
    if claims.role != "Admin" {
        return Err(403);
    }

    let body = match route {
        SeedRoute::Status => {
            serde_json::to_vec(&domain::seed_control::status(conn).map_err(domain_error_to_status)?)
        }
        SeedRoute::LoadBase => serde_json::to_vec(
            &domain::seed_control::load_base(conn).map_err(domain_error_to_status)?,
        ),
        SeedRoute::LoadDemo => serde_json::to_vec(
            &domain::seed_control::load_demo(conn).map_err(domain_error_to_status)?,
        ),
        SeedRoute::Reset => {
            #[derive(serde::Deserialize)]
            struct ResetRequest {
                confirm: String,
            }
            let request: ResetRequest = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::seed_control::reset(conn, data_dir, &request.confirm)
                    .map_err(domain_error_to_status)?,
            )
        }
    };
    body.map_err(|_| 500u16)
}

// --- Aportaciones familiares (specs/040-family-contributions, US2) --------------------------------

enum FamilyContributionRoute {
    ListProposed,
    Create,
    Confirm(i64),
    Delete(i64),
}

fn parse_family_contribution_route(operation: &str) -> Option<FamilyContributionRoute> {
    let (method, path) = operation.split_once(' ')?;
    let rest = path.strip_prefix("/api/family-contributions")?;

    match (method, rest) {
        ("GET", "/proposed") => Some(FamilyContributionRoute::ListProposed),
        ("POST", "") | ("POST", "/") => Some(FamilyContributionRoute::Create),
        ("POST", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/confirm")
            .and_then(|id| id.parse().ok())
            .map(FamilyContributionRoute::Confirm),
        ("DELETE", id_path) => id_path
            .strip_prefix('/')?
            .parse()
            .ok()
            .map(FamilyContributionRoute::Delete),
        _ => None,
    }
}

fn handle_family_contribution_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: FamilyContributionRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        FamilyContributionRoute::ListProposed => serde_json::to_vec(
            &domain::family_contributions::list_proposed(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        FamilyContributionRoute::Create => {
            let request = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::family_contributions::create(conn, request)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        FamilyContributionRoute::Confirm(id) => serde_json::to_vec(
            &domain::family_contributions::confirm(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        FamilyContributionRoute::Delete(id) => {
            domain::family_contributions::delete(conn, id).map_err(domain_error_to_status)?;
            Vec::new()
        }
    };

    Ok(body)
}

// --- Prompts MCP estándar (specs/043-mcp-standard-prompts) -------------------------------------

enum McpPromptsRoute {
    /// `GET /api/mcp-prompts` — catálogo completo, públicos y privados (T002).
    ListAll,
    /// `POST /api/mcp-prompts` (T008).
    Create,
    /// `PUT /api/mcp-prompts/{id}` (T009).
    Update(i64),
    /// `PUT /api/mcp-prompts/{id}/visibility` (T010).
    SetVisibility(i64),
    /// `POST /api/mcp-prompts/{id}/restore` (T011).
    Restore(i64),
    /// `GET /api/mcp-prompts/public` — solo `is_public = true`, consumida por `mcp-gateway`
    /// (T005/T006).
    ListPublic,
    /// `GET /api/mcp-prompts/public/{name}` — argumentos como cuerpo JSON (T004/T006).
    GetPublicByName(String),
}

fn parse_mcp_prompts_route(operation: &str) -> Option<McpPromptsRoute> {
    let (method, path) = operation.split_once(' ')?;
    let rest = path.strip_prefix("/api/mcp-prompts")?;

    match (method, rest) {
        ("GET", "") | ("GET", "/") => Some(McpPromptsRoute::ListAll),
        ("POST", "") | ("POST", "/") => Some(McpPromptsRoute::Create),
        ("GET", "/public") => Some(McpPromptsRoute::ListPublic),
        ("GET", rest) if rest.starts_with("/public/") => rest
            .strip_prefix("/public/")
            .filter(|name| !name.is_empty())
            .map(|name| McpPromptsRoute::GetPublicByName(name.to_string())),
        ("PUT", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/visibility")
            .and_then(|id| id.parse().ok())
            .map(McpPromptsRoute::SetVisibility)
            .or_else(|| {
                id_path
                    .strip_prefix('/')?
                    .parse()
                    .ok()
                    .map(McpPromptsRoute::Update)
            }),
        ("POST", id_path) => id_path
            .strip_prefix('/')?
            .strip_suffix("/restore")
            .and_then(|id| id.parse().ok())
            .map(McpPromptsRoute::Restore),
        _ => None,
    }
}

/// data-model.md: forma que espera `rmcp::model::Prompt` (`name`, `description`, `arguments`) —
/// el `mcp-gateway` construye el tipo real de `rmcp` a partir de este JSON genérico (research.md
/// Decisión 5, el agente no depende de `rmcp`).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct McpPromptSummary {
    name: String,
    description: Option<String>,
    arguments: Vec<domain::mcp_prompts::PromptArgumentDef>,
}

impl From<&domain::mcp_prompts::McpPrompt> for McpPromptSummary {
    fn from(p: &domain::mcp_prompts::McpPrompt) -> Self {
        McpPromptSummary {
            name: p.name.clone(),
            description: p.description.clone(),
            arguments: p.arguments.clone(),
        }
    }
}

fn handle_mcp_prompts_route(
    conn: &rusqlite::Connection,
    session_signer: &SessionSigner,
    route: McpPromptsRoute,
    plaintext: &[u8],
) -> Result<Vec<u8>, u16> {
    require_session(session_signer, plaintext)?;

    let body: Vec<u8> = match route {
        McpPromptsRoute::ListAll => serde_json::to_vec(
            &domain::mcp_prompts::list_all(conn).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        McpPromptsRoute::Create => {
            let input = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::mcp_prompts::create(conn, input).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        McpPromptsRoute::Update(id) => {
            let input = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::mcp_prompts::update(conn, id, input).map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        McpPromptsRoute::SetVisibility(id) => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Body {
                is_public: bool,
            }
            let req: Body = parse_body(plaintext)?;
            serde_json::to_vec(
                &domain::mcp_prompts::set_visibility(conn, id, req.is_public)
                    .map_err(domain_error_to_status)?,
            )
            .map_err(|_| 500u16)?
        }
        McpPromptsRoute::Restore(id) => serde_json::to_vec(
            &domain::mcp_prompts::restore_factory(conn, id).map_err(domain_error_to_status)?,
        )
        .map_err(|_| 500u16)?,
        McpPromptsRoute::ListPublic => {
            let public = domain::mcp_prompts::list_public(conn).map_err(domain_error_to_status)?;
            let summaries: Vec<McpPromptSummary> =
                public.iter().map(McpPromptSummary::from).collect();
            serde_json::to_vec(&summaries).map_err(|_| 500u16)?
        }
        McpPromptsRoute::GetPublicByName(name) => {
            #[derive(serde::Deserialize, Default)]
            struct Query {
                #[allow(dead_code)]
                token: Option<String>,
                #[serde(flatten)]
                args: std::collections::HashMap<String, String>,
            }
            let query: Query = parse_body_or_default(plaintext)?;
            let prompt = domain::mcp_prompts::get_public_by_name(conn, &name)
                .map_err(domain_error_to_status)?
                .ok_or(404u16)?;
            let resolved = domain::mcp_prompts::ResolvedPrompt {
                name: prompt.name,
                description: prompt.description,
                content: domain::mcp_prompts::resolve_content(&prompt.content, &query.args),
            };
            serde_json::to_vec(&resolved).map_err(|_| 500u16)?
        }
    };

    Ok(body)
}

fn parse_body<T: serde::de::DeserializeOwned>(plaintext: &[u8]) -> Result<T, u16> {
    serde_json::from_slice(plaintext).map_err(|_| 400u16)
}

fn parse_body_or_default<T: serde::de::DeserializeOwned + Default>(
    plaintext: &[u8],
) -> Result<T, u16> {
    Ok(serde_json::from_slice(plaintext).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// specs/037-agent-mcp-server (T009): `dispatch()` exige una `&AgentIdentity` desde esta
    /// spec — clave fija y determinista. specs/061 retiró el puente de Keycloak que la
    /// consumía en `handle_member_route`; se mantiene aquí solo porque la firma pública de
    /// `dispatch()` sigue exigiendo el parámetro (ver su comentario), así que solo hace falta
    /// que compile.
    fn test_identity() -> AgentIdentity {
        AgentIdentity {
            signing_key: ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]),
        }
    }

    #[test]
    fn parsea_rutas_de_tickets_con_id() {
        assert!(matches!(
            parse_ticket_route("GET /api/tickets"),
            Some(TicketRoute::List)
        ));
        assert!(matches!(
            parse_ticket_route("GET /api/tickets/ids"),
            Some(TicketRoute::ListIds)
        ));
        assert!(matches!(
            parse_ticket_route("GET /api/tickets/42"),
            Some(TicketRoute::GetDetail(42))
        ));
        assert!(matches!(
            parse_ticket_route("GET /api/tickets/42/image"),
            Some(TicketRoute::GetImage(42))
        ));
        assert!(matches!(
            parse_ticket_route("POST /api/tickets"),
            Some(TicketRoute::CreateManualExpense)
        ));
        assert!(matches!(
            parse_ticket_route("POST /api/tickets/normalize"),
            Some(TicketRoute::Normalize)
        ));
        assert!(matches!(
            parse_ticket_route("PUT /api/tickets/42/review"),
            Some(TicketRoute::SaveReview(42))
        ));
        assert!(matches!(
            parse_ticket_route("DELETE /api/tickets/42"),
            Some(TicketRoute::Delete(42))
        ));
        assert!(matches!(
            parse_ticket_route("PATCH /api/tickets/42/status"),
            Some(TicketRoute::UpdateStatus(42))
        ));
    }

    #[test]
    fn rutas_desconocidas_no_casan() {
        assert!(parse_ticket_route("GET /api/other").is_none());
        assert!(parse_ticket_route("GET /api/tickets/abc").is_none());
        assert!(parse_ticket_route("POST /api/auth/login").is_none());
    }

    /// Bug real encontrado validando en vivo (specs/018-agent-ticket-lifecycle, con `wrangler dev`
    /// + el agente compilado): el struct interno `NormalizeRequest` no tenía
    /// `#[serde(rename_all = "camelCase")]`, así que exigía `specific_text`/`generic_article_name`
    /// en el JSON en vez de `specificText`/`genericArticleName` (el contrato real,
    /// `contracts/rpc-operations.md`) — toda llamada a `/api/tickets/normalize` fallaba con 400.
    /// Los tests de `domain::tickets` no lo detectaron porque llaman a las funciones de dominio
    /// directamente, sin pasar por la (de)serialización JSON de `dispatch.rs` — este test sí pasa
    /// por el camino completo (`dispatch()`, igual que una petición real) para que no se repita.
    #[tokio::test]
    async fn dispatch_normalize_acepta_el_json_camelcase_del_contrato() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload = serde_json::json!({
            "token": token,
            "specificText": "agua mineral",
            "genericArticleName": null,
        });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, _body) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/tickets/normalize",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 200);
    }

    /// `GET /api/auth/me` (specs/029-agent-rest-api-auth FR-001): devuelve el perfil del miembro
    /// identificado por el `sub` del token, no un eco del username/role del propio token — así
    /// `name` (que no viaja en el JWT) sale correcto.
    #[tokio::test]
    async fn dispatch_auth_me_devuelve_el_perfil_del_miembro_del_token() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, role) VALUES (1, 'ana', 'Ana Admin', 'Admin')",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload = serde_json::json!({ "token": token });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/auth/me",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let body: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();
        assert_eq!(body["id"], 1);
        assert_eq!(body["name"], "Ana Admin");
        assert_eq!(body["username"], "ana");
        assert_eq!(body["role"], "Admin");
    }

    /// specs/037-agent-mcp-server (T013): sin sesión — igual que el login, quien pregunta es
    /// `mcp-gateway`, no un Member. `{"token": "..."}` en el payload de este test es solo ruido
    /// (nunca se lee), demostrando justo eso: `GET /api/mcp/status` funciona con cualquier cuerpo.
    #[tokio::test]
    async fn dispatch_mcp_status_no_exige_sesion_y_refleja_mcp_enabled_fr002() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn status(conn: &rusqlite::Connection, cipher: &SessionCipher) -> bool {
            let encrypted = cipher.encrypt(b"{}").unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                &signer,
                cipher,
                "GET /api/mcp/status",
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            assert_eq!(status, 200);
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            let body: serde_json::Value =
                serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();
            body["enabled"].as_bool().unwrap()
        }

        assert!(!status(&conn, &cipher).await);

        // `mcp_enabled` ahora solo se escribe desde `domain::members::update()` (vía el mismo
        // guardado que `is_active`); aquí no hace falta pasar por la ruta completa del miembro
        // para comprobar que `any_mcp_enabled()` refleja el valor de la columna.
        conn.execute("UPDATE members SET mcp_enabled = 1 WHERE id = 1", [])
            .unwrap();
        assert!(status(&conn, &cipher).await);
    }

    /// specs/037-agent-mcp-server (T016, `contracts/account-linking-page.md`): sin sesión (no
    /// lleva `token` en el payload, a diferencia de casi cualquier otra ruta de este fichero) — se
    /// autentica con las credenciales locales del propio cuerpo, igual que el login.
    #[tokio::test]
    async fn dispatch_link_keycloak_sin_sesion_vincula_con_credenciales_locales_fr005() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        domain::members::create(
            &conn,
            domain::members::CreateMemberRequest {
                name: "Ana".into(),
                r#type: "Adult".into(),
                telegram_id: None,
                is_active: true,
                permissions: String::new(),
                monthly_income: 0.0,
                username: Some("ana".into()),
                password: Some("secreto123".into()),
                mcp_enabled: false,
            },
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload = serde_json::json!({
            "username": "ana",
            "password": "secreto123",
            "keycloakSub": "sub-de-keycloak",
        });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/members/link-keycloak",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let member: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();
        assert!(member["mcpLinked"].as_bool().unwrap());

        // Idempotente: repetir la misma vinculación no falla (FR-005).
        let (status, _) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/members/link-keycloak",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
    }

    /// specs/048-local-oauth21-mcp-activation (T03a): `mcp-gateway` la llama durante el paso
    /// `/login` de su nuevo authorization server OAuth 2.1 local, sin ninguna sesión previa — igual
    /// que `handle_login`/`handle_link_keycloak`, es el propio punto de entrada que establece
    /// identidad. Caso feliz: credenciales válidas de un Member activo devuelven 200 con
    /// member_id/username/role.
    #[tokio::test]
    async fn dispatch_verify_credentials_con_credenciales_validas_devuelve_200_con_identidad() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        let created = domain::members::create(
            &conn,
            domain::members::CreateMemberRequest {
                name: "Ana".into(),
                r#type: "Adult".into(),
                telegram_id: None,
                is_active: true,
                permissions: String::new(),
                monthly_income: 0.0,
                username: Some("ana".into()),
                password: Some("secreto123".into()),
                mcp_enabled: false,
            },
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload = serde_json::json!({
            "username": "ana",
            "password": "secreto123",
        });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/members/verify-credentials",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let body: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();
        assert_eq!(body["member_id"].as_i64().unwrap(), created.id);
        assert_eq!(body["username"].as_str().unwrap(), "ana");
        assert_eq!(body["role"].as_str().unwrap(), "User");
    }

    /// specs/048-local-oauth21-mcp-activation (T03a): contraseña incorrecta y usuario inexistente
    /// deben dar exactamente el mismo 401 sin cuerpo — mismo cuidado que cualquier login (RF6.2 de
    /// specs/006), nunca revela cuál de los dos falló.
    #[tokio::test]
    async fn dispatch_verify_credentials_contrasena_incorrecta_y_usuario_inexistente_dan_401_identico(
    ) {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        domain::members::create(
            &conn,
            domain::members::CreateMemberRequest {
                name: "Ana".into(),
                r#type: "Adult".into(),
                telegram_id: None,
                is_active: true,
                permissions: String::new(),
                monthly_income: 0.0,
                username: Some("ana".into()),
                password: Some("secreto123".into()),
                mcp_enabled: false,
            },
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let cipher = SessionCipher::new(&[7u8; 32]);

        let wrong_password = serde_json::json!({
            "username": "ana",
            "password": "incorrecta",
        });
        let encrypted = cipher
            .encrypt(wrong_password.to_string().as_bytes())
            .unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status_wrong_password, body_wrong_password) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/members/verify-credentials",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        let missing_user = serde_json::json!({
            "username": "no-existe",
            "password": "lo-que-sea",
        });
        let encrypted = cipher.encrypt(missing_user.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status_missing_user, body_missing_user) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/members/verify-credentials",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status_wrong_password, 401);
        assert_eq!(status_missing_user, 401);
        assert_eq!(status_wrong_password, status_missing_user);
        assert!(body_wrong_password.is_empty());
        assert!(body_missing_user.is_empty());
    }

    /// specs/048-local-oauth21-mcp-activation (T03a): un Member deshabilitado (`is_active = 0`) da
    /// 401 igual que credenciales inválidas — mismo filtro `is_active = 1` que ya aplica
    /// `auth::login::validate_credentials`, no es necesaria ninguna comprobación extra aquí.
    #[tokio::test]
    async fn dispatch_verify_credentials_miembro_inactivo_da_401() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        domain::members::create(
            &conn,
            domain::members::CreateMemberRequest {
                name: "Bruno".into(),
                r#type: "Adult".into(),
                telegram_id: None,
                is_active: false,
                permissions: String::new(),
                monthly_income: 0.0,
                username: Some("bruno".into()),
                password: Some("secreto123".into()),
                mcp_enabled: false,
            },
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload = serde_json::json!({
            "username": "bruno",
            "password": "secreto123",
        });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, _) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/members/verify-credentials",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 401);
    }

    /// specs/048-local-oauth21-mcp-activation (T03a): a diferencia de las rutas de negocio
    /// (`require_session`), esta operación no exige ningún `token` de sesión en el cuerpo — el
    /// payload cifrado solo lleva username/password, igual que el login normal.
    #[tokio::test]
    async fn dispatch_verify_credentials_no_exige_require_session() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        domain::members::create(
            &conn,
            domain::members::CreateMemberRequest {
                name: "Ana".into(),
                r#type: "Adult".into(),
                telegram_id: None,
                is_active: true,
                permissions: String::new(),
                monthly_income: 0.0,
                username: Some("ana".into()),
                password: Some("secreto123".into()),
                mcp_enabled: false,
            },
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let cipher = SessionCipher::new(&[7u8; 32]);

        // Sin campo "token" en absoluto en el payload — a propósito, para distinguir esta ruta de
        // las de negocio que exigen `require_session`.
        let payload = serde_json::json!({
            "username": "ana",
            "password": "secreto123",
        });
        assert!(payload.get("token").is_none());
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, _) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/members/verify-credentials",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 200);
    }

    /// specs/037-agent-mcp-server (T018): `mcp-gateway` la consulta con el `sub` que ya extrajo de
    /// un token de Keycloak validado — sin sesión, ninguna otra prueba de identidad hace falta
    /// aquí (la identidad ya la certificó Keycloak, esta ruta solo mira `member_keycloak_links`).
    #[tokio::test]
    async fn dispatch_mcp_link_status_refleja_si_el_sub_tiene_vinculo_fr004() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        domain::members::create(
            &conn,
            domain::members::CreateMemberRequest {
                name: "Ana".into(),
                r#type: "Adult".into(),
                telegram_id: None,
                is_active: true,
                permissions: String::new(),
                monthly_income: 0.0,
                username: Some("ana".into()),
                password: Some("secreto123".into()),
                mcp_enabled: false,
            },
        )
        .unwrap();

        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn linked(conn: &rusqlite::Connection, cipher: &SessionCipher, sub: &str) -> bool {
            let encrypted = cipher.encrypt(b"{}").unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                &signer,
                cipher,
                &format!("GET /api/mcp/link-status?sub={sub}"),
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            assert_eq!(status, 200);
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            let body: serde_json::Value =
                serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();
            body["linked"].as_bool().unwrap()
        }

        assert!(!linked(&conn, &cipher, "sub-de-keycloak").await);

        domain::members::link_keycloak_account(&conn, "ana", "secreto123", "sub-de-keycloak")
            .unwrap();
        assert!(linked(&conn, &cipher, "sub-de-keycloak").await);
        assert!(!linked(&conn, &cipher, "otro-sub-cualquiera").await);
    }

    /// specs/037-agent-mcp-server (T019) + specs/061: la propagación a Keycloak (`mcp_bridge::
    /// set_password`) se retiró por ser código muerto — el cambio de contraseña LOCAL debe
    /// aplicarse igual, tanto si el Member está vinculado a Keycloak (`mcp_linked`) como si no,
    /// sin que ese flag cambie el comportamiento en absoluto.
    #[tokio::test]
    async fn dispatch_set_password_cambia_la_contrasena_local_este_o_no_vinculado_a_keycloak() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        let member = domain::members::create(
            &conn,
            domain::members::CreateMemberRequest {
                name: "Ana".into(),
                r#type: "Adult".into(),
                telegram_id: None,
                is_active: true,
                permissions: String::new(),
                monthly_income: 0.0,
                username: Some("ana".into()),
                password: Some("secreto123".into()),
                mcp_enabled: false,
            },
        )
        .unwrap();
        domain::members::link_keycloak_account(&conn, "ana", "secreto123", "sub-de-keycloak")
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(member.id, "ana", "User").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload = serde_json::json!({ "token": token, "password": "nueva123" });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, _) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            &format!("PUT /api/members/{}/password", member.id),
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 200);
        assert!(crate::auth::login::validate_credentials(&conn, "ana", "nueva123").is_ok());
    }

    /// `specs/031-agent-ticket-capture-vision` FR-005 (heredado de `specs/015`): sin
    /// `Vision:ApiKey` configurado, `process-image` falla con un error claro (400), no un 500 ni
    /// un intento real de red.
    #[tokio::test]
    async fn dispatch_process_image_sin_vision_api_key_devuelve_400() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, role) VALUES (1, 'ana', 'Admin')",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload = serde_json::json!({
            "token": token,
            "imageBase64": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"fake-jpeg"),
            "registeredByMemberId": 1,
        });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, _body) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "POST /api/tickets/process-image",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;

        assert_eq!(status, 400);
    }

    #[tokio::test]
    async fn dispatch_member_routes_aceptan_json_camelcase_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, Vec::new());
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        // POST /api/members — camelCase (monthlyIncome/telegramId/isActive), sin credenciales.
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/members",
            serde_json::json!({ "token": token, "name": "Bruno", "monthlyIncome": 1200.0 }),
        )
        .await;
        assert_eq!(status, 200);
        let created: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let member_id = created["id"].as_i64().unwrap();
        assert!(created["username"].is_null());

        // PUT /api/members/{id}/password sin username -> 409 (FR-002)
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("PUT /api/members/{member_id}/password"),
            serde_json::json!({ "token": token, "password": "nueva123" }),
        )
        .await;
        assert_eq!(status, 409);

        // GET /api/members incluye el miembro creado
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/members",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let list: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(list
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["id"] == member_id));

        // DELETE /api/members/{id} inexistente -> 404
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            "DELETE /api/members/999999",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 404);
    }

    /// El toggle "MCP activado" viaja ahora en el mismo `PUT /api/members/{id}` que el resto del
    /// guardado del miembro (`isActive`, permisos, etc.), ya no en su propia ruta `.../mcp` — de
    /// extremo a extremo sigue sin exigir email ni depender de ningún `mcp-gateway`/Keycloak real
    /// (specs/048 dejó el gate real de `/mcp` en validación 100% local; specs/061 retiró el
    /// aprovisionamiento muerto que seguía llamando a Keycloak al activar/desactivar). La
    /// respuesta ya no lleva `keycloakWarning`.
    #[tokio::test]
    async fn dispatch_update_con_mcp_enabled_aplica_el_cambio_local_sin_keycloak() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, serde_json::Value) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, serde_json::Value::Null);
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            let decrypted = cipher.decrypt(&encrypted_body).unwrap();
            (status, serde_json::from_slice(&decrypted).unwrap())
        }

        // Activar SIN email -> 200 (specs/061: ya no se exige ni se usa para nada).
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "PUT /api/members/1",
            serde_json::json!({ "token": token, "name": "Ana", "mcpEnabled": true }),
        )
        .await;
        assert_eq!(status, 200);
        assert!(body["mcpEnabled"].as_bool().unwrap());
        assert!(body.get("keycloakWarning").is_none());

        // Desactivar -> 200, mcp_enabled=false.
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "PUT /api/members/1",
            serde_json::json!({ "token": token, "name": "Ana", "mcpEnabled": false }),
        )
        .await;
        assert_eq!(status, 200);
        assert!(!body["mcpEnabled"].as_bool().unwrap());
    }

    #[tokio::test]
    async fn dispatch_provider_y_location_routes_aceptan_json_camelcase() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, Vec::new());
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/providers",
            serde_json::json!({ "token": token, "name": "Mercadona", "type": "Supermercado", "isActive": true }),
        )
        .await;
        assert_eq!(status, 200);
        let provider: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let provider_id = provider["id"].as_i64().unwrap();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/locations",
            serde_json::json!({ "token": token, "providerId": provider_id, "name": "Central", "isActive": true }),
        )
        .await;
        assert_eq!(status, 200);
        let location: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(location["providerId"], provider_id);

        // FR-002: no se puede borrar un proveedor con ubicaciones asociadas.
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("DELETE /api/providers/{provider_id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 409);
    }

    #[tokio::test]
    async fn dispatch_catalog_routes_aceptan_json_camelcase() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, Vec::new());
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/genericarticles",
            serde_json::json!({ "token": token, "name": "Leche", "isActive": true }),
        )
        .await;
        assert_eq!(status, 200);
        let article: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(article["origin"], "Manual");
        let article_id = article["id"].as_i64().unwrap();

        // FR-001: nombre duplicado -> 409.
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/genericarticles",
            serde_json::json!({ "token": token, "name": "Leche", "isActive": true }),
        )
        .await;
        assert_eq!(status, 409);

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/articleequivalences",
            serde_json::json!({ "token": token, "specificText": "leche x", "genericArticleId": article_id }),
        )
        .await;
        assert_eq!(status, 200);
        let equivalence: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(equivalence["genericArticleId"], article_id);
    }

    #[tokio::test]
    async fn dispatch_settings_routes_aceptan_json_camelcase_y_hacen_upsert() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            "PUT /api/settings",
            serde_json::json!({ "token": token, "settings": [{ "key": "Vision:Provider", "value": "openai" }] }),
        )
        .await;
        assert_eq!(status, 200);

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/settings",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let payload: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(payload["settings"][0]["key"], "Vision:Provider");
        assert_eq!(payload["settings"][0]["value"], "openai");
    }

    #[tokio::test]
    async fn dispatch_periodic_expense_routes_aceptan_json_camelcase() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, Vec::new());
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/periodicexpenses",
            serde_json::json!({
                "token": token, "name": "Alquiler", "amount": 500.0, "periodicity": "Monthly",
                "nextDate": "2026-09-01", "isActive": true,
                "expenseSplits": [{ "memberId": 1, "percentage": 100.0, "amount": 500.0 }],
            }),
        )
        .await;
        assert_eq!(status, 200);
        let created: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(created["expenseSplits"][0]["memberId"], 1);
        let id = created["id"].as_i64().unwrap();

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("DELETE /api/periodicexpenses/{id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/periodicexpenses/{id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 404);
    }

    #[tokio::test]
    async fn dispatch_bank_import_flow_de_extremo_a_extremo_con_json_camelcase() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, Vec::new());
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/banks",
            serde_json::json!({ "token": token, "name": "BBVA", "isActive": true }),
        )
        .await;
        assert_eq!(status, 200);
        let bank_id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"]
            .as_i64()
            .unwrap();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bankaccounts",
            serde_json::json!({ "token": token, "bankId": bank_id, "isActive": true, "initialBalance": 0.0, "memberIds": [1] }),
        )
        .await;
        assert_eq!(status, 200);
        let account_id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"]
            .as_i64()
            .unwrap();

        let csv = "fecha,descripcion,importe\n2026-02-01,Compra,-20.0\n";
        let content_base64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, csv);
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bank-imports/upload",
            serde_json::json!({ "token": token, "bankId": bank_id, "bankAccountId": account_id, "fileName": "x.csv", "contentBase64": content_base64 }),
        )
        .await;
        assert_eq!(status, 200);
        let import: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(import["status"], "Parsed");
        assert_eq!(import["recordCount"], 1);
        let import_id = import["id"].as_i64().unwrap();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bank-imports/{import_id}/review"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let review: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let record_id = review["records"][0]["id"].as_i64().unwrap();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/bank-imports/{import_id}/confirm"),
            serde_json::json!({ "token": token, "confirmedRecordIds": [record_id] }),
        )
        .await;
        assert_eq!(status, 200);
        let confirm: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(confirm["ticketsCreated"], 1);

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bankaccounts/{account_id}/balance"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let balance: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(balance["currentBalance"], -20.0);
    }

    /// specs/038-bank-reconciliation: flujo completo de extremo a extremo — vincular a ticket
    /// existente (US1), consultar desde el ticket (FR-011), deshacer y volver a vincular
    /// (FR-008), sugerencias (US2), y vincular a gasto periódico (US4).
    #[tokio::test]
    async fn dispatch_bank_reconciliation_flow_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, Vec::new());
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        // --- Preparación: banco/cuenta + un ticket manual ya existente ---------------------------
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/banks",
            serde_json::json!({ "token": token, "name": "BBVA", "isActive": true }),
        )
        .await;
        let bank_id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"]
            .as_i64()
            .unwrap();
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bankaccounts",
            serde_json::json!({ "token": token, "bankId": bank_id, "isActive": true, "initialBalance": 0.0, "memberIds": [1] }),
        )
        .await;
        let account_id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"]
            .as_i64()
            .unwrap();

        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES ('Super', '2026-08-20', 45.30, 1, 'Completed', 'Pending', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        let existing_ticket_id = conn.last_insert_rowid();

        let csv = "fecha,descripcion,importe\n2026-08-20,Super,-45.30\n";
        let content_base64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, csv);
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bank-imports/upload",
            serde_json::json!({ "token": token, "bankId": bank_id, "bankAccountId": account_id, "fileName": "x.csv", "contentBase64": content_base64 }),
        )
        .await;
        let import: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let import_id = import["id"].as_i64().unwrap();
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bank-imports/{import_id}/review"),
            serde_json::json!({ "token": token }),
        )
        .await;
        let review: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let record_id = review["records"][0]["id"].as_i64().unwrap();

        // --- US2: candidatos sugeridos — el ticket ya existente debe aparecer --------------------
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bank-imports/records/{record_id}/candidates"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let candidates: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(candidates["tickets"][0]["ticketId"], existing_ticket_id);

        // --- US1: vincular a ese ticket, en vez de crear uno nuevo -------------------------------
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/bank-imports/records/{record_id}/reconcile"),
            serde_json::json!({ "token": token, "ticketId": existing_ticket_id, "matchType": "Manual" }),
        )
        .await;
        assert_eq!(status, 200);
        let reconciliation: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(reconciliation["ticketId"], existing_ticket_id);
        let reconciliation_id = reconciliation["id"].as_i64().unwrap();

        // no se creó ningún ticket nuevo
        let ticket_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tickets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ticket_count, 1);

        // --- FR-011: consultar la conciliación desde el ticket -----------------------------------
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/tickets/{existing_ticket_id}/reconciliation"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let from_ticket: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(from_ticket["id"], reconciliation_id);

        // --- FR-008: deshacer y volver a vincular -------------------------------------------------
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("DELETE /api/bank-reconciliations/{reconciliation_id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/tickets/{existing_ticket_id}/reconciliation"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(body, b"null");

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/bank-imports/records/{record_id}/reconcile"),
            serde_json::json!({ "token": token, "ticketId": existing_ticket_id, "matchType": "Manual" }),
        )
        .await;
        assert_eq!(status, 200);

        // --- US4: un segundo movimiento se vincula a un gasto periódico -------------------------
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/periodicexpenses",
            serde_json::json!({ "token": token, "name": "Netflix", "amount": 12.0, "periodicity": "Monthly", "nextDate": "2026-08-21", "isActive": true }),
        )
        .await;
        let pe: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let pe_id = pe["id"].as_i64().unwrap();

        let csv2 = "fecha,descripcion,importe\n2026-08-21,Netflix,-12.0\n";
        let content_base64_2 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, csv2);
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bank-imports/upload",
            serde_json::json!({ "token": token, "bankId": bank_id, "bankAccountId": account_id, "fileName": "y.csv", "contentBase64": content_base64_2 }),
        )
        .await;
        let import2: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let import2_id = import2["id"].as_i64().unwrap();
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bank-imports/{import2_id}/review"),
            serde_json::json!({ "token": token }),
        )
        .await;
        let review2: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let record2_id = review2["records"][0]["id"].as_i64().unwrap();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/bank-imports/records/{record2_id}/reconcile"),
            serde_json::json!({
                "token": token,
                "periodicExpenseId": pe_id,
                "periodicExpenseNextDate": "2026-08-21",
                "matchType": "Automatic",
                "matchConfidence": 0.9,
            }),
        )
        .await;
        assert_eq!(status, 200);
        let pe_reconciliation: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(pe_reconciliation["matchType"], "Automatic");
        assert_eq!(pe_reconciliation["matchConfidence"], 0.9);

        let next_date: String = conn
            .query_row(
                "SELECT next_date FROM periodic_expenses WHERE id = ?1",
                [pe_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(next_date, "2026-09-21"); // avanzó un mes
    }

    /// specs/039-advanced-bank-reconciliation: US1 (tarjeta de crédito) + US2 (transferencias
    /// internas), de extremo a extremo.
    #[tokio::test]
    async fn dispatch_advanced_bank_reconciliation_flow_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'ana')", [])
            .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, Vec<u8>) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if body_b64.is_empty() {
                return (status, Vec::new());
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (status, cipher.decrypt(&encrypted_body).unwrap())
        }

        // --- US1: marcar una cuenta como CreditCard, pagar un ticket con ella, liquidar --------
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/banks",
            serde_json::json!({ "token": token, "name": "Visa", "isActive": true }),
        )
        .await;
        let bank_id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"]
            .as_i64()
            .unwrap();
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bankaccounts",
            serde_json::json!({ "token": token, "bankId": bank_id, "isActive": true, "initialBalance": 0.0, "memberIds": [1], "accountType": "CreditCard" }),
        )
        .await;
        let card: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(card["accountType"], "CreditCard");
        let card_id = card["id"].as_i64().unwrap();

        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES ('Compra', '2026-08-10', 30.0, 1, 'Completed', 'Pending', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        let ticket_id = conn.last_insert_rowid();

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/tickets/{ticket_id}/payment-account"),
            serde_json::json!({ "token": token, "accountId": card_id }),
        )
        .await;
        assert_eq!(status, 200);

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bankaccounts/{card_id}/credit-card-balance"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let balance: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(balance["pendingBalance"], 30.0);

        // liquidación: necesita un movimiento real en una cuenta corriente
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bankaccounts",
            serde_json::json!({ "token": token, "bankId": bank_id, "isActive": true, "initialBalance": 0.0, "memberIds": [1] }),
        )
        .await;
        let checking_id = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"]
            .as_i64()
            .unwrap();
        let csv = "fecha,descripcion,importe\n2026-09-01,Liquidacion Visa,-30.0\n";
        let content_base64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, csv);
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/bank-imports/upload",
            serde_json::json!({ "token": token, "bankId": bank_id, "bankAccountId": checking_id, "fileName": "x.csv", "contentBase64": content_base64 }),
        )
        .await;
        let import: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let import_id = import["id"].as_i64().unwrap();
        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bank-imports/{import_id}/review"),
            serde_json::json!({ "token": token }),
        )
        .await;
        let review: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let settlement_record_id = review["records"][0]["id"].as_i64().unwrap();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/credit-card-settlements",
            serde_json::json!({
                "token": token,
                "creditCardAccountId": card_id,
                "settlementRecordId": settlement_record_id,
                "items": [{ "itemType": "Ticket", "itemId": ticket_id, "amountApplied": 30.0 }],
            }),
        )
        .await;
        assert_eq!(status, 200);
        let settlement: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(settlement["isPartial"], false);

        let (_, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bankaccounts/{card_id}/credit-card-balance"),
            serde_json::json!({ "token": token }),
        )
        .await;
        let balance_after: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(balance_after["pendingBalance"], 0.0);

        // --- US2: transferencia interna entre dos cuentas propias -------------------------------
        conn.execute(
            "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count) \
             VALUES (?1, 'y.csv', CURRENT_TIMESTAMP, 'Parsed', 1)",
            [checking_id],
        )
        .unwrap();
        let transfer_import_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, description, amount, status) \
             VALUES (?1, '2026-09-05', 'Traspaso', -200.0, 'Imported')",
            [transfer_import_id],
        )
        .unwrap();
        let outgoing_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, description, amount, status) \
             VALUES (?1, '2026-09-05', 'Traspaso', 200.0, 'Imported')",
            [transfer_import_id],
        )
        .unwrap();
        let incoming_id = conn.last_insert_rowid();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/internal-transfers",
            serde_json::json!({ "token": token, "outgoingRecordId": outgoing_id, "incomingRecordId": incoming_id }),
        )
        .await;
        assert_eq!(status, 200);
        let transfer: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let transfer_id = transfer["id"].as_i64().unwrap();

        // confirmarla como ticket normal ahora debe rechazarse (FR-004/FR-008)
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/bank-imports/{transfer_import_id}/confirm"),
            serde_json::json!({ "token": token, "confirmedRecordIds": [outgoing_id] }),
        )
        .await;
        assert_eq!(status, 409);

        // ambos movimientos siguen consultables
        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/bank-imports/{transfer_import_id}/records"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let records: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(records.as_array().unwrap().len(), 2);

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("DELETE /api/internal-transfers/{transfer_id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);

        // --- US3: un movimiento agrupado contra dos tickets --------------------------------------
        conn.execute(
            "INSERT INTO bank_statement_imports (bank_account_id, file_name, import_date, status, record_count) \
             VALUES (?1, 'z.csv', CURRENT_TIMESTAMP, 'Parsed', 1)",
            [checking_id],
        )
        .unwrap();
        let group_import_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO bank_statement_records (bank_statement_import_id, transaction_date, description, amount, status) \
             VALUES (?1, '2026-09-10', 'Compra agrupada', -50.0, 'Pending')",
            [group_import_id],
        )
        .unwrap();
        let group_record_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES ('A', '2026-09-10', 30.0, 1, 'Completed', 'Pending', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        let group_ticket1 = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES ('B', '2026-09-10', 20.0, 1, 'Completed', 'Pending', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        let group_ticket2 = conn.last_insert_rowid();

        let (status, body) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/reconciliation-groups",
            serde_json::json!({
                "token": token,
                "matchType": "Manual",
                "items": [
                    { "itemType": "BankStatementRecord", "itemId": group_record_id, "amountApplied": 50.0 },
                    { "itemType": "Ticket", "itemId": group_ticket1, "amountApplied": 30.0 },
                    { "itemType": "Ticket", "itemId": group_ticket2, "amountApplied": 20.0 },
                ],
            }),
        )
        .await;
        assert_eq!(status, 200);
        let group: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(group["items"].as_array().unwrap().len(), 3);
        assert_eq!(group["totalDifference"], 0.0);
        let group_id = group["id"].as_i64().unwrap();

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("GET /api/reconciliation-groups/{group_id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("DELETE /api/reconciliation-groups/{group_id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
    }

    #[tokio::test]
    async fn dispatch_dashboard_summary_acepta_json_camelcase() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name) VALUES (1, 'ana', 'Ana')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('T', '2026-08-10', 42.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let payload =
            serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31" });
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);

        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/dashboard/summary",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let body = cipher.decrypt(&encrypted_body).unwrap();
        let summary: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(summary["totalSpent"], 42.0);
    }

    #[tokio::test]
    async fn dispatch_report_routes_aceptan_json_camelcase() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('T', '2026-08-10', 42.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> serde_json::Value {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            assert_eq!(status, 200);
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap()
        }

        let report = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/reports/EvolucionTemporal",
            serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31" }),
        )
        .await;
        assert_eq!(report["tableData"][0]["Gasto Total"], 42.0);

        let export = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/reports/EvolucionTemporal/export",
            serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31" }),
        )
        .await;
        assert!(export["csv"]
            .as_str()
            .unwrap()
            .contains("Periodo,Gasto Total,Tickets"));
    }

    /// specs/041-common-report-filters T011: `reportType: "IngresosGastosAhorro"` de extremo a
    /// extremo — comparación interanual ausente indicada explícitamente (Value::Null, no 0%),
    /// transferencia interna excluida por construcción (research.md Decisión 4: nunca llega a ser
    /// un `Ticket`, así que basta con no sembrar ninguno para probar que no infla los totales).
    #[tokio::test]
    async fn dispatch_ingresos_gastos_ahorro_report_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('Nómina', '2026-08-05', 1000.0, 1, 'Completed', 'Valid', 'Ingreso', 'Manual')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('Compra', '2026-08-10', 400.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let encrypted = cipher
            .encrypt(
                serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31" })
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/reports/IngresosGastosAhorro",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let report: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();

        assert_eq!(report["tableData"][0]["Ingresos"], 1000.0);
        assert_eq!(report["tableData"][0]["Gastos"], 400.0);
        assert_eq!(report["tableData"][0]["Ahorro Neto"], 600.0);
        assert!(report["tableData"][0]["Ingresos (Periodo Anterior)"].is_null());
        assert!(report["tableData"][0]["Ingresos (Interanual)"].is_null());
    }

    /// specs/041-common-report-filters T015: los 3 informes nuevos de US3 funcionan de extremo a
    /// extremo a través del mismo despacho genérico de `/api/reports`.
    #[tokio::test]
    async fn dispatch_informes_us3_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO categories (id, name) VALUES (1, 'Alimentación')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name, category_id) VALUES (1, 'Leche', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO providers (id, name) VALUES (1, 'Mercadona')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (id, description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method, provider_id) \
             VALUES (1, 'Compra', '2026-08-10', 10.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, category, quantity, unit_price, line_total, vat_rate) \
             VALUES (1, 'leche', 'Leche', 'Alimentación', 2, 5.0, 10.0, 0.1)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> serde_json::Value {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            assert_eq!(status, 200);
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap()
        }

        let evolucion = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/reports/EvolucionCategoria",
            serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31", "categoryId": 1 }),
        )
        .await;
        assert_eq!(evolucion["tableData"][0]["Gasto Total"], 10.0);

        let comparacion = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/reports/ComparacionPrecioArticulo",
            serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31", "genericArticleId": 1 }),
        )
        .await;
        assert_eq!(comparacion["tableData"][0]["Establecimiento"], "Mercadona");
        assert_eq!(comparacion["tableData"][0]["Precio Medio"], 5.0);

        let proveedor = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/reports/InformeProveedor",
            serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31", "providerId": 1 }),
        )
        .await;
        assert_eq!(proveedor["chartData"][0]["name"], "Resumen");
        assert_eq!(proveedor["tableData"][0]["Categoría"], "Alimentación");
    }

    /// specs/041-common-report-filters T017: `GET /api/recurring-expenses` de extremo a extremo.
    #[tokio::test]
    async fn dispatch_recurring_expenses_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO providers (id, name) VALUES (1, 'Netflix')", [])
            .unwrap();
        // Fechas relativas a "hoy" (no fijas) — la lógica de negocio compara contra la fecha real
        // (`domain::recurring_expenses::list_proposals`), así que fijar fechas de calendario aquí
        // hace que el test caduque con el tiempo real (bug real encontrado: fallaba en CI el
        // 2026-10-26 con fechas fijas de junio-agosto). Mismo patrón que los tests de
        // `domain/recurring_expenses.rs`.
        let today = time::OffsetDateTime::now_utc().date();
        let d = |offset: i64| {
            let date = today - time::Duration::days(offset);
            format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                date.month() as u8,
                date.day()
            )
        };
        for date in [d(60), d(30), d(0)] {
            conn.execute(
                "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method, provider_id) \
                 VALUES ('Netflix', ?1, 12.99, 1, 'Completed', 'Valid', 'Gasto', 'Manual', 1)",
                [date],
            )
            .unwrap();
        }

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let encrypted = cipher
            .encrypt(serde_json::json!({ "token": token }).to_string().as_bytes())
            .unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/recurring-expenses",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let proposals: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();

        assert_eq!(proposals[0]["label"], "Netflix");
        assert_eq!(proposals[0]["status"], "Active");
        assert_eq!(proposals[0]["occurrences"].as_array().unwrap().len(), 3);
    }

    /// specs/042-personal-price-index T005: `GET /api/price-index/evolution` de extremo a
    /// extremo — precio unitario normalizado (por litro), no el importe de línea.
    #[tokio::test]
    async fn dispatch_price_index_evolution_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES ('Compra', '2026-08-10', 2.40, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit, unit_price, line_total, vat_rate) \
             VALUES (1, 'leche', 'Leche entera', 2.0, 'L', 1.2, 2.40, 0.10)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let encrypted = cipher
            .encrypt(
                serde_json::json!({ "token": token, "genericArticleId": 1 })
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/price-index/evolution",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let evolution: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();

        assert_eq!(evolution["points"][0]["unitPriceNormalized"], 1.2);
        assert_eq!(evolution["points"][0]["unitFamily"], "L");
        assert_eq!(evolution["lastPrice"], 1.2);
        assert_eq!(evolution["excludedLinesCount"], 0);
    }

    /// specs/042-personal-price-index T010: `GET /api/price-index/spend-decomposition` de
    /// extremo a extremo — las 2 variantes (`genericArticleId` y `categoryId`) y el error
    /// explícito cuando se envían los dos identificadores a la vez.
    #[tokio::test]
    async fn dispatch_price_index_spend_decomposition_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO categories (id, name) VALUES (1, 'Alimentación')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name, category_id) VALUES (1, 'Leche entera', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (id, description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES (1, 'Compra', '2026-07-10', 1.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual'), \
                    (2, 'Compra', '2026-08-10', 2.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit, unit_price, line_total, vat_rate) \
             VALUES (1, 'leche', 'Leche entera', 1.0, 'L', 1.0, 1.0, 0.10), \
                    (2, 'leche', 'Leche entera', 2.0, 'L', 1.0, 2.0, 0.10)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            payload: serde_json::Value,
        ) -> (u16, serde_json::Value) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                "GET /api/price-index/spend-decomposition",
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if status != 200 {
                return (status, serde_json::Value::Null);
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (
                status,
                serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap(),
            )
        }

        let base = serde_json::json!({
            "token": token,
            "period1From": "2026-07-01", "period1To": "2026-07-31",
            "period2From": "2026-08-01", "period2To": "2026-08-31",
        });

        let mut by_article = base.clone();
        by_article["genericArticleId"] = serde_json::json!(1);
        let (status, body) = call(&conn, &signer, &cipher, by_article).await;
        assert_eq!(status, 200);
        assert!((body["quantityEffect"].as_f64().unwrap() - 1.0).abs() < 1e-9);

        let mut by_category = base.clone();
        by_category["categoryId"] = serde_json::json!(1);
        let (status, body) = call(&conn, &signer, &cipher, by_category).await;
        assert_eq!(status, 200);
        assert_eq!(body["articles"].as_array().unwrap().len(), 1);

        let mut both = base;
        both["genericArticleId"] = serde_json::json!(1);
        both["categoryId"] = serde_json::json!(1);
        let (status, _) = call(&conn, &signer, &cipher, both).await;
        assert_eq!(status, 400);
    }

    /// specs/042-personal-price-index T015: settings + IPC de extremo a extremo — sin periodo
    /// base configurado da error explícito; tras configurarlo, el índice se calcula.
    #[tokio::test]
    async fn dispatch_price_index_settings_e_ipc_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (id, description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method) \
             VALUES (1, 'Compra', '2026-07-10', 1.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual'), \
                    (2, 'Compra', '2026-08-10', 1.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit, unit_price, line_total, vat_rate) \
             VALUES (1, 'leche', 'Leche entera', 1.0, 'L', 1.0, 1.0, 0.10), \
                    (2, 'leche', 'Leche entera', 1.0, 'L', 1.0, 1.0, 0.10)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, serde_json::Value) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if status != 200 {
                return (status, serde_json::Value::Null);
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            (
                status,
                serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap(),
            )
        }

        // Sin periodo base configurado, el índice falla explícitamente.
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/price-index/ipc",
            serde_json::json!({ "token": token, "toDate": "2026-08-31" }),
        )
        .await;
        assert_eq!(status, 400);

        // Configurar el periodo base.
        let (status, settings) = call(
            &conn,
            &signer,
            &cipher,
            "PUT /api/price-index/settings",
            serde_json::json!({ "token": token, "baseFromDate": "2026-07-01", "baseToDate": "2026-07-31" }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(settings["baseFromDate"], "2026-07-01");

        // Consultarlo de vuelta.
        let (status, settings) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/price-index/settings",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(settings["baseToDate"], "2026-07-31");

        // Ahora el índice sí se calcula.
        let (status, ipc) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/price-index/ipc",
            serde_json::json!({ "token": token, "toDate": "2026-08-31" }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(ipc["indexValue"], 100.0);
    }

    /// specs/042-personal-price-index T019: `GET /api/price-index/establishment-comparison` de
    /// extremo a extremo — precio normalizado por establecimiento.
    #[tokio::test]
    async fn dispatch_price_index_establishment_comparison_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO generic_articles (id, name) VALUES (1, 'Leche entera')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO providers (id, name) VALUES (1, 'Mercadona'), (2, 'Carrefour')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (id, description, ticket_date, total, registered_by_member_id, processing_status, validation_status, type, entry_method, provider_id) \
             VALUES (1, 'Compra', '2026-08-01', 1.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual', 1), \
                    (2, 'Compra', '2026-08-05', 1.2, 1, 'Completed', 'Valid', 'Gasto', 'Manual', 2)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, generic_article, quantity, unit, unit_price, line_total, vat_rate) \
             VALUES (1, 'leche', 'Leche entera', 1.0, 'L', 1.0, 1.0, 0.10), \
                    (2, 'leche', 'Leche entera', 1.0, 'L', 1.2, 1.2, 0.10)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let encrypted = cipher
            .encrypt(
                serde_json::json!({ "token": token, "genericArticleId": 1 })
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/price-index/establishment-comparison",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let comparison: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();

        assert_eq!(comparison["establishments"].as_array().unwrap().len(), 2);
        assert_eq!(comparison["establishments"][0]["label"], "Mercadona");
        assert_eq!(comparison["establishments"][0]["unitPriceNormalized"], 1.0);
    }

    /// specs/040-family-contributions T006: `reportType: "FamilyContributions"` funciona a
    /// través del despacho genérico existente de `/api/reports` (no hace falta tocar el router
    /// — `parse_report_route`/`handle_report_route` ya reenvían cualquier tipo de informe a
    /// `domain::reports::get_report`), sin ningún campo de balance/saldo (FR-006).
    #[tokio::test]
    async fn dispatch_family_contributions_report_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO family_contributions (member_id, amount, contribution_date, source_type, status) \
             VALUES (1, 300.0, '2026-08-10', 'Transfer', 'Confirmed')",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let encrypted = cipher
            .encrypt(
                serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31" })
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/reports/FamilyContributions",
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let report: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();

        assert_eq!(report["tableData"][0]["Aportación"], 300.0);
        assert_eq!(report["tableData"][0]["% Aportación"], 100.0);
        assert!(report["tableData"][0].get("Balance").is_none());
    }

    /// specs/040-family-contributions T010: transferencia registrada → aparece confirmada; gasto
    /// pagado desde cuenta personal → aparece propuesta → confirmar → aparece en el informe US1.
    #[tokio::test]
    async fn dispatch_family_contributions_flow_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, serde_json::Value) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if status != 200 {
                return (status, serde_json::Value::Null);
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            let plaintext = cipher.decrypt(&encrypted_body).unwrap();
            // DELETE devuelve cuerpo vacío (`Vec::new()`) — no hay JSON que parsear.
            let value = if plaintext.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_slice(&plaintext).unwrap()
            };
            (status, value)
        }

        // Transferencia registrada explícitamente → nace Confirmed de inmediato.
        let (status, transfer) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/family-contributions",
            serde_json::json!({
                "token": token,
                "memberId": 1,
                "amount": 300.0,
                "contributionDate": "2026-08-10",
                "sourceType": "Transfer",
            }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(transfer["status"], "Confirmed");

        // Pago directo propuesto (simula lo que T008 inserta automáticamente) → aparece en
        // /proposed, no en la creación directa como Confirmed.
        let (_, proposed_created) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/family-contributions",
            serde_json::json!({
                "token": token,
                "memberId": 1,
                "amount": 50.0,
                "contributionDate": "2026-08-12",
                "sourceType": "DirectPayment",
            }),
        )
        .await;
        assert_eq!(proposed_created["status"], "Proposed");
        let proposed_id = proposed_created["id"].as_i64().unwrap();

        let (status, proposed_list) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/family-contributions/proposed",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(proposed_list.as_array().unwrap().len(), 1);

        // Confirmar la propuesta.
        let (status, confirmed) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/family-contributions/{proposed_id}/confirm"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(confirmed["status"], "Confirmed");

        // El informe US1 ya refleja las dos aportaciones confirmadas (300 + 50).
        let (status, report) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/reports/FamilyContributions",
            serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31" }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(report["tableData"][0]["Aportación"], 350.0);

        // Borrar una aportación.
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("DELETE /api/family-contributions/{proposed_id}"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
    }

    /// specs/040-family-contributions T013: `PUT /api/tickets/{id}/lines/{lineId}/attributions`
    /// — atribuir una línea a un miembro concreto se refleja en el informe US1.
    #[tokio::test]
    async fn dispatch_ticket_line_attributions_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES \
             (1, 'ana', 'Ana', 1), (2, 'bea', 'Bea', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tickets (id, description, ticket_date, total, registered_by_member_id, \
             processing_status, validation_status, type, entry_method) \
             VALUES (1, 'T', '2026-08-10', 100.0, 1, 'Completed', 'Valid', 'Gasto', 'Manual')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ticket_lines (ticket_id, original_text, quantity, unit_price, line_total, vat_rate) \
             VALUES (1, 'línea', 1, 40.0, 40.0, 0.0)",
            [],
        )
        .unwrap();
        let line_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) \
             VALUES (1, 1, 50, 50), (1, 2, 50, 50)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        let encrypted = cipher
            .encrypt(
                serde_json::json!({
                    "token": token,
                    "attributions": [{ "memberId": 1, "proportion": 1.0 }],
                })
                .to_string()
                .as_bytes(),
            )
            .unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status, body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            &format!("PUT /api/tickets/1/lines/{line_id}/attributions"),
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64).unwrap();
        let attributions: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_body).unwrap()).unwrap();
        assert_eq!(attributions[0]["memberId"], 1);

        // Verificar en el informe US1: el gasto atribuido de Ana sube exactamente ese importe
        // (40 de la línea + su 50% de los 60 restantes = 70), no simplemente su 50% de los 100.
        let encrypted_report = cipher
            .encrypt(
                serde_json::json!({ "token": token, "fromDate": "2026-08-01", "toDate": "2026-08-31" })
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
        let encrypted_report_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted_report);
        let (status, report_body_b64) = dispatch(
            &conn,
            &std::env::temp_dir(),
            &signer,
            &cipher,
            "GET /api/reports/FamilyContributions",
            &encrypted_report_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        assert_eq!(status, 200);
        let encrypted_report_body =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &report_body_b64)
                .unwrap();
        let report: serde_json::Value =
            serde_json::from_slice(&cipher.decrypt(&encrypted_report_body).unwrap()).unwrap();
        let ana_row = report["tableData"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["Miembro"] == "Ana")
            .unwrap();
        assert_eq!(ana_row["Gasto Atribuido"], 70.0);
    }

    /// specs/043-mcp-standard-prompts T006 (US1): un prompt público sembrado directamente en la
    /// BD aparece en `/public` y se resuelve con el argumento sustituido; uno privado no aparece
    /// nunca en `/public` ni es accesible por `/public/{name}` (mismo 404 que "no existe").
    #[tokio::test]
    async fn dispatch_mcp_prompts_publico_visible_privado_ausente_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO mcp_prompts (name, description, content, arguments, is_public) \
             VALUES ('cierre-mes', 'Cierre de mes', 'Resumen de {{mes}}', '[{\"name\":\"mes\",\"description\":null,\"required\":false}]', 1), \
                    ('privado', 'Privado', 'Contenido privado', '[]', 0)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, serde_json::Value) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if status != 200 {
                return (status, serde_json::Value::Null);
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            let plaintext = cipher.decrypt(&encrypted_body).unwrap();
            (status, serde_json::from_slice(&plaintext).unwrap())
        }

        let (status, public_list) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/mcp-prompts/public",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        let names: Vec<&str> = public_list
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["cierre-mes"]);

        let (status, resolved) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/mcp-prompts/public/cierre-mes",
            serde_json::json!({ "token": token, "mes": "agosto" }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(resolved["content"], "Resumen de agosto");

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/mcp-prompts/public/privado",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 404);
    }

    /// specs/043-mcp-standard-prompts T012 (US2): crear un prompt lo hace aparecer en el catálogo
    /// completo; cambiar su visibilidad se refleja de inmediato en `/public` (FR-005, sin caché
    /// intermedia); restaurar un prompt que no es de fábrica devuelve error.
    #[tokio::test]
    async fn dispatch_mcp_prompts_gestion_completa_de_extremo_a_extremo() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name, is_active) VALUES (1, 'ana', 'Ana', 1)",
            [],
        )
        .unwrap();

        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let token = signer.issue(1, "ana", "Admin").unwrap();
        let cipher = SessionCipher::new(&[7u8; 32]);

        async fn call(
            conn: &rusqlite::Connection,
            signer: &SessionSigner,
            cipher: &SessionCipher,
            operation: &str,
            payload: serde_json::Value,
        ) -> (u16, serde_json::Value) {
            let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
            let encrypted_b64 =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
            let (status, body_b64) = dispatch(
                conn,
                &std::env::temp_dir(),
                signer,
                cipher,
                operation,
                &encrypted_b64,
                &test_identity(),
                "TEST-0000",
                None,
            )
            .await;
            if status != 200 {
                return (status, serde_json::Value::Null);
            }
            let encrypted_body =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &body_b64)
                    .unwrap();
            let plaintext = cipher.decrypt(&encrypted_body).unwrap();
            (status, serde_json::from_slice(&plaintext).unwrap())
        }

        let (status, created) = call(
            &conn,
            &signer,
            &cipher,
            "POST /api/mcp-prompts",
            serde_json::json!({
                "token": token,
                "name": "evaluacion",
                "description": "Evaluación de gastos",
                "content": "Contenido inicial",
                "arguments": [],
            }),
        )
        .await;
        assert_eq!(status, 200);
        let id = created["id"].as_i64().unwrap();

        let (status, catalog) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/mcp-prompts",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(catalog.as_array().unwrap().len(), 1);

        let (_, public_before) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/mcp-prompts/public",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert!(public_before.as_array().unwrap().is_empty());

        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("PUT /api/mcp-prompts/{id}/visibility"),
            serde_json::json!({ "token": token, "isPublic": true }),
        )
        .await;
        assert_eq!(status, 200);

        let (_, public_after) = call(
            &conn,
            &signer,
            &cipher,
            "GET /api/mcp-prompts/public",
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(public_after.as_array().unwrap().len(), 1);

        // Restaurar un prompt que no es de fábrica devuelve error de validación.
        let (status, _) = call(
            &conn,
            &signer,
            &cipher,
            &format!("POST /api/mcp-prompts/{id}/restore"),
            serde_json::json!({ "token": token }),
        )
        .await;
        assert_eq!(status, 400);
    }

    // --- Semillas y reinicio (odd/tasks/065-seed-options.md) ---

    async fn call_seed(
        conn: &rusqlite::Connection,
        data_dir: &std::path::Path,
        role: &str,
        operation: &str,
        extra: serde_json::Value,
    ) -> (u16, Option<serde_json::Value>) {
        let signer = SessionSigner::new(b"clave-de-prueba-32-bytes-larga!");
        let cipher = SessionCipher::new(&[7u8; 32]);
        let token = signer.issue(1, "usuario", role).unwrap();
        let mut payload = serde_json::json!({ "token": token });
        if let (Some(obj), Some(extra)) = (payload.as_object_mut(), extra.as_object()) {
            obj.extend(extra.clone());
        }
        let encrypted = cipher.encrypt(payload.to_string().as_bytes()).unwrap();
        let encrypted_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, encrypted);
        let (status, body_b64) = dispatch(
            conn,
            data_dir,
            &signer,
            &cipher,
            operation,
            &encrypted_b64,
            &test_identity(),
            "TEST-0000",
            None,
        )
        .await;
        let body = (status == 200).then(|| {
            let encrypted =
                base64::Engine::decode(&base64::engine::general_purpose::STANDARD, body_b64)
                    .unwrap();
            serde_json::from_slice(&cipher.decrypt(&encrypted).unwrap()).unwrap()
        });
        (status, body)
    }

    fn seed_test_conn() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        crate::storage::seed_admin_if_empty(&conn, "admin123").unwrap();
        conn
    }

    #[test]
    fn parsea_rutas_de_semillas() {
        assert!(matches!(
            parse_seed_route("GET /api/seed/status"),
            Some(SeedRoute::Status)
        ));
        assert!(matches!(
            parse_seed_route("POST /api/seed/base"),
            Some(SeedRoute::LoadBase)
        ));
        assert!(matches!(
            parse_seed_route("POST /api/seed/demo"),
            Some(SeedRoute::LoadDemo)
        ));
        assert!(matches!(
            parse_seed_route("POST /api/seed/reset"),
            Some(SeedRoute::Reset)
        ));
        assert!(parse_seed_route("GET /api/seed/demo").is_none());
    }

    #[tokio::test]
    async fn dispatch_semillas_rechaza_con_403_a_quien_no_es_admin() {
        let conn = seed_test_conn();
        let dir = tempfile::tempdir().unwrap();
        for operation in [
            "GET /api/seed/status",
            "POST /api/seed/base",
            "POST /api/seed/demo",
            "POST /api/seed/reset",
        ] {
            let (status, _) = call_seed(
                &conn,
                dir.path(),
                "User",
                operation,
                serde_json::json!({ "confirm": "REINICIAR" }),
            )
            .await;
            assert_eq!(status, 403, "{operation}");
        }
        let tickets: i64 = conn
            .query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))
            .unwrap();
        assert_eq!(tickets, 0); // ninguna operación llegó a ejecutarse
    }

    #[tokio::test]
    async fn dispatch_semillas_camino_feliz_del_admin() {
        let conn = seed_test_conn();
        let dir = tempfile::tempdir().unwrap();
        let none = serde_json::json!({});

        let (status, body) = call_seed(
            &conn,
            dir.path(),
            "Admin",
            "GET /api/seed/status",
            none.clone(),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(
            body.unwrap(),
            serde_json::json!({ "baseLoaded": false, "demoLoaded": false })
        );

        let (status, body) = call_seed(
            &conn,
            dir.path(),
            "Admin",
            "POST /api/seed/base",
            none.clone(),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(body.unwrap()["inserted"]["categories"], 10);

        let (status, body) = call_seed(
            &conn,
            dir.path(),
            "Admin",
            "POST /api/seed/demo",
            none.clone(),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(body.unwrap()["inserted"]["members"], 3);

        let (status, _) = call_seed(
            &conn,
            dir.path(),
            "Admin",
            "POST /api/seed/demo",
            none.clone(),
        )
        .await;
        assert_eq!(status, 409);

        let (status, body) = call_seed(
            &conn,
            dir.path(),
            "Admin",
            "POST /api/seed/reset",
            serde_json::json!({ "confirm": "REINICIAR" }),
        )
        .await;
        assert_eq!(status, 200);
        let backup = body.unwrap()["backup"].as_str().unwrap().to_string();
        assert!(backup.starts_with("backup_"));

        let (_, body) = call_seed(&conn, dir.path(), "Admin", "GET /api/seed/status", none).await;
        assert_eq!(
            body.unwrap(),
            serde_json::json!({ "baseLoaded": false, "demoLoaded": false })
        );
    }

    #[tokio::test]
    async fn dispatch_semillas_reset_con_confirmacion_incorrecta_es_400() {
        let conn = seed_test_conn();
        let dir = tempfile::tempdir().unwrap();
        crate::storage::seed_data::seed_demo(&conn).unwrap();

        for body in [
            serde_json::json!({ "confirm": "reiniciar" }),
            serde_json::json!({ "confirm": "" }),
            serde_json::json!({}),
        ] {
            let (status, _) =
                call_seed(&conn, dir.path(), "Admin", "POST /api/seed/reset", body).await;
            assert_eq!(status, 400);
        }
        let members: i64 = conn
            .query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))
            .unwrap();
        assert_eq!(members, 4); // no se ha borrado nada
    }
}
