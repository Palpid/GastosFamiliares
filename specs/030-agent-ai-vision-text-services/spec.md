# Spec: Catálogo de proveedores de IA y prueba de conexión en el agente remoto

Puerto conjunto de `specs/013-settings-and-ai-provider-catalog` FR-002–FR-005 (catálogo de
proveedores de IA + test-connection — explícitamente deferido de `specs/022-agent-settings`,
"Scoped down to FR-001 only") y `specs/015-ai-vision-and-text-services` (existencia de un
adaptador HTTP único compatible con el protocolo de chat estándar + adaptadores CLI con reintento
propio). El adaptador de **análisis real** (OCR de un ticket, interpretación de un extracto
bancario) es responsabilidad de quien lo consume — `specs/001-ticket-capture-vision` (próxima
ronda) y `specs/007-bank-statement-import` (no en el alcance de este lote) — esta spec cubre el
catálogo y la prueba de conexión que el backoffice usa para elegir/activar un proveedor.

## Functional Requirements

- **FR-001** (`specs/013` FR-002): el catálogo de proveedores de IA de visión y de texto es
  configuración estática, no de base de datos — en el agente, constantes Rust
  (`domain::ai_providers::VISION_PROVIDERS`/`TEXT_PROVIDERS`) con los mismos datos que
  `VisionProviders`/`TextProviders` en `appsettings.json`. La base de datos solo guarda cuál está
  activo y su clave de API — ya cubierto por el `domain::settings` genérico de `specs/022`, sin
  tabla ni código nuevo.
- **FR-002** (`specs/013` FR-003): cada entrada tiene un tipo de transporte, `"Http"` (por
  defecto) o `"Cli"`; el test de conexión se comporta distinto según el tipo.
- **FR-003** (`specs/013` FR-004): el test de conexión nunca deja escapar un error de Rust al
  llamador — timeout, red, proceso no encontrado o respuesta de error de la API se traducen todos
  a una `TestConnectionResponse { success: false, error: Some(...) }` con 200; solo una petición
  mal formada (falta `service`/`provider`, o falta `apiKey`/`baseUrl`/`model` para un proveedor
  HTTP) se rechaza con 400 antes de intentar nada.
- **FR-004** (`specs/013` FR-005): un proveedor `"custom"` no presente en el catálogo exige que la
  propia petición aporte `baseUrl` y `model`; si falta alguno, 400.
- **FR-005** (`specs/015` FR-002/FR-003): el transporte HTTP es un único adaptador
  (`test_http_connection`) válido para cualquier proveedor que hable el protocolo de chat
  compatible con OpenAI (`POST {baseUrl}/chat/completions`, `Authorization: Bearer {apiKey}`) —
  añadir un proveedor HTTP nuevo al catálogo no exige código nuevo, solo una entrada más.
- **FR-006** (`specs/015` FR-003/FR-004): el transporte CLI (`test_cli_connection`) ejecuta
  `{command} --version` con timeout de 10s vía subproceso — no valida autenticación, solo que el
  ejecutable exista y arranque.

## Success Criteria

- **SC-001**: `GET /api/providers/vision` y `GET /api/providers/text` devuelven el catálogo
  estático completo (3 y 2 entradas respectivamente).
- **SC-002**: `POST /api/providers/test-connection` nunca produce un error 500 ni deja caer la
  conexión del agente por un fallo de red/proceso del proveedor probado — siempre 200 con
  `success`/`error`, o 400 si la petición está mal formada.

## Dependencies

- `specs/022-agent-settings` (almacenamiento del proveedor activo/clave de API — reutilizado, sin
  cambios).

## Evidence

- `agent/src/domain/ai_providers.rs` (nuevo).
- `agent/src/rpc/dispatch.rs::handle_provider_route` (extendido, mismo `ProviderRoute` que
  `specs/020-agent-providers-locations` por compartir prefijo `/api/providers`, igual que el
  `ProvidersController` .NET).
- `src/GastosFamiliares.WebApi/Controllers/ProvidersController.cs` (baseline .NET —
  `GetVisionCatalog`/`GetTextCatalog`/`TestConnection`).
- `src/GastosFamiliares.WebApi/appsettings.json` (`VisionProviders`/`TextProviders`, fuente de los
  datos del catálogo).
