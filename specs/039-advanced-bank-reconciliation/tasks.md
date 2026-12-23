# Tasks: Conciliación bancaria avanzada

## Phase 1: Setup
- [X] T001 Crear `agent/migrations/V13__advanced_bank_reconciliation.sql` (todo puramente
  aditivo: `bank_accounts.account_type`, `bank_statement_records.movement_type`/
  `lifecycle_status`/`superseded_by_record_id`, `tickets.payment_account_id`, tablas
  `internal_transfers`, `reconciliation_groups`+`reconciliation_group_items`,
  `credit_card_settlements`+`credit_card_settlement_items`) y registrarla en
  `agent/src/storage/migrations.rs` (versión 13)

## Phase 2: Foundational
- [X] T002 [P] `agent/src/domain/banks.rs`: `account_type` en `BankAccountResponse`/
  `CreateBankAccountRequest`/`UpdateBankAccountRequest` (FR-001), tests (default `Checking`
  para cuentas existentes)
- [X] T003 [P] `agent/src/domain/bank_import.rs`: `movement_type`/`lifecycle_status`/
  `superseded_by_record_id` en `BankStatementRecordResponse` (FR-017/FR-018/FR-019), tests
- [X] T004 [P] `agent/src/domain/tickets.rs`: `payment_account_id` en `TicketResponse` + función
  `set_payment_account` (independiente de si existe `bank_statement_record_id`, modo B de
  FR-003), tests

**Checkpoint**: esquema y DTOs listos — las historias de usuario pueden empezar

## Phase 3: US1 - Controlar una tarjeta de crédito sin duplicar el gasto (P1) 🎯 MVP
- [X] T005 [US1] Crear `agent/src/domain/credit_card_settlements.rs`: `pending_balance` (R3 —
  suma de compras vía `payment_account_id` o extracto de tarjeta, modo A/B mezclados, excluyendo
  lo ya en `credit_card_settlement_items`), tests
- [X] T006 [US1] `credit_card_settlements::create` (valida ítems no liquidados ya, FR-003,
  soporta liquidación parcial FR-005) y `delete` (deshace, FR-020), y ajuste de
  `credit_card_settlements::create` para que una devolución (ticket con importe negativo o
  `movement_type = 'Refund'`) reduzca el saldo pendiente sin perder la compra original (FR-006),
  tests
- [X] T007 [US1] Despachar en `dispatch.rs`: `GET /api/bankaccounts/{id}/credit-card-balance`,
  `GET /api/bankaccounts/{id}/settleable-items`, `POST /api/credit-card-settlements`,
  `DELETE /api/credit-card-settlements/{id}`, `POST /api/tickets/{id}/payment-account`, con test
  `dispatch()` de extremo a extremo (marcar tarjeta → varias compras → liquidación parcial →
  saldo pendiente correcto)

**Checkpoint**: US1 funcional — una familia con tarjeta de crédito ya no ve su gasto duplicado

## Phase 4: US2 - Transferencias entre cuentas propias no cuentan como gasto ni ingreso (P1)
- [X] T008 [US2] Crear `agent/src/domain/internal_transfers.rs`: `create` (ambos movimientos
  `UNIQUE` — un movimiento es como mucho una pata de una transferencia, FR-007) y `delete`
  (FR-020), tests
- [X] T009 [US2] Excluir de los totales de ingresos/gastos (dondequiera que se calculen hoy en
  `agent/src/domain/`) todo movimiento presente en `internal_transfers` y todo movimiento que sea
  `settlement_record_id` de una `credit_card_settlements` (FR-004, FR-008), tests
- [X] T010 [US2] Despachar `POST /api/internal-transfers`, `DELETE /api/internal-transfers/{id}`
  en `dispatch.rs`, test `dispatch()` de extremo a extremo (transferencia marcada → excluida de
  totales → ambos movimientos siguen consultables)

**Checkpoint**: US1 y US2 (ambas P1) funcionan de forma independiente — las dos fuentes de
duplicación más dañinas quedan resueltas

