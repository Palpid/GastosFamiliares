# Contrato: operaciones RPC de conciliación bancaria avanzada

Todas exigen sesión válida. Extiende (no sustituye) el contrato de `specs/024` y `specs/038`.

## Cuentas de tarjeta de crédito

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `POST /api/bankaccounts` / `PUT /api/bankaccounts/{id}` | gana `accountType?: "Checking" \| "CreditCard"` (default `"Checking"`) | `BankAccountResponse` (gana `accountType`) | igual que hoy |
| `GET /api/bankaccounts/{id}/credit-card-balance` | — | `CreditCardBalanceResponse` | `404`; `409` si la cuenta no es `CreditCard` |
| `POST /api/tickets/{ticketId}/payment-account` | `{ accountId: number }` | `TicketResponse` (gana `paymentAccountId`) | `404` |

## Liquidaciones de tarjeta (US1)

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/bankaccounts/{id}/settleable-items` | — | `SettleableItem[]` (compras no liquidadas, modo A y B mezclados) | `404`; `409` si no es `CreditCard` |
| `POST /api/credit-card-settlements` | `CreateSettlementRequest` | `SettlementResponse` | `404`; `409` si algún ítem ya está liquidado |
| `DELETE /api/credit-card-settlements/{id}` | — | vacío (deshace, ítems vuelven a disponibles) | `404` |

## Transferencias internas (US2)

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `POST /api/internal-transfers` | `{ outgoingRecordId: number, incomingRecordId: number }` | `InternalTransferResponse` | `404`; `409` si alguno ya es parte de otra transferencia |
| `DELETE /api/internal-transfers/{id}` | — | vacío | `404` |

## Conciliación N:M (US3, US4)

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `POST /api/reconciliation-groups` | `CreateGroupRequest` | `ReconciliationGroupResponse` | `404`; `409` si algún ítem ya pertenece a otro grupo/conciliación |
| `GET /api/reconciliation-groups/{id}` | — | `ReconciliationGroupResponse` | `404` |
| `DELETE /api/reconciliation-groups/{id}` | — | vacío (todos los ítems vuelven a disponibles) | `404` |
| `GET /api/bank-imports/records/{recordId}/group-candidates` | — | `GroupCandidateSuggestion[]` (US3/US4, incluye `matchReason`) | `404` |

## Vista de calidad (FR-016)

| Operación | Payload | Respuesta 200 |
|---|---|---|
| `GET /api/reconciliation-quality-overview` | `{ periodFrom?, periodTo? }` | `QualityOverviewResponse` (sin conciliar, parciales, posibles duplicados, liquidaciones con diferencias — cada lista por separado) |

## Formas

```text
CreditCardBalanceResponse:
  accountId: number
  pendingBalance: number         # R3 — suma de compras no liquidadas
  hasDetailedStatement: boolean  # true si existen bank_statement_records de este account_id (modo A)

SettleableItem:
  itemType: "BankStatementRecord" | "Ticket"
  itemId: number
  description: string | null
  date: string
  amount: number

CreateSettlementRequest:
  creditCardAccountId: number
  settlementRecordId: number             # movimiento de la cuenta corriente que es la liquidación
  items: { itemType: "BankStatementRecord" | "Ticket", itemId: number, amountApplied: number }[]

SettlementResponse:
  id: number
  creditCardAccountId: number
  settlementRecordId: number
  amount: number
  isPartial: boolean
  items: SettleableItem[]

InternalTransferResponse:
  id: number
  outgoingRecordId: number
  incomingRecordId: number

CreateGroupRequest:
  matchType: "Automatic" | "Manual"
  matchConfidence?: number
  matchReason?: string
  items: { itemType: "BankStatementRecord" | "Ticket", itemId: number, amountApplied: number }[]

ReconciliationGroupResponse:
  id: number
  matchType: "Automatic" | "Manual"
  matchConfidence: number | null
  matchReason: string | null
  status: "Proposed" | "Confirmed" | "Excluded"
  totalDifference: number        # FR-012 — 0 si cuadra exacto, no bloquea si no
  items: { itemType: "BankStatementRecord" | "Ticket", itemId: number, amountApplied: number }[]

GroupCandidateSuggestion:
  suggestedItems: SettleableItem[]  # candidatos ya explicados
  matchReason: string               # FR-015
  estimatedDifference: number

QualityOverviewResponse:
  unreconciled: SettleableItem[]
  partiallyReconciled: ReconciliationGroupResponse[]
  possibleDuplicates: { recordId: number, duplicateOfRecordId: number }[]
  settlementsWithDifferences: SettlementResponse[]
```

Nota: como en `specs/038`, ninguna operación de creación de grupo/liquidación se acepta sin que el
usuario la confirme explícitamente — `POST /api/reconciliation-groups` y `POST /api/credit-card-
settlements` son siempre una acción de usuario, nunca un efecto secundario de otra operación
(Clarifications Q2).
