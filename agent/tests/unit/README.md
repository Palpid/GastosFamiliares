# Tests unitarios

Los tests unitarios del agente viven inline en cada módulo (`#[cfg(test)] mod tests`), la
convención estándar de Rust — no en ficheros sueltos bajo este directorio. 20 tests pasando a
fecha de la Fase 3 (`cargo test`), cubriendo identidad, migraciones, criptografía, RPC, login y
sesión. Ver `agent/tests/integration/README.md` para el motivo de mantener este directorio como
scaffolding.