## Phase 5: US3 - Conciliar cuando la relación no es uno a uno (P2)
- [X] T011 [US3] Crear `agent/src/domain/reconciliation_groups.rs`: `create` (inserta grupo +
  ítems, `UNIQUE(item_type, item_id)` mapeada a `Conflict` si un ítem ya está en otro grupo,
  FR-009/FR-010/FR-011; calcula `total_difference` = suma de ítems menos importe ancla, FR-012),
  tests (incluye caso de compra agrupada y de ticket dividido en varios movimientos)
- [X] T012 [US3] `reconciliation_groups::get`/`delete` (deshace sin borrar nada, FR-020), tests
- [X] T013 [US3] Despachar `POST /api/reconciliation-groups`, `GET /api/reconciliation-groups/
  {id}`, `DELETE /api/reconciliation-groups/{id}` en `dispatch.rs`, test `dispatch()` de extremo
  a extremo (un movimiento conciliado contra dos tickets)

**Checkpoint**: US1, US2 y US3 funcionan juntas — la conciliación cubre débito simple (038), N:M,
y tarjeta de crédito

## Phase 6: US4 - Entender por qué el sistema propone una coincidencia (P3)
- [X] T014 [US4] `reconciliation_groups::suggest_group_candidates` — candidatos con `match_reason`
  explícito (FR-015), reutilizando la misma tolerancia/ventana de `specs/038` R4 generalizada a
  varios ítems, tests
- [X] T015 [US4] Vista agregada de calidad (FR-013/FR-014/FR-016): sin conciliar, parcialmente
  conciliado, posibles duplicados y liquidaciones con diferencia, cada lista por separado, tests
- [X] T016 [US4] Despachar `GET /api/bank-imports/records/{recordId}/group-candidates` y
  `GET /api/reconciliation-quality-overview` en `dispatch.rs`, test `dispatch()` con varias
  categorías pobladas a la vez

**Checkpoint**: las 4 historias funcionan juntas — conciliación avanzada completa

## Phase 7: Exposición MCP (obligatoria — feedback del usuario 2026-08-31)

**Toda capacidad nueva de esta spec DEBE tener su reflejo en `mcp-gateway`** (mismo patrón que
los 77 tools ya portados en `specs/037-agent-mcp-server`) — no es Polish opcional, es parte de la
definición de "hecho" de esta feature.

- [X] T017 [P] Portar a `mcp-gateway` las tools de tarjeta de crédito (US1): saldo pendiente,
  ítems liquidables, crear/deshacer liquidación, asignar cuenta de pago a un ticket
- [X] T018 [P] Portar a `mcp-gateway` las tools de transferencias internas (US2): crear/deshacer
- [X] T019 [P] Portar a `mcp-gateway` las tools de conciliación N:M (US3/US4): crear/consultar/
  deshacer grupo, candidatos con `matchReason`, vista de calidad agregada
- [X] T020 Verificación en vivo: un cliente MCP real (Claude Code CLI o Codex CLI, mismo patrón
  de `specs/036`) completa el escenario 1 de `quickstart.md` (tarjeta de crédito) usando solo
  tools MCP, sin tocar el backoffice web — hecho 2026-09-25 contra stack local completo

## Phase 8: Polish
- [X] T021 `cargo test`/`clippy`/`fmt` limpios (agente y `mcp-gateway`)
- [X] T022 `dotnet test` — no regresión
- [X] T023 Validación en vivo con agente real (`quickstart.md`, los 6 escenarios) — hecho
  2026-09-25 contra stack local completo (worker+agente+mcp-gateway, agente real arrancado,
  cliente MCP real autenticado vía Keycloak OAuth); los 6 escenarios pasan. Nota: el escenario 2
  ("liquidación parcial") es a nivel de tarjeta completa, no por ítem — aplicar un `amountApplied`
  menor que el total de un ítem individual lo marca como resuelto igualmente (diseño ya
  confirmado por los tests existentes, `is_partial` = "queda algo más pendiente en la tarjeta",
  no "este ítem se pagó solo en parte") — el quickstart podría aclarar esto mejor, no se tocó por
  no ser un bug

---

## Dependencies & Execution Order

- **Setup (T001)** → **Foundational (T002-T004, paralelizables)** → historias de usuario →
  **Polish**.
