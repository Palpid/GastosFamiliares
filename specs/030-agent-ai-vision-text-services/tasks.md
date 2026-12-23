# Tasks: Catálogo de proveedores de IA y prueba de conexión en el agente remoto

- [x] T001 `domain::ai_providers`: catálogo estático (`VISION_PROVIDERS`/`TEXT_PROVIDERS`, mismos
  datos que `appsettings.json`), `list_vision_providers`/`list_text_providers`.
- [x] T002 `test_connection`: validación (FR-003/FR-004 de `specs/013`), resolución de
  catálogo/custom, tests.
- [x] T003 `test_http_connection` (reqwest, rustls, timeout 10s) — tests con un servidor HTTP
  mínimo local (éxito, error HTTP, puerto cerrado) sin añadir una dependencia de mocking.
- [x] T004 `test_cli_connection` (subproceso `{command} --version`, timeout 10s) — test con
  comando inexistente.
- [x] T005 Rutas en `rpc::dispatch.rs`: `GET /api/providers/vision`, `GET /api/providers/text`,
  `POST /api/providers/test-connection` — reutiliza el `ProviderRoute` de
  `specs/020-agent-providers-locations` (mismo prefijo).
- [x] T006 `cargo test`/`clippy`/`fmt` limpios (180 tests, 9 nuevos).
- [x] T007 `dotnet test` — no regresión (spec agent-only).
- [ ] T008 Validación en vivo — diferida junto con `specs/029`, `specs/001` y `specs/014`
  (decisión explícita del usuario, "finaliza, luego las probamos todas").
