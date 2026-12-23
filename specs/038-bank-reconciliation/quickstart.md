# Quickstart: validar conciliación bancaria explícita

Prerrequisito: un import bancario ya subido y parseado (ver `specs/024-agent-bank-import/
quickstart.md`) con al menos un movimiento `Pending`, y un ticket ya existente de importe/fecha
compatibles.

## 1. Vincular un movimiento a un ticket existente (US1)

```text
POST /api/bank-imports/records/{recordId}/reconcile
{ "ticketId": <id del ticket existente>, "matchType": "Manual" }
```

Esperado: `200` con `ReconciliationResponse`; `bank_statement_records.status` del movimiento
pasa a `Reconciled`; `tickets.bank_statement_record_id` del ticket queda apuntando al
movimiento; no aparece ningún ticket nuevo en `GET /api/tickets`.

## 2. Rechazo por ticket ya conciliado (US1, Escenario 3 / FR-003)

Repetir el paso 1 con el mismo `ticketId` contra otro `recordId` → `409` con mensaje explícito.

## 3. Sugerencias automáticas (US2)

```text
GET /api/bank-imports/records/{recordId}/candidates
```

Esperado: si existe un ticket con importe exacto (±0,01) y fecha dentro de ±3 días, aparece en
la lista, ordenado antes que candidatos más lejanos en importe/fecha.

## 4. Confirmar una sugerencia como automática (US3)

```text
POST /api/bank-imports/records/{recordId}/reconcile
{ "ticketId": <id devuelto por /candidates>, "matchType": "Automatic", "matchConfidence": 0.95 }
```

Esperado: `GET /api/tickets/{ticketId}/reconciliation` devuelve `matchType: "Automatic"` y el
`matchConfidence` enviado.

## 5. Deshacer (FR-008)

```text
DELETE /api/bank-reconciliations/{reconciliationId}
```

Esperado: `GET /api/tickets/{ticketId}/reconciliation` vuelve a `null`; el movimiento vuelve a
`Pending` y puede conciliarse de nuevo (contra el mismo ticket u otro).

## 6. Vincular a un gasto periódico existente (US4)

Prerrequisito: un gasto periódico activo cuya `nextDate`/`amount` sean compatibles con un
movimiento sin conciliar.

```text
POST /api/bank-imports/records/{recordId}/reconcile
{ "periodicExpenseId": <id del gasto periódico>, "periodicExpenseNextDate": <nextDate actual del
  gasto periódico, tal cual lo devuelve GET /api/periodic-expenses/{id}>, "matchType": "Manual" }
```
`periodicExpenseNextDate` es obligatorio junto con `periodicExpenseId` (400 explícito si falta) —
validado en vivo 2026-09-25: sin él, `dispatch.rs` rechaza la petición antes de llegar al dominio
(FR-014, detecta si el `nextDate` ya cambió entre que el cliente lo vio y confirmó).

Esperado: `200` con `ReconciliationResponse` (con el `ticketId` del ticket recién creado);
`GET /api/periodic-expenses/{id}` muestra `nextDate` avanzada un periodo; repetir la misma
llamada con el mismo `periodicExpenseId` contra otro movimiento → `409` (FR-014, la ocurrencia ya
no está pendiente).

## 7. Flujo clásico sigue intacto (edge case de spec.md)

```text
POST /api/bank-imports/{importId}/confirm
{ "confirmedRecordIds": [<recordId>] }
```

Esperado: crea un ticket nuevo como hoy, y además `GET /api/tickets/{ticketId}/reconciliation`
para ese ticket nuevo devuelve `matchType: "Manual"` — equivalente en modelo a una conciliación
manual, sin ningún paso adicional por parte del usuario.
