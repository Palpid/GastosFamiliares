# Contrato: operaciones RPC de aportaciones y atribución del gasto

Todas exigen sesión válida.

## Cuentas familiares

| Operación | Payload | Respuesta 200 |
|---|---|---|
| `POST /api/bankaccounts` / `PUT /api/bankaccounts/{id}` | gana `isFamilyAccount?: boolean` (default `false`) | `BankAccountResponse` (gana `isFamilyAccount`) |

## Aportaciones (US2)

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/family-contributions/proposed` | — | `FamilyContributionResponse[]` (status `Proposed`, pendientes de confirmar) | — |
| `POST /api/family-contributions` | `CreateContributionRequest` | `FamilyContributionResponse` | `404` si `memberId` no existe |
| `POST /api/family-contributions/{id}/confirm` | — | `FamilyContributionResponse` (status → `Confirmed`) | `404`; `409` si ya estaba confirmada |
| `DELETE /api/family-contributions/{id}` | — | vacío (descarta una propuesta, o borra una registrada manualmente) | `404` |

## Atribución de línea de ticket (US3)

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `PUT /api/tickets/{id}/lines/{lineId}/attributions` | `{ attributions: { memberId: number, proportion?: number }[] }` (vacío = quitar atribución, vuelve al reparto general) | `TicketLineResponse` (gana `attributions`) | `404` |

## Informe de aportaciones (US1)

| Operación | Payload | Respuesta 200 |
|---|---|---|
| `POST /api/reports` (existente, `specs/026`) | `{ reportType: "FamilyContributions", fromDate?, toDate? }` | `ReportResponse` — tabla con `Miembro, Aportación, % Aportación, Participación en Ingresos, Gasto Atribuido, % Gasto Atribuido` por fila; **sin** columna de balance/saldo (FR-006) |

## Formas

```text
CreateContributionRequest:
  memberId: number
  amount: number                          # negativo para un reintegro manual
  contributionDate: string
  sourceType: "Transfer" | "DirectPayment" | "Reintegro"
  sourceRefType?: "InternalTransfer" | "Ticket"
  sourceRefId?: number

FamilyContributionResponse:
  id: number
  memberId: number
  amount: number
  contributionDate: string
  sourceType: "Transfer" | "DirectPayment" | "Reintegro"
  sourceRefType: "InternalTransfer" | "Ticket" | null
  sourceRefId: number | null
  status: "Proposed" | "Confirmed"
  createdAt: string
```

Nota: `POST /api/family-contributions` con `sourceType: "DirectPayment"` originado
automáticamente al confirmar un ticket pagado desde una cuenta personal (FR-008) se crea con
`status: "Proposed"` — el paso `/confirm` es siempre una acción explícita del usuario, nunca
implícita al confirmar el ticket.
