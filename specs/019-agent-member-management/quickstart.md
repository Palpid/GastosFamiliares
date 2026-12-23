# Quickstart: validar la gestión de miembros a través del agente remoto

Mismo entorno que `specs/018-agent-ticket-lifecycle/quickstart.md`.

1. Crear un miembro sin `username`/`password` → `200`, sin credenciales.
2. Crear un miembro con `username`+`password` → `200`; login con esas credenciales → `200`.
3. Editar el miembro del paso 1 (nombre, ingreso mensual) → cambios persisten en `GET /api/members/{id}`.
4. `PUT /api/members/{id}/password` sobre el miembro del paso 1 (sin `username`) → `409` (FR-002).
5. `PUT /api/members/{id}/password` sobre el miembro del paso 2 → `200`; login con la contraseña
   nueva → `200`, con la antigua → `401`.
6. `GET /api/members` → incluye ambos miembros creados.
7. `DELETE /api/members/{id}` sobre el miembro del paso 2 → `200`; login con sus credenciales tras
   el borrado → `401`.
8. `dotnet test` sigue en verde (no regresión, FR-006).
