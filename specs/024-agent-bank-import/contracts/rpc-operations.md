# Contrato: operaciones RPC de importación bancaria

Todas exigen sesión válida.

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/banks` | — | `BankResponse[]` | — |
| `GET /api/banks/{id}` | — | `BankResponse` | `404` |
| `POST /api/banks` | `CreateBankRequest` | `BankResponse` | — |
| `PUT /api/banks/{id}` | `UpdateBankRequest` | `BankResponse` | `404` |
| `DELETE /api/banks/{id}` | — | vacío | `404` |
| `GET /api/bankaccounts` | `{ bankId? }` en el body | `BankAccountResponse[]` | — |
| `GET /api/bankaccounts/{id}` | — | `BankAccountResponse` | `404` |
| `POST /api/bankaccounts` | `CreateBankAccountRequest` | `BankAccountResponse` | — |
| `PUT /api/bankaccounts/{id}` | `UpdateBankAccountRequest` | `BankAccountResponse` | `404` |
| `PUT /api/bankaccounts/{id}/members` | `UpdateBankAccountMembersRequest` | `BankAccountResponse` | `404` |
| `DELETE /api/bankaccounts/{id}` | — | vacío | `404` |
| `GET /api/bankaccounts/{id}/balance` | — | `BankAccountBalanceResponse` | `404` |
| `GET /api/bank-imports` | — | `BankStatementImportResponse[]` | — |
| `POST /api/bank-imports/upload` | `{ bankId, bankAccountId, fileName, contentBase64, importedByMemberId? }` | `BankStatementImportResponse` | `404` si banco/cuenta no existen; `400` si el parseo falla (lote queda `Failed`, se devuelve igualmente con ese estado — no es un error de transporte) |
| `GET /api/bank-imports/{id}` | — | `BankStatementImportResponse` | `404` |
| `GET /api/bank-imports/{id}/records` | — | `BankStatementRecordResponse[]` | `404` |
| `GET /api/bank-imports/{id}/review` | — | `ImportReviewResponse` | `404` |
| `POST /api/bank-imports/{id}/confirm` | `ConfirmImportRequest` | `ConfirmImportResponse` | `404`; `409` si la cuenta no tiene miembros (FR-009) |
| `DELETE /api/bank-imports/{id}` | — | vacío | `404` |

Nota: `POST /api/bank-imports/upload` no propaga el fallo de parseo como error HTTP — el lote se
persiste en estado `Failed` y se devuelve `200` con ese estado, igual que el `ParseAsync` del
backend .NET (el fallo es un resultado de negocio válido, no una excepción de transporte).
