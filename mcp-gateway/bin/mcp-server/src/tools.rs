//! specs/037-agent-mcp-server (T021/T022/T023, research.md Decisión 5): catálogo de herramientas
//! MCP — portado de `GastosFamiliaresMcp/bin/mcp-server/src/tools.rs`, EXCLUYENDO
//! `gastos_learn_bank_format` (sin consumidor real en el agente Rust — no existe ningún
//! `/api/banks/{id}/learn-format`). Cada herramienta que allí llamaba a
//! `gastos_client::GastosApiClient` (HTTP plano al `.NET`) llama aquí a
//! `agent_channel::SessionManager::send` (T006), cifrado de extremo a extremo con el agente de
//! la instancia — el `mcp-gateway` nunca ve datos en claro salvo dentro del propio proceso.
//!
//! T022 (reconciliación de rutas): las rutas de aquí son las REALES de `agent/src/rpc/dispatch.rs`
//! (specs/018-036), no las del contrato `.NET` original — hay diferencias reales encontradas
//! durante el port, documentadas en cada sección (p. ej. `ReportFilterInput` no tiene
//! `memberId`/`categoryId`: el agente no los soporta; `gastos_auth_me` no tiene equivalente en el
//! agente — aquí devuelve la identidad de Keycloak de la propia llamada MCP, no un login de
//! `.NET` que no existe en este sistema).
//!
//! Los cuerpos anidados complejos (líneas de ticket, repartos de gasto/aportación) se aceptan
//! como JSON crudo (`serde_json::Value`) en vez de reconstruir cada sub-schema — el propio agente
//! ya valida su forma; duplicar esa validación aquí solo con fines de JSON Schema no aporta nada
//! nuevo y dispara el coste de portar ~15 structs anidados más.

use std::sync::Arc;

use agent_channel::{GatewayError, SessionManager};
use http::request::Parts;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_handler, tool_router, ErrorData, ServerHandler};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone)]
pub struct AppState {
    pub sessions: Arc<SessionManager>,
    pub control_plane_base_url: String,
}

#[derive(Clone)]
pub struct GastosTools {
    state: Arc<AppState>,
}

impl GastosTools {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    /// Núcleo común a las 77 herramientas: resuelve el `InstanceId` (insertado por el gate de
    /// T018 en `mcp_route.rs` tras validar el token de Keycloak) y la sesión MCP (`Mcp-Session-Id`
    /// — la misma sesión ECDH se reutiliza para todas las llamadas de una sesión MCP,
    /// `contracts/mcp-gateway-session.md`), y llama al agente por el canal cifrado.
    async fn call(
        &self,
        parts: &Parts,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, ErrorData> {
        let instance_id = parts
            .extensions
            .get::<crate::mcp_route::InstanceIdExt>()
            .map(|e| e.0.clone())
            .ok_or_else(|| {
                ErrorData::internal_error(
                    "Falta el InstanceId en el contexto de la petición (fallo interno del \
                     mcp-gateway, no debería pasar tras el gate de autorización)",
                    None,
                )
            })?;
        let mcp_session_id = parts
            .headers
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("sin-sesion-mcp")
            .to_string();

        // T024, puente de sesión MCP↔local: `agent/src/auth/middleware.rs::require_session`
        // exige un `token` de sesión local (emitido por un login de navegador normal) en el
        // cuerpo de TODA operación de negocio — sin esto, el agente rechazaba con 400 CUALQUIER
        // llamada de herramienta que tocara datos reales, silenciosamente (bug real encontrado
        // validando T024 en vivo con un cliente MCP OAuth real). `SessionTokenExt` lo mintió ya
        // el `gate()` de `mcp_route.rs` (`handle_mcp_mint_session` en el agente) tras confirmar el
        // vínculo Keycloak↔Member — aquí solo se inyecta en el cuerpo saliente.
        let session_token = parts
            .extensions
            .get::<crate::mcp_route::SessionTokenExt>()
            .map(|e| e.0.clone())
            .ok_or_else(|| {
                ErrorData::internal_error(
                    "Falta el token de sesión en el contexto de la petición (fallo interno del \
                     mcp-gateway, no debería pasar tras el gate de autorización)",
                    None,
                )
            })?;
        let body_with_token = match body {
            Some(Value::Object(mut map)) => {
                map.insert("token".to_string(), Value::String(session_token));
                Value::Object(map)
            }
            Some(other) => other, // no debería pasar — todas las llamadas de arriba mandan un objeto
            None => json!({ "token": session_token }),
        };

        let result = self
            .state
            .sessions
            .send(
                &mcp_session_id,
                &self.state.control_plane_base_url,
                &instance_id,
                method,
                path,
                Some(&body_with_token),
            )
            .await
            .map_err(gateway_error_to_mcp)?;
        Ok(result.unwrap_or(Value::Null))
    }
}

/// T023 (FR-010): errores explícitos y comprensibles — nunca un panic ni una respuesta vacía sin
/// explicación.
fn gateway_error_to_mcp(err: GatewayError) -> ErrorData {
    let message = match &err {
        GatewayError::InstanceUnavailable => {
            "La instancia no está disponible ahora mismo (el agente no está conectado al \
             control plane) — vuelve a intentarlo en unos segundos."
                .to_string()
        }
        GatewayError::Timeout => {
            "Se agotó el tiempo de espera de la respuesta del agente.".to_string()
        }
        GatewayError::Http(status) => {
            format!("El control plane respondió con un error inesperado (HTTP {status}).")
        }
        GatewayError::Decrypt => {
            "No se pudo descifrar la respuesta del agente (clave de sesión inválida o datos \
             manipulados)."
                .to_string()
        }
        GatewayError::InvalidFormat => "Respuesta del agente con formato inválido.".to_string(),
        GatewayError::Network(_) | GatewayError::Json(_) => {
            format!("Fallo de comunicación con el agente: {err}")
        }
    };
    ErrorData::internal_error(message, None)
}

fn to_pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

fn instance_id_of(parts: &Parts) -> Option<String> {
    parts
        .extensions
        .get::<crate::mcp_route::InstanceIdExt>()
        .map(|e| e.0.clone())
}

/// specs/048-local-oauth21-mcp-activation: `AuthSubExt` ya no es un `sub` de Keycloak — es el
/// `username` local del Member resuelto por el authorization server OAuth 2.1 propio de
/// `mcp-gateway` (ver `mcp_route::gate`/`oauth_session::decode_identity`).
fn auth_username_of(parts: &Parts) -> Option<String> {
    parts
        .extensions
        .get::<crate::mcp_route::AuthSubExt>()
        .map(|e| e.0.clone())
}

// --- Inputs comunes ---

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct IdInput {
    pub id: i64,
}

#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OptionalGenericArticleIdInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generic_article_id: Option<i64>,
}

