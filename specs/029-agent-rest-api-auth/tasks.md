# Tasks: Formalización de API REST y autenticación en el agente remoto

- [x] T001 Auditar las 11 capacidades ya portadas contra FR-001–FR-008 de `specs/006` (ver
  spec.md "Estado de partida") — sin código nuevo, solo confirmación.
- [x] T002 `handle_me` en `rpc::dispatch.rs`: `GET /api/auth/me`, reutiliza
  `domain::members::get_detail`, test de extremo a extremo (JSON camelCase, `name` correcto).
- [x] T003 `cargo test`/`clippy`/`fmt` limpios.
- [x] T004 `dotnet test` — no regresión (spec agent-only).
- [ ] T005 Validación en vivo — diferida: se prueban las 4 capacidades restantes juntas al final
  (decisión explícita del usuario, "finaliza, luego las probamos todas").
