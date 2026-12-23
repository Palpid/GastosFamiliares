# Research: Entidad familiar — aportaciones y atribución del gasto

## R1 — Tabla nueva `family_contributions`, no reutilizar `contribution_splits`

**Decision**: la "aportación" de esta spec vive en una tabla nueva, independiente de
`contribution_splits` (existente desde `specs/002`/históricos).

**Rationale**: `contribution_splits` ya tiene un significado propio y distinto — quién "paga" el
reparto de un ticket concreto (para gastos, hoy siempre idéntico a `expense_splits`; para
ingresos, el receptor al 100%). Es un concepto por-ticket. La aportación de esta spec es un
concepto económico más amplio, que puede no tener ningún ticket asociado en absoluto (una
transferencia pura a la cuenta familiar) y que además necesita registrar su origen
(transferencia/pago directo/reintegro) y un estado de confirmación (FR-008) que
`contribution_splits` no modela. Reutilizar la tabla existente forzaría un significado doble sobre
las mismas columnas — justo el tipo de ambigüedad que el modelo conceptual de
`specs/039`/la entrada maestra (sección 6) pide evitar.

**Alternatives considered**: añadir columnas nuevas a `contribution_splits` (`source_type`,
`status`). Descartada — rompería la semántica actual de esa tabla para todo el código existente
que ya la usa (`bank_import.rs::confirm_one`), y mezclaría dos conceptos con reglas de negocio
distintas en una sola tabla.

## R2 — El informe `AportacionVsGasto` existente ya calcula algo parecido a un saldo — no se toca

**Decision**: `domain::reports::aportacion_vs_gasto` (existente) se deja exactamente como está.
El informe nuevo de esta spec (US1) es un tipo de informe distinto, sin campo "Balance".

**Rationale**: el informe actual ya expone una columna `Balance = Aportación − Gasto` por
miembro — para tickets de gasto con reparto igualitario (el caso normal, donde
`contribution_splits` y `expense_splits` reciben las mismas filas en `confirm_one`), ese balance
es casi siempre ≈0 y no aporta información real; para ingresos, si acaba mostrando un balance
distinto de cero por miembro, es exactamente el tipo de "saldo pendiente entre miembros" que
FR-006 de esta spec prohíbe explícitamente para el informe nuevo. Como el informe legacy ya
existía antes de esta spec y nadie ha pedido cambiarlo, se deja — pero el informe nuevo no
hereda ese campo.

## R3 — Cuenta familiar: atributo explícito de la cuenta (Clarifications Q1)

**Decision**: `bank_accounts.is_family_account` — booleano explícito, no inferido de
`bank_account_members` (qué miembros comparten la cuenta, ya existente desde `specs/024`).

**Rationale**: ya resuelto en Clarifications — una cuenta puede estar compartida por todos los
miembros sin ser conceptualmente "la cuenta familiar" (p. ej. una cuenta de ahorro conjunta para
otro fin), así que inferirlo de la lista de miembros sería incorrecto en el caso general.

## R4 — Pago directo desde cuenta personal: propuesta automática con confirmación (Clarifications Q2)

**Decision**: cuando se confirma un gasto (ticket) pagado desde una cuenta que NO es la cuenta
familiar pero SÍ es una cuenta personal de un miembro (`bank_account_members` con un único
miembro), el sistema inserta una fila en `family_contributions` con `status = 'Proposed'`. Un
paso de confirmación explícito del usuario la pasa a `'Confirmed'` — solo las confirmadas cuentan
en el informe (FR-002).

**Rationale**: ya resuelto en Clarifications — reduce fricción respecto a un formulario manual
puro, pero mantiene la regla ya establecida en `specs/038`/`specs/039` de "nunca aceptar nada
automáticamente sin confirmación explícita".

## R5 — Reintegro como aportación negativa nueva, nunca reescritura histórica (Clarifications Q3)

**Decision**: un reintegro se registra como una fila nueva en `family_contributions` con
`amount` negativo, `source_type = 'Reintegro'`, fechada en el periodo real de la devolución — sin
tocar ninguna fila anterior.

**Rationale**: ya resuelto en Clarifications — coherente con el principio de trazabilidad ya
aplicado en `specs/039` (nunca reescribir en silencio un importe ya registrado); el histórico de
un periodo ya consultado no debe cambiar retroactivamente solo porque ocurra algo después.

## R6 — Atribución de línea: redistribuir el reparto general sobre el subtotal no atribuido

**Decision**: cuando un ticket tiene alguna línea con atribución individual
(`ticket_line_attributions`), el reparto porcentual de `expense_splits` deja de aplicarse sobre el
`total` completo del ticket y pasa a aplicarse solo sobre `total − suma(líneas atribuidas)`.

**Rationale**: es la única forma de que FR-015 ("la suma de las atribuciones cubre el 100% del
importe familiar del ticket") se cumpla sin contar dos veces una línea ya atribuida — si el
reparto general siguiera aplicándose sobre el total completo, una línea atribuida a un miembro
concreto se sumaría tanto por su atribución explícita como (proporcionalmente) por el reparto
general del resto del ticket.

**Alternatives considered**: exigir que el usuario reduzca manualmente los porcentajes de
`expense_splits` cada vez que atribuye una línea. Descartada — mucho más trabajo manual y
propenso a error (los porcentajes tendrían que recalcularse a mano cada vez), contradice FR-014
("las líneas sin atribución individual DEBEN seguir usando el reparto... sin requerir que el
usuario las atribuya una a una").