#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OptionalProviderIdInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<i64>,
}

#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OptionalBankIdInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bank_id: Option<i64>,
}

#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OptionalTelegramIdInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telegram_id: Option<i64>,
}

/// T022: sin `memberId` — el agente no filtra el dashboard por miembro (diferencia real con el
/// contrato `.NET` original).
#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DashboardDateInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_date: Option<String>,
}

#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TicketFilterInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member_id: Option<i64>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_category_id: Option<i64>,
    // Bug real (validado en vivo, specs/038-040): si se manda `null` explícito, el agente
    // espera un `bool` no opcional con `#[serde(default)]` — eso solo aplica a clave AUSENTE,
    // no a valor `null`, así que un `null` explícito rompe la deserialización con 400. Omitir
    // la clave entera deja que el default del agente ("activo" si se omite, documentado en cada
    // tool) se aplique correctamente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCategoryInput {
    pub id: i64,
    #[serde(flatten)]
    pub body: CategoryInput,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GenericArticleInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vat_rate: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keywords: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGenericArticleInput {
    pub id: i64,
    #[serde(flatten)]
    pub body: GenericArticleInput,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateEquivalenceInput {
    pub specific_text: String,
    pub generic_article_id: i64,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none", rename = "type")]
    pub provider_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aliases: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProviderInput {
    pub id: i64,
    #[serde(flatten)]
    pub body: ProviderInput,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionInput {
    pub service: String,
    pub provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocationInput {
    pub provider_id: i64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nif: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", rename = "type")]
    pub location_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateLocationInput {
    pub id: i64,
    #[serde(flatten)]
    pub body: LocationInput,
}

/// `lines` es una lista de objetos con la misma forma que devuelve `gastos_get_ticket` en sus
/// `lines` (originalText, specificArticle, genericArticle, category, quantity, unit, unitPrice,
/// lineTotal, vatRate, ...) — se acepta como JSON crudo (ver nota de módulo).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateTicketInput {
    pub ticket_date: String,
    pub registered_by_member_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cashier: Option<String>,
    pub tax_base: f64,
    pub vat_total: f64,
    pub total: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub lines: Vec<Value>,
}

/// `expenseSplits`/`contributionSplits`: `[{memberId, percentage, amount}]`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTicketInput {
    pub id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cashier: Option<String>,
    pub tax_base: f64,
    pub vat_total: f64,
    pub total: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub lines: Vec<Value>,
    #[serde(default)]
    pub expense_splits: Vec<Value>,
    #[serde(default)]
    pub contribution_splits: Vec<Value>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTicketStatusInput {
    pub id: i64,
    /// Un `ProcessingStatus` o `ValidationStatus` válido (p. ej. "Valid", "Invalid",
    /// "NeedsReview").
    pub status: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct NormalizeLineInput {
    pub specific_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generic_article_name: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberInput {
    pub name: String,
    #[serde(rename = "type")]
    pub member_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telegram_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    pub permissions: String,
    pub monthly_income: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateMemberInput {
    #[serde(flatten)]
    pub body: MemberInput,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMemberInput {
    pub id: i64,
    #[serde(flatten)]
    pub body: MemberInput,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberPasswordInput {
    pub id: i64,
    pub password: String,
}

/// `expenseSplits`/`contributionSplits`: `[{memberId, percentage, amount}]`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PeriodicExpenseInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub amount: f64,
    /// Uno de: Weekly, Monthly, Quarterly, Yearly.
    pub periodicity: String,
    pub next_date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub expense_splits: Vec<Value>,
    #[serde(default)]
    pub contribution_splits: Vec<Value>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePeriodicExpenseInput {
    pub id: i64,
    #[serde(flatten)]
    pub body: PeriodicExpenseInput,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BankInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swift_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_helpers_config: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBankInput {
    pub id: i64,
    #[serde(flatten)]
    pub body: BankInput,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateBankAccountInput {
    pub bank_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub initial_balance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_balance_date: Option<String>,
    #[serde(default)]
    pub member_ids: Vec<i64>,
    /// Uno de: Checking, CreditCard. Por defecto Checking si se omite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_type: Option<String>,
    /// specs/040-family-contributions FR-007: cuenta compartida (no personal) — atributo
    /// explícito, nunca inferido de `memberIds`. Por defecto `false` si se omite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_family_account: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBankAccountInput {
    pub id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub initial_balance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_balance_date: Option<String>,
    /// Uno de: Checking, CreditCard. Si se omite, mantiene el valor ya guardado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_type: Option<String>,
    /// specs/040-family-contributions FR-007. Si se omite, mantiene el valor ya guardado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_family_account: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BankAccountMembersInput {
    pub id: i64,
    pub member_ids: Vec<i64>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadBankImportInput {
    pub bank_id: i64,
    pub bank_account_id: i64,
    pub file_name: String,
    /// Contenido del extracto bancario (CSV), codificado en base64.
    pub content_base64: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported_by_member_id: Option<i64>,
}

/// `incomeRecipientMemberIds`: mapa `{recordId: memberId}` — a quién asignar cada ingreso
/// detectado que necesite un miembro perceptor. Se acepta como JSON crudo.
#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmBankImportInput {
    pub id: i64,
    #[serde(default)]
    pub confirmed_record_ids: Vec<i64>,
    #[serde(default)]
    pub rejected_record_ids: Vec<i64>,
    #[serde(default)]
    pub income_recipient_member_ids: Value,
}

/// specs/038-bank-reconciliation: exactamente uno de `ticketId`/`periodicExpenseId` — el segundo
/// exige además `periodicExpenseNextDate` (el `nextDate` visto en la sugerencia, FR-014).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileBankRecordInput {
    pub record_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periodic_expense_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periodic_expense_next_date: Option<String>,
    /// "Automatic" o "Manual" — "Automatic" solo si se aceptó una sugerencia de
    /// `gastos_get_bank_reconciliation_candidates` sin que el usuario buscara manualmente.
    pub match_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_confidence: Option<f64>,
}

/// specs/039-advanced-bank-reconciliation (US1): `accountId: null` quita la cuenta de pago ya
/// asignada a un ticket.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SetPaymentAccountInput {
    pub ticket_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<i64>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SettlementItemToolInput {
    /// "BankStatementRecord" o "Ticket"
    pub item_type: String,
    pub item_id: i64,
    pub amount_applied: f64,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateSettlementInput {
    pub credit_card_account_id: i64,
    pub settlement_record_id: i64,
    pub items: Vec<SettlementItemToolInput>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateInternalTransferInput {
    pub outgoing_record_id: i64,
    pub incoming_record_id: i64,
}

/// specs/039-advanced-bank-reconciliation (US3): conciliación N:M — al menos dos ítems.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateReconciliationGroupInput {
    pub match_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_confidence: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_reason: Option<String>,
    pub items: Vec<SettlementItemToolInput>,
}

/// T022 (specs/037): sin `memberId` — el agente no lo soporta como filtro de informe. `categoryId`
/// ya no está excluido: specs/041-common-report-filters amplió el filtro común del agente y ahora
/// lo soporta (obligatorio para `EvolucionCategoria`, opcional para acotar el resto por subárbol).
#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportFilterInput {
    /// Uno de: AportacionVsGasto, EvolucionTemporal, TopProductos, TopCategorias,
    /// ConsumoArticulo, FamilyContributions, IngresosGastosAhorro (specs/041), EvolucionCategoria
    /// (specs/041, requiere categoryId), ComparacionPrecioArticulo (specs/041, requiere
    /// articleId), InformeProveedor (specs/041, requiere providerId).
    pub report_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub article_id: Option<i64>,
    /// Uno de: Day, Week, Month, Year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    /// specs/041: requerido por EvolucionCategoria, opcional para acotar por subárbol en el resto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<i64>,
    /// specs/041: requerido por InformeProveedor, opcional para acotar el resto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<i64>,
}

/// specs/042-personal-price-index (US1/US4): `fromDate`/`toDate` opcionales — sin ellos, todo el
/// histórico disponible del artículo.
#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PriceIndexArticleRangeInput {
    pub generic_article_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_date: Option<String>,
}

/// specs/042-personal-price-index (US2): `genericArticleId` XOR `categoryId` (uno de los dos).
#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PriceIndexSpendDecompositionInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generic_article_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<i64>,
    pub period1_from: String,
    pub period1_to: String,
    pub period2_from: String,
    pub period2_to: String,
}

/// specs/042-personal-price-index (US3): periodo base fijo del IPC personal.
#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PriceIndexSettingsInput {
    pub base_from_date: String,
    pub base_to_date: String,
}

/// specs/042-personal-price-index (US3).
#[derive(Serialize, Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PriceIndexIpcInput {
    pub to_date: String,
}

/// specs/040-family-contributions (US2).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateContributionInput {
    pub member_id: i64,
    pub amount: f64,
    pub contribution_date: String,
    /// Uno de: Transfer, DirectPayment, Reintegro.
    pub source_type: String,
    /// Uno de: InternalTransfer, Ticket.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_ref_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_ref_id: Option<i64>,
}

/// specs/040-family-contributions (US3): reemplaza de una vez el conjunto de atribuciones de la
/// línea — vacío quita la atribución individual y la línea vuelve al reparto general.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SetLineAttributionsInput {
    pub ticket_id: i64,
    pub line_id: i64,
    pub attributions: Vec<LineAttributionInput>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LineAttributionInput {
    pub member_id: i64,
    /// Si se omite, reparto a partes iguales entre las entradas de esta misma petición.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proportion: Option<f64>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBackupInput {
    pub filename: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettingsInput {
    pub enabled: bool,
    pub cron_expression: String,
    pub directory: String,
    pub retention_days: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telegram_channel_id: Option<String>,
}

#[tool_router]
impl GastosTools {
    // --- Identidad de la sesión MCP ---
    #[tool(
        description = "Identidad local (username del Member) de la sesión MCP actual, resuelta por \
                        el authorization server OAuth 2.1 local de esta instancia — sin \
                        equivalente de login del backend .NET en este sistema (nunca existió una \
                        sesión separada de la webapi para el servidor MCP)."
    )]
    async fn gastos_auth_me(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let sub = auth_username_of(&parts);
        let instance_id = instance_id_of(&parts);
        Ok(to_pretty(&json!({ "sub": sub, "instanceId": instance_id })))
    }

    // --- Categories ---
    #[tool(description = "Lista todas las categorías de gastos.")]
    async fn gastos_list_categories(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self.call(&parts, "GET", "/api/categories", None).await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene una categoría por su ID.")]
    async fn gastos_get_category(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/categories/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea una nueva categoría de gastos.")]
    async fn gastos_create_category(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CategoryInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/categories", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza una categoría existente.")]
    async fn gastos_update_category(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateCategoryInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/categories/{}", input.id),
                Some(json!(input.body)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina una categoría por su ID.")]
    async fn gastos_delete_category(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/categories/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Generic Articles ---
    #[tool(description = "Lista todos los artículos genéricos del catálogo.")]
    async fn gastos_list_generic_articles(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/genericarticles", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene un artículo genérico por su ID.")]
    async fn gastos_get_generic_article(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/genericarticles/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea un nuevo artículo genérico en el catálogo.")]
    async fn gastos_create_generic_article(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<GenericArticleInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/genericarticles", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza un artículo genérico.")]
    async fn gastos_update_generic_article(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateGenericArticleInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/genericarticles/{}", input.id),
                Some(json!(input.body)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina un artículo genérico por su ID.")]
    async fn gastos_delete_generic_article(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/genericarticles/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Article Equivalences ---
    #[tool(description = "Lista equivalencias de texto/OCR de artículos genéricos.")]
    async fn gastos_list_article_equivalences(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<OptionalGenericArticleIdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                "/api/articleequivalences",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Mapea un texto/OCR específico a un artículo genérico.")]
    async fn gastos_create_article_equivalence(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateEquivalenceInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                "/api/articleequivalences",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina una equivalencia de artículo por su ID.")]
    async fn gastos_delete_article_equivalence(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/articleequivalences/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Providers ---
    #[tool(description = "Lista todos los proveedores.")]
    async fn gastos_list_providers(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self.call(&parts, "GET", "/api/providers", None).await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene un proveedor por su ID.")]
    async fn gastos_get_provider(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/providers/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea un nuevo proveedor.")]
    async fn gastos_create_provider(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<ProviderInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/providers", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza un proveedor.")]
    async fn gastos_update_provider(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateProviderInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/providers/{}", input.id),
                Some(json!(input.body)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina un proveedor por su ID.")]
    async fn gastos_delete_provider(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/providers/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Lista el catálogo de proveedores de IA de visión (para procesar tickets)."
    )]
    async fn gastos_list_vision_providers(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/providers/vision", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Lista el catálogo de proveedores de IA de texto/extractos.")]
    async fn gastos_list_text_providers(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/providers/text", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Prueba la conectividad con un proveedor de IA (vision o text) usando su API key."
    )]
    async fn gastos_test_provider_connection(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<TestConnectionInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                "/api/providers/test-connection",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Locations ---
    #[tool(
        description = "Lista las ubicaciones/sucursales, opcionalmente filtradas por ID de proveedor."
    )]
    async fn gastos_list_locations(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<OptionalProviderIdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/locations", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene una ubicación por su ID.")]
    async fn gastos_get_location(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/locations/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea una nueva ubicación de proveedor.")]
    async fn gastos_create_location(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<LocationInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/locations", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza una ubicación de proveedor.")]
    async fn gastos_update_location(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateLocationInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/locations/{}", input.id),
                Some(json!(input.body)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina una ubicación por su ID.")]
    async fn gastos_delete_location(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/locations/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Tickets ---
    #[tool(
        description = "Lista los tickets de compra/gasto, opcionalmente filtrados por rango de fechas (YYYY-MM-DD) y miembro."
    )]
    async fn gastos_list_tickets(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<TicketFilterInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/tickets", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Obtiene los IDs de ticket ordenados (para navegación anterior/siguiente), con los mismos filtros que gastos_list_tickets."
    )]
    async fn gastos_get_ticket_ids(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<TicketFilterInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/tickets/ids", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Obtiene un ticket completo (líneas y repartos de gasto/aportación) por su ID."
    )]
    async fn gastos_get_ticket(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/tickets/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Registra un gasto manual (ticket) con sus líneas.")]
    async fn gastos_create_ticket(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateTicketInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/tickets", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Guarda una revisión completa de ticket: cabecera, líneas y repartos de gasto/aportación."
    )]
    async fn gastos_review_ticket(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<ReviewTicketInput>,
    ) -> Result<String, ErrorData> {
        let id = input.id;
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/tickets/{id}/review"),
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina un ticket de compra por su ID.")]
    async fn gastos_delete_ticket(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/tickets/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Transiciona el ProcessingStatus o ValidationStatus de un ticket.")]
    async fn gastos_update_ticket_status(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateTicketStatusInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PATCH",
                &format!("/api/tickets/{}/status", input.id),
                Some(json!({ "status": input.status })),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene la imagen original de un ticket, codificada en base64.")]
    async fn gastos_get_ticket_image(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/tickets/{id}/image"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Normaliza un texto de artículo específico a un artículo genérico vía ArticleEquivalence."
    )]
    async fn gastos_normalize_ticket_line(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<NormalizeLineInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/tickets/normalize", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Members ---
    #[tool(description = "Lista los miembros de la familia.")]
    async fn gastos_list_members(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(_input): Parameters<OptionalTelegramIdInput>,
    ) -> Result<String, ErrorData> {
        // T022: el agente no filtra por telegramId en la lista (diferencia real con el contrato
        // .NET original) — se acepta el parámetro por compatibilidad de esquema y se ignora.
        let res = self.call(&parts, "GET", "/api/members", None).await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene un miembro de la familia por su ID.")]
    async fn gastos_get_member(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/members/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea un nuevo miembro de la familia.")]
    async fn gastos_create_member(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateMemberInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/members", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza los datos de un miembro de la familia.")]
    async fn gastos_update_member(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateMemberInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/members/{}", input.id),
                Some(json!(input.body)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina un miembro de la familia por su ID.")]
    async fn gastos_delete_member(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/members/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Establece o cambia la contraseña de acceso de un miembro.")]
    async fn gastos_set_member_password(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<MemberPasswordInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/members/{}/password", input.id),
                Some(json!({ "password": input.password })),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Periodic Expenses ---
    #[tool(description = "Lista los gastos periódicos/recurrentes.")]
    async fn gastos_list_periodic_expenses(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/periodicexpenses", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene un gasto periódico por su ID.")]
    async fn gastos_get_periodic_expense(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/periodicexpenses/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea un nuevo gasto periódico.")]
    async fn gastos_create_periodic_expense(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<PeriodicExpenseInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/periodicexpenses", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza un gasto periódico.")]
    async fn gastos_update_periodic_expense(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdatePeriodicExpenseInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/periodicexpenses/{}", input.id),
                Some(json!(input.body)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina un gasto periódico por su ID.")]
    async fn gastos_delete_periodic_expense(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/periodicexpenses/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Banks & Bank Accounts ---
    #[tool(description = "Lista todos los bancos del catálogo.")]
    async fn gastos_list_banks(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self.call(&parts, "GET", "/api/banks", None).await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene un banco por su ID.")]
    async fn gastos_get_bank(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/banks/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea un nuevo banco.")]
    async fn gastos_create_bank(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<BankInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/banks", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza un banco.")]
    async fn gastos_update_bank(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateBankInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/banks/{}", input.id),
                Some(json!(input.body)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina un banco por su ID.")]
    async fn gastos_delete_bank(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/banks/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Lista las cuentas bancarias, opcionalmente filtradas por ID de banco.")]
    async fn gastos_list_bank_accounts(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<OptionalBankIdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/bankaccounts", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene una cuenta bancaria por su ID.")]
    async fn gastos_get_bank_account(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/bankaccounts/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Crea una nueva cuenta bancaria.")]
    async fn gastos_create_bank_account(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateBankAccountInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/bankaccounts", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza una cuenta bancaria.")]
    async fn gastos_update_bank_account(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateBankAccountInput>,
    ) -> Result<String, ErrorData> {
        let id = input.id;
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/bankaccounts/{id}"),
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina una cuenta bancaria por su ID.")]
    async fn gastos_delete_bank_account(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/bankaccounts/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Asocia los miembros de la familia que comparten una cuenta bancaria.")]
    async fn gastos_update_bank_account_members(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<BankAccountMembersInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                &format!("/api/bankaccounts/{}/members", input.id),
                Some(json!({ "memberIds": input.member_ids })),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Obtiene el saldo actual de una cuenta bancaria (saldo inicial + movimientos)."
    )]
    async fn gastos_get_bank_account_balance(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/bankaccounts/{id}/balance"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Bank Statement Imports ---
    #[tool(description = "Lista las importaciones de extractos bancarios realizadas.")]
    async fn gastos_list_bank_imports(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self.call(&parts, "GET", "/api/bank-imports", None).await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Sube un extracto bancario (CSV en base64) y lo procesa con el formato aprendido del banco."
    )]
    async fn gastos_upload_bank_import(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UploadBankImportInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                "/api/bank-imports/upload",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene una importación bancaria por su ID.")]
    async fn gastos_get_bank_import(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", &format!("/api/bank-imports/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Elimina una importación de extracto bancario.")]
    async fn gastos_delete_bank_import(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "DELETE", &format!("/api/bank-imports/{id}"), None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene las filas/registros contenidos en una importación bancaria.")]
    async fn gastos_get_bank_import_records(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/bank-imports/{id}/records"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Obtiene datos de revisión y detección de duplicados de una importación bancaria."
    )]
    async fn gastos_get_bank_import_review(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/bank-imports/{id}/review"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Confirma una importación bancaria: crea tickets para los registros confirmados y descarta los rechazados."
    )]
    async fn gastos_confirm_bank_import(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<ConfirmBankImportInput>,
    ) -> Result<String, ErrorData> {
        let id = input.id;
        let mut body = json!({
            "confirmedRecordIds": input.confirmed_record_ids,
            "rejectedRecordIds": input.rejected_record_ids,
        });
        // Bug real (validado en vivo, T017/T023): el agente espera un `HashMap<String, i64>` no
        // opcional para `incomeRecipientMemberIds` — un `null` explícito (lo que salía de aquí
        // cuando el llamador lo omitía) rompe la deserialización de `ConfirmImportRequest`
        // entera, y como esa ruta usa `parse_body_or_default`, el error se traga en
        // silencio: `confirmedRecordIds`/`rejectedRecordIds` se pierden sin aviso y el resto de
        // registros pendientes se marcan `Duplicate` por el barrido de FR-008. Omitir la clave
        // por completo cuando no hay nada que enviar evita el problema de raíz.
        if !input.income_recipient_member_ids.is_null() {
            body["incomeRecipientMemberIds"] = input.income_recipient_member_ids;
        }
        let res = self
            .call(
                &parts,
                "POST",
                &format!("/api/bank-imports/{id}/confirm"),
                Some(body),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Bank Reconciliation (specs/038-bank-reconciliation) ---
    #[tool(
        description = "Sugiere tickets y gastos periódicos candidatos para conciliar un movimiento bancario sin conciliar, ordenados por cercanía de importe y fecha."
    )]
    async fn gastos_get_bank_reconciliation_candidates(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/bank-imports/records/{id}/candidates"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Concilia un movimiento bancario contra un ticket ya existente o contra un gasto periódico (genera su ticket y avanza su próxima fecha), en vez de crear siempre un ticket nuevo."
    )]
    async fn gastos_reconcile_bank_record(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<ReconcileBankRecordInput>,
    ) -> Result<String, ErrorData> {
        let record_id = input.record_id;
        let res = self
            .call(
                &parts,
                "POST",
                &format!("/api/bank-imports/records/{record_id}/reconcile"),
                Some(json!({
                    "ticketId": input.ticket_id,
                    "periodicExpenseId": input.periodic_expense_id,
                    "periodicExpenseNextDate": input.periodic_expense_next_date,
                    "matchType": input.match_type,
                    "matchConfidence": input.match_confidence,
                })),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Deshace una conciliación bancaria — el movimiento y el ticket quedan libres de nuevo, sin borrar ninguno de los dos."
    )]
    async fn gastos_delete_bank_reconciliation(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/bank-reconciliations/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Consulta si un ticket tiene un movimiento bancario conciliado, con acceso directo a él."
    )]
    async fn gastos_get_ticket_reconciliation(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/tickets/{id}/reconciliation"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Advanced Bank Reconciliation (specs/039-advanced-bank-reconciliation) ---
    #[tool(description = "Marca (o quita) con qué cuenta/tarjeta se pagó un ticket.")]
    async fn gastos_set_ticket_payment_account(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<SetPaymentAccountInput>,
    ) -> Result<String, ErrorData> {
        let ticket_id = input.ticket_id;
        let res = self
            .call(
                &parts,
                "POST",
                &format!("/api/tickets/{ticket_id}/payment-account"),
                Some(json!({ "accountId": input.account_id })),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Consulta el saldo pendiente de una cuenta de tarjeta de crédito.")]
    async fn gastos_get_credit_card_balance(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/bankaccounts/{id}/credit-card-balance"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Lista las compras de una tarjeta de crédito todavía no liquidadas (ticket o registro de extracto)."
    )]
    async fn gastos_get_settleable_items(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/bankaccounts/{id}/settleable-items"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Liquida un conjunto de compras de tarjeta de crédito contra el movimiento bancario de la liquidación."
    )]
    async fn gastos_create_credit_card_settlement(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateSettlementInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                "/api/credit-card-settlements",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Deshace una liquidación de tarjeta de crédito — las compras vuelven a estar pendientes."
    )]
    async fn gastos_delete_credit_card_settlement(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/credit-card-settlements/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Marca dos movimientos (salida y entrada) como la misma transferencia entre cuentas propias — no cuenta como ingreso/gasto."
    )]
    async fn gastos_create_internal_transfer(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateInternalTransferInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                "/api/internal-transfers",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Deshace una transferencia interna — ambos movimientos vuelven a contar como ingreso/gasto normal."
    )]
    async fn gastos_delete_internal_transfer(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/internal-transfers/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Concilia un conjunto de movimientos y tickets a la vez (N:M) — compra agrupada, o un ticket pagado con varios movimientos."
    )]
    async fn gastos_create_reconciliation_group(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateReconciliationGroupInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                "/api/reconciliation-groups",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Consulta un grupo de conciliación N:M por su ID.")]
    async fn gastos_get_reconciliation_group(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/reconciliation-groups/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Deshace un grupo de conciliación N:M — nada se borra, todos los ítems quedan libres."
    )]
    async fn gastos_delete_reconciliation_group(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/reconciliation-groups/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Sugiere tickets candidatos para conciliar un movimiento en grupo (N:M), con el motivo de cada coincidencia."
    )]
    async fn gastos_get_reconciliation_group_candidates(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                &format!("/api/bank-imports/records/{id}/group-candidates"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Vista agregada de calidad de la conciliación: movimientos sin conciliar, conciliaciones parciales, posibles duplicados, y liquidaciones con diferencia."
    )]
    async fn gastos_get_reconciliation_quality_overview(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/reconciliation-quality-overview", None)
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Aportaciones familiares (specs/040-family-contributions) ---
    // Marcar/desmarcar una cuenta como familiar: `gastos_update_bank_account` con
    // `isFamilyAccount` (arriba) — sin tool dedicada, ya cubierto por la genérica.
    // Consultar el informe US1 ("FamilyContributions"): `gastos_get_report` (abajo) — sin tool
    // dedicada, ya reenvía cualquier `reportType` al despacho genérico del agente.

    #[tool(
        description = "Lista las aportaciones familiares propuestas (pago directo desde cuenta \
                        personal) pendientes de confirmar."
    )]
    async fn gastos_list_proposed_contributions(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/family-contributions/proposed", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Registra una aportación familiar (transferencia o reintegro nacen \
                        confirmadas; un pago directo se crea como propuesta pendiente de \
                        confirmar)."
    )]
    async fn gastos_create_contribution(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateContributionInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                "/api/family-contributions",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Confirma una aportación familiar propuesta.")]
    async fn gastos_confirm_contribution(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                &format!("/api/family-contributions/{id}/confirm"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Descarta una aportación familiar propuesta, o borra una registrada manualmente."
    )]
    async fn gastos_delete_contribution(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(IdInput { id }): Parameters<IdInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "DELETE",
                &format!("/api/family-contributions/{id}"),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Atribuye una línea de ticket a uno o varios miembros concretos (reparto \
                        a partes iguales si no se indica proporción); una lista vacía quita la \
                        atribución y la línea vuelve al reparto general del ticket."
    )]
    async fn gastos_set_ticket_line_attributions(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<SetLineAttributionsInput>,
    ) -> Result<String, ErrorData> {
        let path = format!(
            "/api/tickets/{}/lines/{}/attributions",
            input.ticket_id, input.line_id
        );
        let res = self
            .call(
                &parts,
                "PUT",
                &path,
                Some(json!({ "attributions": input.attributions })),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Dashboard, Reports & Settings ---
    #[tool(
        description = "Obtiene el resumen del Dashboard con datos de widgets para un rango de fechas (YYYY-MM-DD)."
    )]
    async fn gastos_get_dashboard_summary(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<DashboardDateInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/dashboard/summary", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Obtiene datos de un informe (gráfico + tabla) filtrado por fecha/artículo."
    )]
    async fn gastos_get_report(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<ReportFilterInput>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/reports/{}", input.report_type);
        let res = self.call(&parts, "GET", &path, Some(json!(input))).await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Exporta un informe como CSV (mismos filtros que gastos_get_report); devuelve el CSV como texto."
    )]
    async fn gastos_export_report_csv(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<ReportFilterInput>,
    ) -> Result<String, ErrorData> {
        let path = format!("/api/reports/{}/export", input.report_type);
        let res = self.call(&parts, "GET", &path, Some(json!(input))).await?;
        Ok(res
            .get("csv")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| to_pretty(&res)))
    }

    /// specs/041-common-report-filters (US4, T020): sin parámetros — a diferencia de
    /// `gastos_get_report`, no es un `reportType` más (no acepta el filtro común de periodo/etc.,
    /// research.md Decisión 5/Exposición MCP), necesita su propia tool.
    #[tool(
        description = "Lista propuestas de gasto recurrente detectadas del historial (solo lectura, no modifica ningún ticket)."
    )]
    async fn gastos_list_recurring_expenses(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/recurring-expenses", None)
            .await?;
        Ok(to_pretty(&res))
    }

    /// specs/042-personal-price-index (US3): sin parámetros.
    #[tool(
        description = "Obtiene el periodo base configurado para el IPC personal (null si aún no se ha configurado)."
    )]
    async fn gastos_get_price_index_settings(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/price-index/settings", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Fija el periodo base (fecha inicio/fin) del IPC personal — la cesta y las cantidades de ese periodo quedan fijas para comparaciones futuras."
    )]
    async fn gastos_set_price_index_settings(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<PriceIndexSettingsInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "PUT",
                "/api/price-index/settings",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Evolución del precio unitario normalizado (€/Kg, €/L, €/m o €/unidad) de un artículo genérico — no su importe de línea."
    )]
    async fn gastos_get_price_evolution(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<PriceIndexArticleRangeInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                "/api/price-index/evolution",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Descompone el cambio de gasto de un artículo o categoría entre dos periodos en efecto-precio y efecto-cantidad (nunca presenta comprar más al mismo precio como subida de precio)."
    )]
    async fn gastos_get_spend_decomposition(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<PriceIndexSpendDecompositionInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                "/api/price-index/spend-decomposition",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Calcula el IPC personal (índice Laspeyres) del mes de toDate frente al periodo base configurado, con los artículos que más contribuyen al cambio."
    )]
    async fn gastos_get_personal_ipc(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<PriceIndexIpcInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/price-index/ipc", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Compara el precio unitario normalizado de un artículo genérico entre establecimientos."
    )]
    async fn gastos_compare_establishment_prices(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<PriceIndexArticleRangeInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "GET",
                "/api/price-index/establishment-comparison",
                Some(json!(input)),
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene todos los ajustes de la aplicación (clave/valor).")]
    async fn gastos_get_settings(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self.call(&parts, "GET", "/api/settings", None).await?;
        Ok(to_pretty(&res))
    }

    #[tool(
        description = "Actualiza uno o más ajustes de la aplicación por clave (objeto plano clave→valor)."
    )]
    async fn gastos_update_settings(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<std::collections::HashMap<String, String>>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "PUT", "/api/settings", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    // --- Backups ---
    #[tool(description = "Lista los archivos de copia de seguridad (backups) disponibles.")]
    async fn gastos_list_backups(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self.call(&parts, "GET", "/api/backups", None).await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Lanza un backup manual de la base de datos de gastos.")]
    async fn gastos_trigger_backup(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "POST", "/api/backups/trigger", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Restaura la base de datos a partir del nombre de un archivo de backup.")]
    async fn gastos_restore_backup(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<RestoreBackupInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(
                &parts,
                "POST",
                &format!("/api/backups/{}/restore", input.filename),
                None,
            )
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene los ajustes de la programación de copias de seguridad.")]
    async fn gastos_get_backup_settings(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/backups/settings", None)
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Actualiza los ajustes de copias de seguridad.")]
    async fn gastos_update_backup_settings(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<BackupSettingsInput>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "PUT", "/api/backups/settings", Some(json!(input)))
            .await?;
        Ok(to_pretty(&res))
    }

    #[tool(description = "Obtiene el estado del último intento de copia de seguridad.")]
    async fn gastos_get_backup_status(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<String, ErrorData> {
        let res = self
            .call(&parts, "GET", "/api/backups/status", None)
            .await?;
        Ok(to_pretty(&res))
    }
}

// specs/043-mcp-standard-prompts (T007, research.md Decisión 2): `list_prompts`/`get_prompt`
// manuales — el catálogo es dinámico por instancia (creado/editado en el backoffice), a
// diferencia de las tools fijas que sí usan el router estático `#[tool_router]`. `#[tool_handler]`
// solo inyecta un método si no existe ya (`has_method`), así que estos coexisten sin conflicto con
// `call_tool`/`list_tools`/`get_info` que el macro sigue generando salvo por `get_info`, que aquí
// se declara a mano para añadir la capability `prompts` (sin esto ningún cliente MCP real
// llamaría a `prompts/list`).
#[tool_handler]
impl ServerHandler for GastosTools {
    fn get_info(&self) -> rmcp::model::ServerInfo {
        rmcp::model::ServerInfo::new(
            rmcp::model::ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .build(),
        )
    }

    /// Reenvía a `GET /api/mcp-prompts/public` (research.md Decisión 5: la sustitución de
    /// argumentos vive en el agente, aquí solo se traduce la forma).
    async fn list_prompts(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListPromptsResult, ErrorData> {
        let parts = context.extensions.get::<Parts>().cloned().ok_or_else(|| {
            ErrorData::internal_error(
                "Falta el contexto HTTP de la petición (fallo interno del mcp-gateway)",
                None,
            )
        })?;
        let res = self
            .call(&parts, "GET", "/api/mcp-prompts/public", None)
            .await?;

        Ok(rmcp::model::ListPromptsResult::with_all_items(
            prompts_from_public_list_json(&res),
        ))
    }

    /// Reenvía a `GET /api/mcp-prompts/public/{name}` con los argumentos recibidos como cuerpo —
    /// el agente ya devuelve el contenido con los `{{argumento}}` resueltos.
    async fn get_prompt(
        &self,
        request: rmcp::model::GetPromptRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::GetPromptResult, ErrorData> {
        let parts = context.extensions.get::<Parts>().cloned().ok_or_else(|| {
            ErrorData::internal_error(
                "Falta el contexto HTTP de la petición (fallo interno del mcp-gateway)",
                None,
            )
        })?;
        let path = format!("/api/mcp-prompts/public/{}", request.name);
        let args_body = Value::Object(request.arguments.unwrap_or_default());
        let res = self.call(&parts, "GET", &path, Some(args_body)).await?;

        Ok(get_prompt_result_from_json(&res))
    }
}

/// Convierte la respuesta JSON de `GET /api/mcp-prompts/public` (forma `McpPromptSummary` del
/// agente, `agent/src/rpc/dispatch.rs`) en los `Prompt` que espera `rmcp` — función pura, sin red,
/// para poder testear la traducción sin un agente de prueba real (T007).
fn prompts_from_public_list_json(res: &Value) -> Vec<rmcp::model::Prompt> {
    res.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|summary| {
            let name = summary
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let description = summary
                .get("description")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let arguments = summary
                .get("arguments")
                .and_then(|v| v.as_array())
                .map(|args| {
                    args.iter()
                        .filter_map(|a| {
                            let name = a.get("name")?.as_str()?.to_string();
                            let mut arg = rmcp::model::PromptArgument::new(name);
                            if let Some(description) = a.get("description").and_then(|v| v.as_str())
                            {
                                arg = arg.with_description(description);
                            }
                            if let Some(required) = a.get("required").and_then(|v| v.as_bool()) {
                                arg = arg.with_required(required);
                            }
                            Some(arg)
                        })
                        .collect::<Vec<_>>()
                });
            rmcp::model::Prompt::new(name, description, arguments)
        })
        .collect()
}

/// Convierte la respuesta JSON de `GET /api/mcp-prompts/public/{name}` (forma `ResolvedPrompt`
/// del agente, ya con los `{{argumento}}` resueltos) en el `GetPromptResult` que espera `rmcp` —
/// un único mensaje de rol `user` (research.md Decisión 5).
fn get_prompt_result_from_json(res: &Value) -> rmcp::model::GetPromptResult {
    let content = res
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let description = res
        .get("description")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let message =
        rmcp::model::PromptMessage::new_text(rmcp::model::PromptMessageRole::User, content);
    let mut result = rmcp::model::GetPromptResult::new(vec![message]);
    if let Some(description) = description {
        result = result.with_description(description);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T021/T022: confirma que todas las herramientas registran de verdad — nombre único, y que
    /// generar el `JsonSchema` de cada Input no falla (`list_all()` lo fuerza) — sin esto, un
    /// error de macro en una sola herramienta podría colar un panic en tiempo de arranque real
    /// que ningún test HTTP superficial (que solo comprueba el gate, no el catálogo) detectaría.
    ///
    /// El número exacto crece con cada spec que añade tools nuevas (específicas o genéricas
    /// como `gastos_get_report`) — 77 en specs/037 original, luego specs/038 (+4) y specs/039
    /// (+13, contadas 93 antes de specs/040), specs/040 (+5: aportaciones familiares +
    /// atribución de línea, 98), specs/041 (+1: `gastos_list_recurring_expenses`, 99), ahora
    /// specs/042 (+6: settings get/set, evolución, descomposición, IPC, comparación de
    /// establecimientos — ninguna encaja en el despacho genérico de `gastos_get_report`, todas
    /// necesitan tool propia), 106 hasta que se retiró la tool de consulta de plan/cuenta
    /// externa (-1: 105).
    /// Este test se desincronizó silenciosamente durante 038/039 (el número real ya era 93 antes
    /// de esa spec, no 77) — actualizar aquí SIEMPRE que se añada o retire una tool, en el mismo
    /// commit.
    #[test]
    fn el_catalogo_registra_todas_las_herramientas_sin_duplicados_ni_fallos_de_schema() {
        let tools = GastosTools::tool_router().list_all();
        assert_eq!(tools.len(), 105, "se esperaban 105 herramientas");

        let mut names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        let before = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), before, "nombres de herramienta duplicados");

        assert!(names.contains(&"gastos_list_tickets"));
        assert!(names.contains(&"gastos_create_ticket"));
        assert!(names.contains(&"gastos_auth_me"));
        assert!(!names.contains(&"gastos_learn_bank_format"));
    }

    /// specs/043-mcp-standard-prompts T007: `list_prompts`/`get_prompt` traducen correctamente la
    /// respuesta JSON del agente (`GET /api/mcp-prompts/public...`) a los tipos `rmcp` — la parte
    /// determinista sin red de estos dos métodos, extraída en funciones puras justamente para
    /// poder testearla sin un agente de prueba real.
    #[test]
    fn list_prompts_traduce_el_catalogo_publico_del_agente() {
        let res = json!([
            {
                "name": "cierre-de-mes",
                "description": "Cierre de mes",
                "arguments": [{"name": "mes", "description": null, "required": false}],
            },
            {
                "name": "sin-argumentos",
                "description": null,
                "arguments": [],
            },
        ]);

        let prompts = prompts_from_public_list_json(&res);
        assert_eq!(prompts.len(), 2);
        assert_eq!(prompts[0].name, "cierre-de-mes");
        assert_eq!(prompts[0].description.as_deref(), Some("Cierre de mes"));
        let args = prompts[0].arguments.as_ref().unwrap();
        assert_eq!(args[0].name, "mes");
        assert_eq!(args[0].required, Some(false));
        assert_eq!(prompts[1].description, None);
    }

    #[test]
    fn get_prompt_traduce_el_contenido_ya_resuelto_en_un_mensaje_de_rol_usuario() {
        let res = json!({
            "name": "cierre-de-mes",
            "description": "Cierre de mes",
            "content": "Resumen de agosto",
        });

        let result = get_prompt_result_from_json(&res);
        assert_eq!(result.description.as_deref(), Some("Cierre de mes"));
        assert_eq!(result.messages.len(), 1);
        assert_eq!(
            result.messages[0].role,
            rmcp::model::PromptMessageRole::User
        );
        match &result.messages[0].content {
            rmcp::model::PromptMessageContent::Text { text } => {
                assert_eq!(text, "Resumen de agosto")
            }
            other => panic!("se esperaba contenido de texto, llegó {other:?}"),
        }
    }
}
