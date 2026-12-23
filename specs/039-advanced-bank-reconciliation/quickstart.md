# Quickstart: validar conciliación bancaria avanzada

Prerrequisito: agente con `specs/024`/`specs/038` ya funcionando, una cuenta corriente y al menos
un ticket/movimiento de ejemplo.

## 1. Tarjeta de crédito — compra y liquidación (US1)

```text
PUT /api/bankaccounts/{id}   { "accountType": "CreditCard", ... }
POST /api/tickets/{ticketId}/payment-account   { "accountId": <id tarjeta> }
GET /api/bankaccounts/{id}/credit-card-balance
```
Esperado: `pendingBalance` incluye el importe del ticket.

```text
POST /api/credit-card-settlements
{ "creditCardAccountId": <id>, "settlementRecordId": <movimiento de liquidación en la cuenta corriente>,
  "items": [{ "itemType": "Ticket", "itemId": <ticketId>, "amountApplied": <importe> }] }
GET /api/bankaccounts/{id}/credit-card-balance
```
Esperado: `pendingBalance` baja en el importe liquidado; el informe de gasto del mes no muestra un
segundo gasto por el cargo de la liquidación.

## 2. Liquidación parcial

Repetir el paso 1 con una liquidación que no cubra todos los ítems pendientes → `isPartial: true`
en la respuesta y `pendingBalance` refleja lo que queda sin liquidar.

## 3. Transferencia interna (US2)

```text
POST /api/internal-transfers
{ "outgoingRecordId": <movimiento de salida>, "incomingRecordId": <movimiento de entrada> }
```
Esperado: ninguno de los dos movimientos aparece en `GET` de ingresos/gastos totales, pero ambos
siguen visibles en `GET /api/bank-imports/{id}/records`.

## 4. Conciliación N:M (US3)

```text
POST /api/reconciliation-groups
{ "matchType": "Manual",
  "items": [
    { "itemType": "BankStatementRecord", "itemId": <movimiento>, "amountApplied": <total> },
    { "itemType": "Ticket", "itemId": <ticketA>, "amountApplied": <parte A> },
    { "itemType": "Ticket", "itemId": <ticketB>, "amountApplied": <parte B> }
  ] }
```
Esperado: `200` con `totalDifference` (0 si cuadra exacto); repetir intentando reutilizar
`ticketA` en otro grupo → `409`.

## 5. Explicabilidad y vista de calidad (US4)

```text
GET /api/bank-imports/records/{recordId}/group-candidates
GET /api/reconciliation-quality-overview
```
Esperado: cada candidato trae `matchReason`; la vista de calidad separa sin-conciliar, parciales,
posibles duplicados y liquidaciones con diferencia en listas distintas.

## 6. Deshacer no destruye datos (FR-020)

```text
DELETE /api/reconciliation-groups/{id}
GET /api/bank-imports/{importId}/records
```
Esperado: el movimiento y los tickets implicados siguen existiendo, solo se rompe el vínculo.
