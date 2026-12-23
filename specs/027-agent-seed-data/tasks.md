# Tasks: Arranque y datos semilla del agente remoto

## Phase 1: US1 - Primer arranque (P1)
- [x] T001 [US1] Extender `storage::seed_admin_if_empty` con nombre/Telegram/permisos/ingreso
  (FR-001), test
- [x] T002 [US1] Crear `agent/src/storage/seed_data.rs`: `seed_members_if_empty`,
  `seed_categories_if_empty`, `seed_providers_if_empty`, `seed_locations_if_empty`,
  `seed_article_equivalences_if_empty` (FR-002), tests + test de idempotencia SC-002
- [x] T003 [US1] Llamar a `seed_data_if_empty` desde `main.rs` tras `seed_admin_if_empty`

## Phase 2: US2 - Enriquecimiento idempotente (P2)
- [x] T004 [US2] `seed_generic_articles` — crea si la tabla está vacía, enriquece campos faltantes
  si ya existen por nombre (FR-003, research.md R2), tests (creación, enriquecimiento parcial, sin
  cambios si ya completo)

## Phase 3: Polish
- [x] T005 `cargo test`/`clippy`/`fmt` limpios
- [x] T006 `dotnet test` — no regresión
- [x] T007 Validación en vivo: arrancar el agente real, confirmar por recuento de filas (quickstart.md)

---

## Estado final (2026-08-25): T001–T007 completadas

- `cargo test`: 161/161 (6 nuevos), `clippy`/`fmt` limpios — incluye la confirmación explícita del
  hallazgo de research.md R1 (miembros de ejemplo nunca se siembran tras el admin, mismo
  comportamiento que el sistema .NET).
- Validación en vivo con agente real, sin ruta RPC propia (esta capacidad es interna al arranque):
  verificada indirectamente a través de los endpoints ya portados (`/api/members`,
  `/api/categories`, `/api/providers`, `/api/locations`, `/api/genericarticles`,
  `/api/articleequivalences`) — 8/8 comprobaciones, **dos veces** (arranque inicial + reinicio real
  del proceso con la misma base de datos y una contraseña inicial distinta) para confirmar SC-002:
  mismos recuentos exactos y la contraseña original seguía siendo la válida tras el reinicio.
- `dotnet test`: 640/640 en verde.
- Sin bugs nuevos.
