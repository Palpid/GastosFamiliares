# Research: Conciliación bancaria avanzada

## R1 — No tocar `bank_reconciliations` de `specs/038`; generalizar en tablas nuevas

**Decision**: `bank_reconciliations` (1:1, `bank_statement_record_id`/`ticket_id` ambas `UNIQUE`
NOT NULL) se deja exactamente como está. La conciliación N:M vive en `reconciliation_groups` +
`reconciliation_group_items`, tablas nuevas e independientes.

**Rationale**: cambiar `bank_statement_record_id`/`ticket_id` de `NOT NULL` a nullable para
soportar grupos requeriría reconstruir la tabla en SQLite (no hay `ALTER COLUMN`) — mecánicamente
ya no sería "aditivo" en el sentido que exige el Principio II/VII, y el propio `spec.md` de esta
ronda ya asume esto en Assumptions ("extiende... en vez de sustituirlo"). Con dos tablas
separadas, todo lo que 038 ya construyó (código, tests, datos) sigue intacto sin excepción.

**Alternatives considered**: migrar `bank_reconciliations` a un esquema de grupo desde el
principio (una sola tabla para todo). Descartada por el coste de reconstrucción de tabla y por
romper el contrato que 038 acaba de fijar.

## R2 — Modo A/B de liquidación de tarjeta (Clarifications Q1) vía dos tipos de ítem, no dos flujos

**Decision**: `credit_card_settlement_items.item_type` acepta `'BankStatementRecord'` (modo A:
existe extracto de tarjeta detallado, cada compra es un registro importado) o `'Ticket'` (modo B:
solo hay cargo agregado — el ticket se marca con `payment_account_id` y se liquida directamente
sin haber pasado nunca por un registro bancario importado).

**Rationale**: la Clarification Q1 resolvió que ambos modos coexisten, no es una elección global
por familia — algunas tarjetas tendrán extracto detallado y otras no, incluso dentro de la misma
familia. Un único campo `item_type` polimórfico evita duplicar la lógica de liquidación en dos
dominios distintos.

## R3 — Saldo pendiente de tarjeta: cálculo en lectura, no columna acumulada

**Decision**: igual que `get_balance` de cuentas corrientes (`specs/024` R-implícito), el saldo
pendiente de una tarjeta se calcula sumando en el momento de la consulta, no se persiste como
contador. Fórmula: suma de compras (tickets con `payment_account_id` = la cuenta, o registros de
extracto de tarjeta con `bank_account_id` = la cuenta) cuyo `id` no aparece en ningún
`credit_card_settlement_items` activo, menos nada (las liquidaciones no se restan directamente,
excluyen sumandos en vez de restar un acumulado).

**Rationale**: evita el problema clásico de saldos acumulados desincronizados por un bug de
actualización — la misma razón por la que `get_balance` ya calcula en lugar de acumular. Una
liquidación parcial (FR-005) simplemente dejar algunas compras sin excluir de la suma.

## R4 — Transferencias internas: par de movimientos marcado, no un tercer registro

**Decision**: `internal_transfers` solo guarda el par `(outgoing_record_id, incoming_record_id)`,
ambos `UNIQUE` (un movimiento es como mucho una pata de una única transferencia). No se crea un
"movimiento de transferencia" nuevo — los dos movimientos ya importados (uno en cada cuenta)
siguen siendo los registros reales.

**Rationale**: FR-008 exige que ambos sigan siendo consultables en su cuenta — germinar un tercer
registro obligaría a decidir cuál de los tres es "el real" para efectos de histórico. Marcar el
par existente es más simple y no crea una fuente de verdad redundante.

## R5 — Discrepancia por importe cambiante (Clarifications Q3): campo de estado, no recálculo

**Decision**: cuando `lifecycle_status` de un `bank_statement_record` pasa a `'Superseded'` y su
sustituto tiene un importe distinto, y el registro original ya formaba parte de una
`reconciliation_groups`/`bank_reconciliations`/`credit_card_settlement_items` confirmada, el
grupo/liquidación se marca con una discrepancia pendiente (reutilizando el mismo campo
`total_difference` de FR-012 en vez de introducir un estado nuevo) — nunca se reescribe el
`amount_applied` ya guardado.

**Rationale**: la Clarification Q3 fue explícita — "nunca se ajusta en silencio un importe ya
conciliado". Reutilizar `total_difference` (ya necesario para propinas/comisiones de FR-012)
evita una tabla o un estado nuevo solo para este caso — la discrepancia por importe cambiante y
la discrepancia por propina/redondeo son, de cara al usuario, la misma cosa: "esto no cuadra
exactamente, revísalo".

## R6 — Explicabilidad (FR-015): texto generado en el momento de la sugerencia, persistido

**Decision**: `match_reason` es un texto corto generado por la misma consulta que produce la
sugerencia automática (p. ej. `"mismo importe; fecha a 1 día"`), guardado en
`reconciliation_groups.match_reason` en el momento de crear el grupo — no se recalcula después.

**Rationale**: coherente con `specs/038` R1 (sin conciliación automática silenciosa) — el motivo
que el usuario vio y aceptó debe quedar fijado, no recalculado con datos que podrían haber
cambiado después.
