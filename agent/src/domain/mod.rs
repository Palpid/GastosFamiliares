//! Puerto de dominio genérico para las capacidades de negocio incorporadas por referencia
//! (FR-023, `specs/001-016`).
//!
//! Cada submódulo aquí implementa **una** de esas 16 capacidades, expuesta a través del
//! despacho genérico de `rpc::dispatch` (T041). `tickets` ya es una capacidad **completa**
//! (`specs/018-agent-ticket-lifecycle`: revisión, gasto manual, transición de estado, borrado en
//! cascada, navegación, normalización), no solo el subconjunto de solo lectura portado
//! originalmente como referencia en la Fase 6 de `specs/017-remote-local-agent` (T039–T044).
//! Quedan 14 de las 16 capacidades de FR-023 sin portar — cada una sigue su propia ronda de
//! `/speckit-tasks`, reutilizando exactamente este mismo patrón:
//!
//! 1. Una función `pub fn <operación>(conn: &Connection, ...) -> Result<T, DomainError>` que
//!    solo conoce SQLite (sin saber nada de HTTP, RPC ni cifrado — mismo espíritu que un
//!    `UseCase` del sistema .NET actual, Principio I de la constitución). `DomainError`
//!    (`domain::tickets::DomainError`) es el tipo de error compartido: `NotFound`→404,
//!    `Validation`→400, `Internal`→500 (`rpc::dispatch::domain_error_to_status`).
//! 2. Un caso en `rpc::dispatch::parse_ticket_route`/`handle_ticket_route` (o su equivalente por
//!    capacidad) que decodifica el payload, valida la sesión (`auth::middleware::require_session`,
//!    salvo para login) y llama a la función anterior.

pub mod ai_providers;
pub mod backups;
pub mod bank_import;
pub mod bank_reconciliation;
pub mod banks;
pub mod catalog;
pub mod credit_card_settlements;
pub mod dashboard;
pub mod family_contributions;
pub mod internal_transfers;
pub mod mcp_bridge;
pub mod mcp_prompts;
pub mod members;
pub mod periodic_expenses;
pub mod price_index;
pub mod providers;
pub mod reconciliation_groups;
pub mod recurring_expenses;
pub mod reports;
pub mod seed_control;
pub mod settings;
pub mod telegram;
pub mod ticket_line_attributions;
pub mod tickets;
pub mod vision_processing;
