# Tasks: Conciliación bancaria explícita

## Phase 1: Setup
- [X] T001 Crear `agent/migrations/V12__bank_reconciliation.sql` (tabla `bank_reconciliations`:
  `bank_statement_record_id` UNIQUE + `ticket_id` UNIQUE + `match_type` + `match_confidence` +
  `created_at`; nuevo valor `'Reconciled'` de `bank_statement_records.status`, sin tocar los
  existentes) y registrarla en `agent/src/storage/migrations.rs` (versión 12)

## Phase 2: Foundational
- [X] T002 [P] Crear `agent/src/domain/bank_reconciliation.rs` (DTOs `camelCase`:
  `ReconciliationResponse`, `TicketCandidate`, `PeriodicExpenseCandidate`,
  `ReconciliationCandidates`, `ReconcileRequest`) + helper interno de inserción que mapea la
  violación de cualquiera de las dos `UNIQUE` a `DomainError::Conflict` con mensaje explícito
  (FR-003), y lectura por `ticket_id`/`bank_statement_record_id`
- [X] T003 [P] `agent/src/domain/tickets.rs`: `TicketResponse` gana `bank_statement_record_id:
  Option<i64>` (FR-011), tests
- [X] T004 [P] `agent/src/domain/periodic_expenses.rs`: extraer de la `generate_one` privada
  existente un helper compartido parametrizado por fecha/importe/`entry_method`/
  `bank_statement_record_id` opcional (research.md R6); `generate_one` (generación diaria) lo
  llama igual que antes (mismo comportamiento, sin cambio observable) — tests de no-regresión de
  `specs/023`

**Checkpoint**: esquema y DTOs listos — las historias de usuario pueden empezar

## Phase 3: US1 - Vincular un movimiento a un ticket ya existente (P1) 🎯 MVP
- [X] T005 [US1] `bank_reconciliation::link_ticket` — inserta la fila (FR-001), busca/valida
  sin restringir por cuenta bancaria (FR-002), calcula `amountMismatchWarning` cuando la
  diferencia supera el 10% del importe del movimiento sin bloquear (FR-009), tests (incluye
  rechazo por ticket ya conciliado, FR-003)
