# Tasks: Importación de extractos bancarios a través del agente remoto

## Phase 1: Setup
- [x] T001 Crear `agent/migrations/V9__bank_import.sql` (5 tablas + `tickets.bank_statement_record_id`)
  y registrarla

## Phase 2: Foundational
- [x] T002 Crear `agent/src/domain/banks.rs` (DTOs `camelCase` de Bank/BankAccount)
- [x] T003 Crear `agent/src/domain/bank_import.rs` (DTOs `camelCase` de Import/Record/Review/Confirm)

## Phase 3: US1 - Bancos y cuentas (P1)
- [x] T004 [US1] `domain::banks::{list,get,create,update,delete}_bank`, tests
- [x] T005 [US1] `domain::banks::{list,get,create,update,delete}_account` (+ miembros N:M), tests
- [x] T006 [US1] `domain::banks::update_account_members`, `get_balance` (FR-010, R sin nueva), tests
- [x] T007 [US1] Despachar `/api/banks*`, `/api/bankaccounts*` en `dispatch.rs`, con test `dispatch()` camelCase

## Phase 4: US2 - Subida y parseo (P1)
- [x] T008 [US2] `domain::bank_import::parse_csv` (formato fijo, research.md R1) + `import_hash`
  (R2), tests (CSV válido, CSV inválido → error)
- [x] T009 [US2] `domain::bank_import::upload` (transiciones Pending→Parsing→Parsed/Failed, FR-002),
  `list_imports`, `get_import`, `list_records`, `delete_import`, tests
- [x] T010 [US2] Despachar `/api/bank-imports`, `/upload`, `/{id}`, `/{id}/records` en `dispatch.rs`

## Phase 5: US3 - Revisión y confirmación (P1)
- [x] T011 [US3] `domain::bank_import::get_review` — detección de duplicados por hash (FR-003), tests
- [x] T012 [US3] `domain::bank_import::confirm` — tickets 1:1, tipo por signo (FR-005), reparto de
  ingreso por prioridad (FR-006, R3 igualitario con remanente), reparto de gasto (FR-007),
  duplicados automáticos de lo no confirmado/rechazado (FR-008), exige miembros (FR-009), tests
- [x] T013 [US3] Despachar `/api/bank-imports/{id}/review`, `/confirm` en `dispatch.rs`, con test
  `dispatch()` de extremo a extremo del flujo completo

## Phase 6: Polish
- [x] T014 `cargo test`/`clippy`/`fmt` limpios
- [x] T015 `dotnet test` — no regresión
- [x] T016 Validación en vivo con agente real (quickstart.md)

---

## Estado final (2026-08-25): T001–T016 completadas

- `cargo test`: 137/137 (25 nuevos), `clippy`/`fmt` limpios — incluye el flujo completo (parseo,
  duplicados, ingreso vs. gasto, reparto igualitario con remanente, FR-008/009) y un test de
  `dispatch()` de extremo a extremo (crear banco → crear cuenta → subir → revisar → confirmar →
  consultar saldo) con JSON camelCase real.
- Validación en vivo (agente real): 9/9 comprobaciones, incluida la re-subida del mismo CSV
  detectando el 100% de los registros como duplicados (FR-003) y el saldo calculado coincidiendo
  exactamente con saldo inicial + movimientos importados (FR-010).
- `dotnet test`: 640/640 en verde.
- Sin bugs nuevos — todo el flujo (el más complejo portado hasta ahora, 5 tablas nuevas + parseo +
  detección de duplicados + generación de tickets con reparto) funcionó a la primera tanto en
  tests unitarios como en la validación en vivo.
- Alcance reducido deliberadamente (ver spec.md Assumptions): parseo CSV con formato fijo en vez
  del motor `FileHelpers` dirigido por configuración aprendida por IA (`specs/007` FR-001,
  depende de `specs/015`, no portada aún).
