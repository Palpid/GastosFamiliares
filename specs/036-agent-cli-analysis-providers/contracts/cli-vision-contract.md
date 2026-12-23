# Contrato: análisis de tickets vía CLI == vía HTTP

## RPC / rutas — sin cambios

- `POST /api/tickets/process-image` (ruta interina de `specs/031`) — sin cambios de forma en la
  petición ni en la respuesta.
- Disparador real por Telegram (`specs/032`) — sin cambios de forma.
- `GET /api/providers/vision` — el catálogo sigue igual salvo una entrada más (`codex-cli`), ya
  cubierto por el contrato de `specs/030` (`ServiceCatalogEntry`).
- `POST /api/providers/test-connection` — sin cambios; `test_cli_connection` sigue probando solo
  `{command} --version`, tanto para `claude` como para `codex`.

## Contrato observable del resultado — idéntico entre proveedores

Cualquier llamador de `process_ticket` (RPC interino o Telegram) MUST ver el mismo contrato de
resultado sin importar si el proveedor de visión activo es HTTP o CLI:

- **Éxito**: el ticket queda `Completed`, con líneas guardadas, mismos campos rellenos
  (`genericArticleCode`, `vatRate`, `unit`, `taxBase`/`vatAmount` — FR-002/SC-002 de
  `specs/031`, sin cambios).
- **Fallo** (de cualquier causa — red para HTTP, proceso/timeout/parseo para CLI): el ticket queda
  `Failed`, `VisionProcessingResult.errorMessage` con un texto descriptivo — el formato del
  mensaje puede variar (menciona el proveedor y la causa), pero la FORMA de la respuesta
  (`extraction: null, errorMessage: string`) es idéntica.
- **Nunca**: un panic, un ticket indefinidamente en `Processing`, ni una respuesta con forma
  distinta según el tipo de proveedor.

## Qué NO cambia

- El esquema de `tickets`/`ticket_lines` — sin migración.
- El catálogo de proveedores de **texto** — sin ninguna entrada ni comportamiento nuevo (ver nota
  de alcance en `spec.md`).
- La UI de Ajustes — ya renderiza cualquier entrada de catálogo con `kind: "Cli"` genéricamente
  desde `specs/030`; una entrada más no exige cambio de frontend.