- [X] T006 [US1] `bank_import::confirm_one` inserta también una fila en `bank_reconciliations`
  con `match_type = 'Manual'` al crear el ticket nuevo — edge case de spec.md ("mismo modelo,
  solo otra forma de llegar al mismo estado final"), tests
- [X] T007 [US1] `bank_reconciliation::unlink` — borra la fila, `tickets.bank_statement_
  record_id = NULL`, `bank_statement_records.status = 'Pending'`, todo en una transacción
  (FR-008), tests
- [X] T008 [US1] Despachar en `dispatch.rs`: `POST /api/bank-imports/records/{recordId}/
  reconcile` (con `ticketId`), `DELETE /api/bank-reconciliations/{id}`, `GET /api/tickets/
  {ticketId}/reconciliation`, con test `dispatch()` de extremo a extremo (vincular → consultar
  desde el ticket → deshacer → volver a vincular)

**Checkpoint**: US1 funcional y testeable de forma independiente — evita duplicados vinculando a
un ticket ya existente, sin sugerencias ni distinción de origen todavía

## Phase 4: US4 - Vincular un movimiento a un gasto periódico ya existente (P1)
- [X] T009 [US4] `bank_reconciliation::link_periodic_expense` — comprueba que `next_date` no
  avanzó desde que se calculó la operación (rechaza con `Conflict` si ya se generó un ticket
  para esa ocurrencia por la vía diaria, FR-014), genera el ticket con el helper de T004 usando
  fecha/importe del movimiento y `entry_method = 'BankStatement'` (FR-013), llama a
  `advance_next_date`, e inserta la fila de conciliación (mismo camino que T005), todo en una
  transacción; tests (incluye el rechazo de FR-014)
- [X] T010 [US4] Extender `POST /api/bank-imports/records/{recordId}/reconcile` en `dispatch.rs`
  para aceptar `periodicExpenseId` como alternativa a `ticketId`, test `dispatch()` de extremo a
  extremo (vincular a gasto periódico → `next_date` avanzada → ticket nuevo visible y conciliado)

**Checkpoint**: US1 y US4 funcionan de forma independiente — las dos rutas para evitar duplicados
del pedido original de F17 están cubiertas

## Phase 5: US2 - El sistema sugiere posibles coincidencias (P2)
- [X] T011 [US2] `bank_reconciliation::suggest_candidates` — candidatos de tickets (FR-004,
  tolerancia de redondeo + ventana ±3 días, excluyendo tickets ya conciliados) y de gastos
  periódicos activos (FR-015, mismo criterio sobre `next_date`/`amount`), ambas listas ordenadas
  por cercanía de importe y luego de fecha (FR-005), tests (incluye el caso sin candidatos)
- [X] T012 [US2] Despachar `GET /api/bank-imports/records/{recordId}/candidates` en
  `dispatch.rs`, test `dispatch()` con varios candidatos y verificación del orden

**Checkpoint**: revisar un movimiento ya presenta sugerencias en vez de exigir búsqueda manual

## Phase 6: US3 - Distinguir conciliaciones automáticas de manuales (P3)
- [X] T013 [US3] Endurecer `ReconcileRequest`/`link_ticket`/`link_periodic_expense`: `match_
  confidence` solo se acepta/persiste junto con `matchType = "Automatic"` (se ignora o rechaza si
  viene con `"Manual"`); `ReconciliationResponse` y `GET /api/tickets/{id}/reconciliation`
  exponen `matchType`/`matchConfidence` de forma que ambos orígenes sean distinguibles sin datos
  adicionales (SC-004), tests que cubren los dos escenarios de aceptación de US3

**Checkpoint**: las tres historias P1/P1/P2 más la de auditoría P3 funcionan juntas

## Phase 7: Exposición MCP (obligatoria — feedback del usuario 2026-08-31, añadida retroactivamente)

**Toda capacidad nueva DEBE tener su reflejo en `mcp-gateway`** (mismo patrón que los 77 tools ya
portados en `specs/037-agent-mcp-server`) — se añade aquí porque esta regla llegó después de
planificar 038, pero aplica igual con carácter retroactivo.

- [X] T014 Portar a `mcp-gateway` las tools de conciliación de 038: vincular a ticket/gasto
  periódico, candidatos sugeridos, deshacer, consultar conciliación de un ticket

## Phase 8: Polish
- [X] T015 `cargo test`/`clippy`/`fmt` limpios (agente y `mcp-gateway`)
- [X] T016 `dotnet test` — no regresión
- [X] T017 Validación en vivo con agente real (`quickstart.md`, los 7 escenarios) — hecho
  2026-09-25 contra un stack local completo (worker+agente+mcp-gateway, agente real arrancado,
  cliente MCP real autenticado vía Keycloak OAuth) — los 7 escenarios pasan. Encontrado y
  arreglado un bug real de pérdida silenciosa de datos en `gastos_confirm_bank_import` (ver
  memoria de sesión) y un hueco de documentación en este mismo fichero (sección 6,
  `periodicExpenseNextDate` no estaba en el ejemplo pese a ser obligatorio)

---

## Dependencies & Execution Order

- **Setup (T001)** → **Foundational (T002-T004, paralelizables entre sí)** → historias de
  usuario → **Polish**.
- **US1 (T005-T008)** y **US4 (T009-T010)** son ambas P1 y comparten la lógica de inserción de
  T002 y, en el caso de US4, el helper de T004 — se implementan en ese orden (US1 primero, ya que
  US4 reutiliza directamente `link_ticket`/T005 como último paso) pero son independientemente
  testeables (quickstart.md escenarios 1-2 vs. escenario 6).
- **US2 (T011-T012)** depende de que existan tickets/gastos periódicos conciliables pero no de
  que US1/US4 estén "terminadas" como feature — solo lee, no escribe.
- **US3 (T013)** es la más ligera: en su mayoría ya cubierta por T005/T009, solo endurece
  validación y cobertura de tests explícitos de la distinción de origen.

## Implementation Strategy

### MVP (User Story 1 sola)
Setup → Foundational (T002-T004) → US1 (T005-T008) → validar con quickstart.md escenarios 1-2 y
6bis (sección "flujo clásico sigue intacto"). Ya resuelve el problema central: cero duplicados al
vincular a un ticket ya existente.

### Incremental
US1 → US4 (cierra la otra mitad del problema de duplicados, gastos periódicos) → US2 (reduce
esfuerzo de búsqueda) → US3 (auditoría) → Polish.

---

## Estado final (2026-08-31): T001–T016 completadas, T017 pendiente de validación en vivo

- `cargo test`: 270/270 en verde (15 nuevos de `bank_reconciliation.rs` + 1 test `dispatch()` de
  extremo a extremo completo: candidatos → vincular a ticket → consultar desde el ticket →
  deshacer → volver a vincular → vincular a gasto periódico con avance de `next_date`).
  `clippy --all-targets -- -D warnings` y `cargo fmt --check` limpios, tanto en `agent/` como en
  `mcp-gateway/`.
- `dotnet test`: 740/740 en verde — sin regresión (no se tocó código .NET).
- **Bug real encontrado y arreglado durante la implementación**: `link_periodic_expense`
  recalculaba `expected_next_date` justo antes de compararlo con el valor actual — así nunca
  podía detectar que había cambiado (siempre coincidía consigo misma). Arreglado exigiendo que el
  llamador aporte el `nextDate` que vio en la sugerencia (`ReconcileRequest.
  periodicExpenseNextDate`, nuevo campo no previsto en el contrato original) — cubierto por el
  test `link_periodic_expense_ocurrencia_ya_generada_se_rechaza_fr014`, que falló hasta el
  arreglo.
- Exposición MCP (T014): 4 tools nuevas en `mcp-gateway` (`gastos_get_bank_reconciliation_
  candidates`, `gastos_reconcile_bank_record`, `gastos_delete_bank_reconciliation`,
  `gastos_get_ticket_reconciliation`).
- **T017 sin hacer de verdad**: la validación es a nivel de `dispatch()` en proceso (mismo camino
  de RPC/SQLite/sesión que un agente real), no con el binario del agente realmente arrancado —
  el despliegue está en pausa por la cuota de GitHub Actions agotada esta sesión. Pendiente de
  completar cuando se reanude.
- Nada comiteado ni empujado a `git` — sigue la pausa de publicación acordada con el usuario.
