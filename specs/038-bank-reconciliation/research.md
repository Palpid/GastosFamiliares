# Research: Conciliación bancaria explícita

## R1 — Modelo de datos: tabla nueva vs. reutilizar `tickets.bank_statement_record_id`

**Decision**: tabla `bank_reconciliations` nueva (`bank_statement_record_id` y `ticket_id`
ambas `UNIQUE`) como registro canónico, con `tickets.bank_statement_record_id` mantenido como
puntero denormalizado en la misma transacción.

**Rationale**: `tickets.bank_statement_record_id` (V9) ya resuelve el vínculo 1:1 físico, pero
no tiene sitio para `match_type`/`match_confidence` (FR-006, US3) sin romper su forma actual
(usada por `confirm_one` y por tests existentes de `bank_import.rs`). Una tabla nueva evita
tocar esa columna existente y dos `UNIQUE` bastan para FR-003 ("un ticket solo conciliado
contra un movimiento") sin lógica de aplicación adicional — SQLite rechaza el `INSERT`
duplicado con un error de restricción que se traduce a `DomainError::Conflict`.

**Alternatives considered**:
- *Añadir columnas `match_type`/`match_confidence` directamente a `bank_statement_records`*:
  más simple, pero pierde la relación explícita "qué candidato concreto se propuso" que pide
  FR-006 cuando el origen es automático, y no deja sitio natural para registrar
  `created_at`/histórico si en el futuro se permite re-conciliar. Descartada por ser menos
  extensible sin ganar nada en simplicidad real.
- *Solo la tabla nueva, sin mantener `tickets.bank_statement_record_id`*: rompería el contrato
  ya usado por `confirm_one`, sus tests, y previsiblemente el frontend — violaría el Principio
  VII (extender, no romper). Descartada.

## R2 — Flujo clásico (`confirm_one`) también genera una fila de conciliación

**Decision**: `confirm_one` (creación de ticket nuevo al confirmar un movimiento) inserta
también una fila en `bank_reconciliations` con `match_type = 'Manual'` y `match_confidence =
NULL`.

**Rationale**: el edge case de spec.md es explícito — "debe seguir siendo equivalente a una
conciliación manual — mismo modelo... solo una forma más de llegar al mismo estado final". Si
esa ruta no generase una fila, US3 ("distinguir origen para cualquier conciliación ya hecha")
quedaría rota para el flujo más habitual del sistema. Es manual porque no hubo ninguna
sugerencia de candidato que aceptar — se creó un ticket ad-hoc.

**Alternatives considered**: dejar el flujo clásico sin fila de conciliación y tratarlo como un
caso especial en la UI ("si no hay fila, es que fue clásico"). Descartada — introduce un estado
implícito que contradice "mismo modelo" del edge case, y complica la consulta de FR-011.

## R3 — Umbral de aviso de importe no coincidente (FR-009)

**Decision**: `|ticket.total - |record.amount|| / |record.amount| > 0.10` → aviso no
bloqueante. Ya resuelto en `/speckit-clarify` (Session 2026-08-30, primera pregunta).

**Rationale**: umbral relativo sobre el importe del movimiento, tal como se clarificó — evita
que un movimiento pequeño (p. ej. 2 €) dispare el aviso por una diferencia absoluta trivial, y
que uno grande (p. ej. 800 €) lo evite por una diferencia absoluta grande pero proporcionalmente
pequeña.

## R4 — Ventana y tolerancia de sugerencias automáticas (FR-004)

**Decision**: candidatos = tickets sin conciliación activa, con `ABS(ticket.total -
ABS(record.amount)) < 0.01` (tolerancia de redondeo de céntimos) y `ABS(JULIANDAY(ticket.
ticket_date) - JULIANDAY(record.transaction_date)) <= 3` (ventana ±3 días), ordenados por
cercanía de importe y luego de fecha (FR-005).

**Rationale**: valores fijados como Assumptions en spec.md — "ajustables si en el uso real
resultan demasiado estrictos o laxos", pero son el punto de partida razonable documentado.
`JULIANDAY` es función nativa de SQLite, sin dependencia nueva.

## R6 — Vincular a gasto periódico: extraer helper de `generate_one` (FR-012/FR-013)

**Decision**: extraer de `generate_one` (`periodic_expenses.rs`, hoy privada y fija a
`expense.next_date`/`expense.amount`/`entry_method = 'Manual'`) un helper compartido que reciba
fecha, importe, `entry_method` y `bank_statement_record_id` opcional como parámetros, y copie los
splits del gasto periódico igual que hoy. `generate_one` (generación diaria, FR-002/FR-003 de
`specs/023`) lo llama con los valores propios del gasto periódico y `entry_method = 'Manual'`,
sin `bank_statement_record_id`; el vínculo manual nuevo (US4) lo llama con la fecha/importe del
movimiento bancario, `entry_method = 'BankStatement'` (mismo valor que usa `confirm_one` de
`bank_import.rs` para tickets nacidos de un movimiento) y el `bank_statement_record_id` del
movimiento. Ambas rutas siguen llamando a `advance_next_date` después de crear el ticket.

**Rationale**: evita duplicar la lógica de copiar `expense_splits`/`contribution_splits` (dos
implementaciones divergiendo con el tiempo sería justo el tipo de deuda que el Principio VII
busca evitar) sin tocar el comportamiento observable de la generación diaria existente — mismos
tests de `specs/023` siguen pasando sin cambios.

**Alternatives considered**: duplicar la lógica de creación de ticket+splits directamente en
`bank_reconciliation.rs`. Descartada por duplicación innecesaria de una lógica ya probada.

## R7 — Rechazo cuando la ocurrencia ya tiene ticket (FR-014)

**Decision**: antes de generar el ticket para el vínculo manual, comprobar
`periodic_expenses.next_date` sigue siendo `<=` a la fecha que se usaría (no ha sido avanzada ya
por la generación diaria entre que el usuario abrió la revisión y confirmó) — si `generate_due_
expenses` ya generó el ticket de esa ocurrencia en el ínterin, `next_date` ya se avanzó y la
operación se rechaza con `DomainError::Conflict` y el mensaje de FR-014.

**Rationale**: no hace falta ninguna entidad de "ocurrencia" nueva (spec.md, Key Entities) —
`next_date` ya es, en todo momento, un identificador implícito de cuál es la ocurrencia vigente;
si cambió, es que ya se generó un ticket para ella por otra vía.

## R8 — Búsqueda manual sin restricción por cuenta bancaria (FR-002)

**Decision**: la búsqueda/candidatos consultan `tickets` sin ningún filtro por
`bank_account_members` — toda la familia, exactamente como clarificó la segunda pregunta de
`/speckit-clarify`.

**Rationale**: ya resuelto en clarify — consistente con que el resto del sistema no tiene
restricciones de visibilidad entre miembros.
