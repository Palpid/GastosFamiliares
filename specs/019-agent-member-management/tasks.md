# Tasks: Gestión de miembros a través del agente remoto

## Phase 1: Setup

- [x] T001 Crear `agent/migrations/V4__members_full.sql` (columnas aditivas de `data-model.md`) y
  registrarla en `agent/src/storage/migrations.rs`

## Phase 2: Foundational

- [x] T002 Crear `agent/src/domain/members.rs` con los DTOs (`MemberResponse`,
  `CreateMemberRequest`, `UpdateMemberRequest`) con `#[serde(rename_all = "camelCase")]` en todos
  (lección de `specs/018`: el bug real fue justo olvidar esto en un struct)

## Phase 3: US1+US2 - Alta, edición y cambio de contraseña (P1)

- [x] T003 [US1] `domain::members::create` — con/sin credenciales (FR-001), test unitario de ambos casos
- [x] T004 [US1] `domain::members::get_detail`/`list` — 404 si no existe
- [x] T005 [US2] `domain::members::update` — 404 si no existe
- [x] T006 [US2] `domain::members::set_password` — 409 si no tiene `username` (FR-002), test unitario
- [x] T007 Despachar `GET/POST /api/members`, `GET/PUT /api/members/{id}`,
  `PUT /api/members/{id}/password` en `agent/src/rpc/dispatch.rs`, con un test `dispatch()` de
  extremo a extremo por operación de escritura (contrato camelCase)

## Phase 4: US3 - Listado y borrado (P2)

- [x] T008 [US3] `domain::members::delete` — 404 si no existe, test unitario
- [x] T009 [US3] Despachar `DELETE /api/members/{id}`

## Phase 5: Polish

- [x] T010 `cargo test`/`clippy`/`fmt` limpios
- [x] T011 `dotnet test` — confirmar no regresión
- [x] T012 Validación en vivo (`quickstart.md`) con agente real + script de canal cifrado

---

## Estado final (2026-08-25): T001–T012 completadas

- `cargo test`: 65/65 (13 nuevos), `clippy`/`fmt` limpios.
- Validación en vivo (`wrangler dev` + `gastos-agent.exe` real + script de canal cifrado): 16/16
  comprobaciones (alta con/sin credenciales, edición, cambio de contraseña con rechazo FR-002,
  listado, borrado, login con credenciales viejas/nuevas/borradas).
- `dotnet test`: 640/640 en verde (los 2 fallos de la ronda anterior no se repitieron — confirmado
  flaky/no relacionado con los ports al agente, ver `specs/018-agent-ticket-lifecycle/tasks.md` T023).
- Sin bugs nuevos encontrados en esta ronda (la lección de `specs/018` — `rename_all = "camelCase"`
  en todo DTO nuevo — se aplicó desde el primer intento).
- Frontend: no cableado en esta ronda (a diferencia de `tickets`, el usuario no pidió extender
  `members.*` de `client.ts` — queda pendiente de la generalización futura, igual que el resto de
  dominios).
