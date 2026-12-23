# Contrato: operaciones RPC de conciliación bancaria

Todas exigen sesión válida. Extiende el contrato de `specs/024-agent-bank-import`.

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/bank-imports/records/{recordId}/candidates` | — | `ReconciliationCandidates` (US2/US4, FR-004/FR-005/FR-015; ambas listas vacías si no hay candidatos razonables) | `404` si el movimiento no existe |
| `POST /api/bank-imports/records/{recordId}/reconcile` | `ReconcileRequest` | `ReconciliationResponse` | `404` si movimiento/ticket/gasto periódico no existen; `409` si el movimiento o el ticket ya tienen otra conciliación activa (FR-003), o si el gasto periódico ya no tiene esa ocurrencia pendiente (FR-014) |
| `DELETE /api/bank-reconciliations/{reconciliationId}` | — | vacío (FR-008: movimiento vuelve a `Pending`, ticket queda libre) | `404` |
| `GET /api/tickets/{ticketId}/reconciliation` | — | `ReconciliationResponse \| null` (FR-011) | `404` si el ticket no existe |

## Formas

```text
ReconciliationCandidates:
  tickets: TicketCandidate[]            # US2, FR-004/FR-005
  periodicExpenses: PeriodicExpenseCandidate[]   # US4, FR-015

TicketCandidate:
  ticketId: number
  description: string | null
  ticketDate: string
  total: number
  amountDiff: number       # |ticket.total - |record.amount||
  dateDiffDays: number      # |ticket.ticketDate - record.transactionDate| en días

PeriodicExpenseCandidate:
  periodicExpenseId: number
  name: string
  nextDate: string
  amount: number
  amountDiff: number
  dateDiffDays: number

ReconcileRequest:                       # exactamente uno de ticketId / periodicExpenseId
  ticketId?: number                     # US1/US3 — vincular a un ticket ya existente
  periodicExpenseId?: number            # US4 — generar+vincular la ocurrencia vigente (FR-013)
  matchType: "Automatic" | "Manual"     # "Automatic" solo si el candidato venía de /candidates y
                                         # el usuario aceptó la sugerencia sin buscar (FR-006)
  matchConfidence?: number              # solo junto con matchType = "Automatic"

ReconciliationResponse:
  id: number
  bankStatementRecordId: number
  ticketId: number                      # siempre presente — para periodicExpenseId, el ticket recién generado
  matchType: "Automatic" | "Manual"
  matchConfidence: number | null
  amountMismatchWarning: boolean      # FR-009 — true si la diferencia de importe > 10%, no bloquea
  createdAt: string
```

Nota: `POST .../reconcile` nunca devuelve `400`/bloquea por `amountMismatchWarning` — FR-009 es
un aviso, no una validación que rechace la petición (edge case de spec.md: "el sistema debe
permitirlo... pero mostrando una advertencia explícita antes de confirmar, no bloqueando la
acción"). El front-end es responsable de mostrar el aviso *antes* de que el usuario confirme;
el backend simplemente informa el hecho en la respuesta para que la UI pueda re-confirmar si
hiciera falta un segundo paso de confirmación explícita.

Nota 2: `TicketResponse` (contrato existente de `specs/017`/`specs/018`) gana el campo opcional
`bankStatementRecordId: number | null` — puramente aditivo, no cambia ningún campo existente.
