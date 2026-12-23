# Spec: Captura y extracción de tickets por IA de visión en el agente remoto

Puerto de `specs/001-ticket-capture-vision` — `VisionProcessingUseCases.ProcessTicketAsync` /
`PostProcessExtraction` / `PostProcessLine`, usando el adaptador HTTP de
`specs/030-agent-ai-vision-text-services` para la llamada real a la IA.

## Nota de alcance: sin disparador Telegram todavía

En el baseline .NET, `VisionProcessingUseCases.ProcessTicketAsync(ticketId)` **no tiene ruta REST
propia** — el único llamador es `TelegramMessageHandler` (`specs/014-telegram-bot`, siguiente y
última ronda de este lote), que crea el ticket `Pending` con la imagen ya descargada y entonces
invoca el procesado. Como `specs/014` aún no está portado, no hay ningún disparador real en el
agente para esta capacidad.

Para poder validarla en vivo hoy, `rpc::dispatch` expone `POST /api/tickets/process-image` — una
ruta **interina, sin equivalente en el baseline .NET**, que hace en un solo paso lo que allí hacen
dos componentes separados (crear el ticket `Pending` + procesarlo). Se espera que quede
superseded/reutilizada por dentro cuando `specs/014` aporte la intake real por Telegram (mismo
patrón: crear ticket, luego `domain::vision_processing::process_ticket`).

## Functional Requirements

Mismos FR-001 a FR-009 que `specs/001` (ver ese spec.md para el detalle completo), portados
verbatim en `domain::vision_processing`:

- **FR-001/FR-002**: `Pending`→`Processing`→(`Completed`|`Failed`); un fallo de la llamada a IA
  nunca deja escapar un `panic`/error de Rust — se traduce a `Failed` + `errorMessage`.
- **FR-003**: código de artículo genérico validado contra el catálogo activo (case-insensitive,
  igual que el `HashSet<string>` de .NET); sin match o sin código → `UNKNOWN` +
  `requiresReview=true` + `classificationSource=Fallback`.
- **FR-004**: IVA por defecto 21% si falta; el IVA del catálogo prevalece solo si la línea trae
  0 o el propio 21% por defecto.
- **FR-005**: base imponible/cuota calculadas cuando faltan, con IVA desglosado o incluido.
- **FR-006**: unidad por defecto `"U."` si la IA no la detecta.
- **FR-007**: enlace automático de proveedor (3 niveles: exacto/alias/subcadena, reutiliza
  `domain::providers::find_by_name_or_alias`) o, si no hay coincidencia, persistencia de los
  campos `Detected*` (migración `V10__vision_processing.sql`, puramente aditiva).
- **FR-008**: posible duplicado si `description` + `ticket_date` + `total` coinciden con otro
  ticket (excluyendo el propio).
- **FR-009**: un fallo al cargar el catálogo o al guardar una línea nunca aborta el ticket ya
  procesado — se continúa con datos parciales/seguros.

## Alcance explícitamente fuera de esta ronda

- **Adaptador CLI para el análisis real** (a diferencia del simple `{command} --version` de
  `specs/030`, que solo prueba conectividad): no portado — solo el transporte HTTP único
  (FR-002 de `specs/015`).
- **Intake real por Telegram**: `specs/014-telegram-bot`, siguiente ronda.
- **Interpretación de extractos bancarios** (`specs/007`, el otro consumidor de
  `specs/015-ai-vision-and-text-services`): fuera de este lote de 14 capacidades.

## Success Criteria

- **SC-001**: un ticket procesado siempre termina en `Completed` o `Failed`, nunca queda
  indefinidamente en `Processing`.
- **SC-002**: cada línea procesada tiene siempre `genericArticleCode`, `vatRate`, `unit` y
  `taxBase`/`vatAmount` rellenos (valor real o su default documentado).

## Dependencies

- `specs/030-agent-ai-vision-text-services` (adaptador HTTP, catálogo de proveedores, ajustes
  `Vision:Provider`/`Vision:ApiKey`).
- `specs/021-agent-product-catalog` (catálogo de artículos genéricos usado para clasificar).
- `specs/020-agent-providers-locations` (`find_by_name_or_alias`, nuevo en esta ronda).
- `specs/018-agent-ticket-lifecycle` (esquema de tickets/líneas, reutilizado y extendido).

## Evidence

- `agent/src/domain/vision_processing.rs` (nuevo).
- `agent/src/domain/tickets.rs` (`create_pending`, `mark_processing`/`mark_failed`,
  `count_duplicates`, `apply_vision_extraction` — nuevos; `get_header`/`insert_line` promovidos a
  `pub(crate)`).
- `agent/src/domain/providers.rs::find_by_name_or_alias` (nuevo).
- `agent/migrations/V10__vision_processing.sql` (campos `Detected*`).
- `agent/src/rpc/dispatch.rs::handle_ticket_route` (ruta `POST /api/tickets/process-image`,
  interina).
- `src/GastosFamiliares.Application/UseCases/VisionProcessingUseCases.cs`,
  `src/GastosFamiliares.Infrastructure/Services/OpenAiCompatibleVisionAdapter.cs`,
  `src/GastosFamiliares.Infrastructure/Services/VisionPrompts.cs` (baseline .NET).
