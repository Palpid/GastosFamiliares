# Tasks: Entidad familiar — aportaciones y atribución del gasto

## Phase 1: Setup
- [x] T001 Crear `agent/migrations/V14__family_contributions.sql` (`bank_accounts.
  is_family_account`, tabla `family_contributions`, tabla `ticket_line_attributions` con
  `UNIQUE(ticket_line_id, member_id)`) y registrarla en `agent/src/storage/migrations.rs`
  (versión 14)

## Phase 2: Foundational
- [x] T002 [P] `agent/src/domain/banks.rs`: `is_family_account` en `BankAccountResponse`/
  `CreateBankAccountRequest`/`UpdateBankAccountRequest` (FR-007), tests
- [x] T003 [P] Crear `agent/src/domain/family_contributions.rs` (DTOs `camelCase`:
  `FamilyContributionResponse`, `CreateContributionRequest`) + CRUD puro (`create`, `get`,
  `list`, `delete`), sin lógica de propuesta automática todavía, tests
- [x] T004 [P] Crear `agent/src/domain/ticket_line_attributions.rs` (DTOs: atribuciones por
  línea) + `set_attributions`/`get_attributions` puros (reemplaza el conjunto de atribuciones de
  una línea de una vez, vacío = quitar atribución), tests

**Checkpoint**: esquema y DTOs listos — las historias de usuario pueden empezar

## Phase 3: US1 - Comparar aportación y gasto familiar sin calcular deudas (P1) 🎯 MVP
- [x] T005 [US1] `agent/src/domain/reports.rs`: nuevo tipo de informe `"FamilyContributions"` —
  aportación (`SUM(family_contributions.amount) WHERE status='Confirmed'`, incluye reintegros
  negativos), % de aportación, participación en ingresos (reutiliza `contribution_splits` de
  tickets `Ingreso`, sin cambios), gasto atribuido y % — **sin ningún campo de balance/saldo**
  (FR-002 a FR-006), tests (incluye el caso de un miembro en cero, FR-017)
- [x] T006 [US1] Extender el despacho existente de `/api/reports` en `dispatch.rs` para aceptar
  `reportType: "FamilyContributions"`, test `dispatch()` de extremo a extremo

**Checkpoint**: US1 funcional — el informe nuevo es consultable (con datos vacíos hasta que US2
aporte algo que mostrar)

## Phase 4: US2 - Registrar qué cuenta como aportación familiar (P1)
- [x] T007 [US2] `family_contributions::create` — `Transfer` y `Reintegro` nacen `Confirmed`
  directamente (FR-007, FR-018; un reintegro con importe negativo no toca ninguna fila anterior),
  tests
- [x] T008 [US2] Al confirmar un ticket de gasto pagado desde una cuenta personal (no marcada
  `is_family_account`) de un único miembro, insertar automáticamente una fila `family_
  contributions` con `status = 'Proposed'`, `source_type = 'DirectPayment'` (FR-008, research.md
  R4) — en `bank_import.rs::confirm_one` y en el flujo de confirmación manual de tickets
  existente, tests
- [x] T009 [US2] `family_contributions::confirm` (Proposed → Confirmed, `409` si ya estaba
  confirmada) y `delete` (descarta una propuesta o borra una registrada manualmente), tests
- [x] T010 [US2] Despachar `GET /api/family-contributions/proposed`, `POST /api/family-
  contributions`, `POST /api/family-contributions/{id}/confirm`, `DELETE /api/family-
  contributions/{id}` en `dispatch.rs`, test `dispatch()` de extremo a extremo (transferencia
  registrada → aparece confirmada; gasto pagado desde cuenta personal → aparece propuesta →
  confirmar → aparece en el informe de US1)

**Checkpoint**: US1 y US2 funcionan juntas — el informe ya refleja aportaciones reales

## Phase 5: US3 - Atribuir líneas de un ticket a miembros concretos (P2)
- [x] T011 [US3] `ticket_line_attributions::set_attributions` — reparto a partes iguales si no
  se indica proporción (FR-013), tests
- [x] T012 [US3] `reports.rs`: el cálculo de gasto atribuido de US1 (T005) considera las
  atribuciones de línea — el reparto general de `expense_splits` se redistribuye solo sobre el
  subtotal de líneas SIN atribución individual, nunca sobre el total completo del ticket
  (FR-014/FR-015, research.md R6), tests (incluye que la suma cubre el 100% del ticket)
- [x] T013 [US3] Despachar `PUT /api/tickets/{id}/lines/{lineId}/attributions` en `dispatch.rs`,
  test `dispatch()` de extremo a extremo (atribuir una línea → verificar en el informe de US1
  que el gasto atribuido de ese miembro sube exactamente ese importe)

**Checkpoint**: las 3 historias funcionan juntas

## Phase 6: Exposición MCP (obligatoria — feedback del usuario 2026-08-31)

**Toda capacidad nueva de esta spec DEBE tener su reflejo en `mcp-gateway`** (mismo patrón que
los tools ya portados en `specs/037-agent-mcp-server`).

- [x] T014 [P] Portar a `mcp-gateway` las tools de cuentas familiares y aportaciones (US1/US2):
  marcar cuenta familiar, listar propuestas, crear/confirmar/borrar aportación, consultar el
  informe `FamilyContributions`
- [x] T015 [P] Portar a `mcp-gateway` las tools de atribución de línea de ticket (US3)
- [x] T016 Verificación en vivo: un cliente MCP real completa el escenario 2-3 de `quickstart.md`
  (registrar transferencia, confirmar pago directo propuesto) usando solo tools MCP

## Phase 7: Polish
- [x] T017 `cargo test`/`clippy`/`fmt` limpios (agente y `mcp-gateway`)
- [x] T018 `dotnet test` — no regresión
- [x] T019 Validación en vivo con agente real (`quickstart.md`, los 7 escenarios) — 6/7 hechos
  2026-09-25 (escenarios 1,2,3,5,6,7); **descartado** el escenario 4 (ingreso personal no
  transferido) — no hay tool MCP que cree tickets de tipo `Ingreso` (solo alcanzable vía
  importación bancaria), fuera del alcance de esta spec

---

## Dependencies & Execution Order

- **Setup (T001)** → **Foundational (T002-T004, paralelizables)** → historias de usuario →
  **Exposición MCP** → **Polish**.
- **US1 (T005-T006)** y **US2 (T007-T010)** son ambas P1: US1 (el informe) puede implementarse y
  probarse antes de US2 con datos insertados directamente en tests, pero no tiene valor real de
  usuario hasta que US2 exista — se listan en el orden del spec (US1 primero, por ser la vista
  final) pero el orden natural de implementación es US2 → US1 si se prefiere ver datos reales
  cuanto antes.
- **US3 (T011-T013)** depende de que T005 (cálculo de gasto atribuido de US1) ya exista, porque
  T012 lo modifica directamente — no puede empezar antes de que US1 esté implementada.
- **Exposición MCP (T014-T016)** depende de que las rutas RPC de cada historia ya existan
  (T006/T010/T013 respectivamente).

## Implementation Strategy

### MVP (User Story 1 + 2 juntas)
Setup → Foundational (T002-T004) → US2 (T007-T010, para tener datos reales) → US1 (T005-T006,
para verlos) → validar con quickstart.md escenarios 1-4 y 6. Resuelve el valor central: un informe
de aportación/gasto atribuido fiable, sin cálculos de compensación.

### Incremental
US2+US1 → US3 (atribución de línea, más precisión) → Exposición MCP → Polish.