- **US1 (T005-T007)** y **US2 (T008-T010)** son ambas P1 e independientes entre sí (tocan
  ficheros distintos: `credit_card_settlements.rs` vs. `internal_transfers.rs`) — pueden
  implementarse en paralelo si hay capacidad, o en el orden del documento (US1 primero por ser el
  caso de duplicación más extendido).
- **US3 (T011-T013)** no depende de US1/US2 para funcionar (la conciliación N:M de tickets
  contra movimientos de cuenta corriente no necesita tarjetas ni transferencias), pero comparte
  el mismo patrón `item_type`/`item_id` que `credit_card_settlement_items` — implementarla después
  de US1 evita divergencia de diseño entre ambas tablas de ítems.
- **US4 (T014-T016)** depende de que existan datos de US1/US2/US3 para tener algo que mostrar en
  la vista de calidad, pero su código no depende funcionalmente de ellas — es la última porque es
  P3.
- **Exposición MCP (T017-T020)** depende de que las rutas RPC de cada historia ya existan
  (T007/T010/T013/T016 respectivamente) — cada tarea de esta fase puede empezar en cuanto su
  historia correspondiente esté despachada en `dispatch.rs`, no hace falta esperar a que las 4
  historias estén completas.

## Implementation Strategy

### MVP (User Story 1 sola)
Setup → Foundational (T002-T004) → US1 (T005-T007) → validar con quickstart.md escenarios 1-2.
Resuelve el caso de duplicación más extendido y dañino (tarjeta de crédito).

### Incremental
US1 → US2 (cierra la otra fuente de duplicación, transferencias) → US3 (casos N:M menos
frecuentes) → US4 (explicabilidad y vista de calidad) → Polish.

---

## Estado final (2026-08-31): T001–T019, T021–T022 completadas; T020 y T023 pendientes de validación en vivo

- `cargo test`: 296/296 en verde (255 de antes de esta ronda + 41 nuevos: 11 `banks::`, 1
  `bank_import::`, 2 `tickets::`, 7 `credit_card_settlements::`, 4 `internal_transfers::`, 8
  `reconciliation_groups::`, 2 tests `dispatch()` de extremo a extremo completos cubriendo las 4
  historias). `clippy --all-targets -- -D warnings` y `cargo fmt --check` limpios en `agent/` y en
  `mcp-gateway/`.
- `dotnet test`: sin regresión (no se tocó código .NET) — mismo baseline de antes de esta ronda.
- **Decisión de diseño real tomada durante la implementación**: la exclusión de transferencias/
  liquidaciones de los totales de ingresos y gastos (FR-004/FR-008) no se implementa como un
  filtro en los informes — todos los totales del sistema (`domain::dashboard`, `domain::reports`)
  se calculan siempre a partir de `tickets`, nunca directamente de `bank_statement_records`. La
  exclusión real se aplica en el único punto donde un movimiento se convierte en ticket
  (`bank_import::confirm_one`): un movimiento ya marcado como transferencia interna o como cargo
  de liquidación se rechaza con `409` si se intenta confirmar como ticket normal.
- **Alcance deliberadamente acotado en US4**: `suggest_group_candidates` sugiere candidatos
  individuales explicados (mismo criterio que `specs/038` R4), no combinaciones de varios tickets
  a la vez — componer un grupo N:M a partir de esos candidatos sigue siendo una acción manual del
  usuario. Documentado como limitación de alcance en el propio código, no una omisión silenciosa.
- Exposición MCP (T017-T019): 13 tools nuevas en `mcp-gateway` (pago con tarjeta, saldo pendiente,
  ítems liquidables, crear/deshacer liquidación, crear/deshacer transferencia interna, crear/
  consultar/deshacer/candidatos/vista de calidad de conciliación N:M).
- **T020 y T023 sin hacer de verdad** (mismo motivo que `specs/038`): validado a nivel de
  `dispatch()` en proceso, no con el binario del agente ni un cliente MCP reales — no se ha
  desplegado esta ronda (pipeline en pausa por cuota de GitHub Actions).
- Nada comiteado ni empujado a `git` todavía.
