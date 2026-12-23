# Tests de integración

Cargo descubre automáticamente los tests de integración como ficheros `.rs` sueltos directamente
bajo `agent/tests/` (cada uno se compila como un crate independiente) — no bajo un subdirectorio
como este. Los `unit`/`integration` de aquí son la carpeta de scaffolding pedida en `tasks.md`
(T007); los tests unitarios reales viven inline en cada módulo (`#[cfg(test)] mod tests`, 20 tests
pasando a fecha de la Fase 3) siguiendo la convención estándar de Rust.

Un test de integración real (agente completo hablando con un Worker de prueba) se añadirá como
`agent/tests/agent_worker_flow.rs` cuando la Fase 5 (US3, reconexión) y la Fase 6 (US4, despacho de
operaciones de negocio) tengan más superficie que cubrir — hoy ese flujo ya se validó
manualmente end-to-end (T027, ver `quickstart.md` pasos 1–4) con el agente y `wrangler dev` reales.
