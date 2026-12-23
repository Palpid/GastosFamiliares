//! Transporte del bot de Telegram (`specs/032-agent-telegram-bot`) — cliente HTTP crudo de la
//! API de Bots (sin librería de terceros) + bucle de long-polling en segundo plano.

pub mod api;
pub mod poller;
