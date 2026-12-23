# Tasks: Captura y extracción de tickets por IA de visión en el agente remoto

- [x] T001 Migración `V10__vision_processing.sql` (campos `Detected*`).
- [x] T002 `domain::tickets`: `create_pending`, `mark_processing`/`mark_failed`,
  `count_duplicates`, `VisionExtractionUpdate`/`apply_vision_extraction`; `get_header`/
  `insert_line` promovidos a `pub(crate)`.
- [x] T003 `domain::providers::find_by_name_or_alias` (3 niveles: exacto/alias/subcadena).
- [x] T004 `domain::settings::get_one` (lectura de una única clave).
- [x] T005 `domain::vision_processing`: DTOs `FiscalExtractionResult`/`FiscalLineExtraction`,
  `build_system_prompt` (verbatim del .NET), `build_catalog_json`, `analyze_image` (HTTP,
  reqwest), `post_process_extraction`/`post_process_line` (verbatim FR-003–FR-006),
  `process_ticket` (orquestación FR-001/FR-002/FR-007/FR-008/FR-009) — 12 tests.
- [x] T006 Ruta interina `POST /api/tickets/process-image` en `rpc::dispatch.rs` +
  `resolve_vision_config` — test de extremo a extremo (sin `Vision:ApiKey` → 400).
- [x] T007 `cargo test`/`clippy`/`fmt` limpios (193 tests, 13 nuevos).
- [x] T008 `dotnet test` — no regresión (spec agent-only).
- [ ] T009 Validación en vivo — diferida junto con `specs/029`, `specs/030` y `specs/014`
  (decisión explícita del usuario, "finaliza, luego las probamos todas"). Necesitará una clave de
  API real de un proveedor del catálogo (`groq`) para probar el camino feliz de principio a fin;
  el camino de error (sin clave) ya está cubierto por test automatizado.
