# Quickstart: validar aportaciones y atribución del gasto

Prerrequisito: al menos dos miembros activos, una cuenta bancaria, y (opcionalmente) `specs/039`
ya funcionando para transferencias internas.

## 1. Marcar una cuenta como familiar

```text
PUT /api/bankaccounts/{id}   { "isFamilyAccount": true }
```
Esperado: `isFamilyAccount: true` en la respuesta.

## 2. Registrar una transferencia como aportación (US2)

```text
POST /api/family-contributions
{ "memberId": <id>, "amount": 500, "contributionDate": "2026-08-01",
  "sourceType": "Transfer", "sourceRefType": "InternalTransfer", "sourceRefId": <id> }
```
Esperado: `status: "Confirmed"` directamente (una transferencia registrada explícitamente no pasa
por `Proposed`).

## 3. Pago directo desde cuenta personal — propuesta y confirmación

Confirma un ticket de gasto pagado desde una cuenta personal (no familiar) de un miembro.
Esperado:
```text
GET /api/family-contributions/proposed
```
devuelve una fila nueva `status: "Proposed"`, `sourceType: "DirectPayment"`. Confírmala:
```text
POST /api/family-contributions/{id}/confirm
```
Esperado: `status: "Confirmed"`; solo entonces aparece en el informe del paso 6.

## 4. Ingreso personal no transferido no cuenta como aportación (FR-010)

Registra un ingreso (nómina) de un miembro sin transferirlo ni gastarlo. Esperado: el informe del
paso 6 muestra su "Participación en Ingresos" pero "Aportación" en cero para ese ingreso.

## 5. Atribuir una línea de ticket a un miembro (US3)

```text
PUT /api/tickets/{id}/lines/{lineId}/attributions
{ "attributions": [{ "memberId": <id> }] }
```
Esperado: el gasto atribuido de ese miembro en el informe del paso 6 incluye el importe completo
de esa línea; el resto de líneas del ticket sigue repartiéndose según el reparto general.

## 6. Informe de aportaciones (US1)

```text
POST /api/reports   { "reportType": "FamilyContributions" }
```
Esperado: tabla con Aportación, % Aportación, Participación en Ingresos, Gasto Atribuido, %
Gasto Atribuido por miembro — **ninguna columna de saldo o compensación** (FR-006).

## 7. Reintegro (FR-018)

```text
POST /api/family-contributions
{ "memberId": <id>, "amount": -100, "contributionDate": "2026-09-01", "sourceType": "Reintegro" }
```
Esperado: el informe de agosto (paso 6, fechas de agosto) no cambia; el informe de septiembre
muestra la aportación de ese miembro reducida en 100.
