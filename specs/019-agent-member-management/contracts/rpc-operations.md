# Contrato: operaciones RPC de gestión de miembros

Extiende `specs/017-remote-local-agent/contracts/http-api-gateway.md` §1, mismo formato que
`specs/018-agent-ticket-lifecycle/contracts/rpc-operations.md`. Todas exigen sesión válida.

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/members` | — | `MemberResponse[]` | — |
| `GET /api/members/{id}` | — | `MemberResponse` | `404` |
| `POST /api/members` | `CreateMemberRequest` | `MemberResponse` | — |
| `PUT /api/members/{id}` | `UpdateMemberRequest` | `MemberResponse` | `404` |
| `PUT /api/members/{id}/password` | `SetPasswordRequest` | cuerpo vacío | `404`; `409` si el miembro no tiene `username` (FR-002) |
| `DELETE /api/members/{id}` | — | cuerpo vacío | `404` |

`MemberResponse`: `{ id, name, type, telegramId, isActive, permissions, monthlyIncome, username,
role }` — mismos nombres que `frontend/src/api/types.ts` (`MemberResponse`).
