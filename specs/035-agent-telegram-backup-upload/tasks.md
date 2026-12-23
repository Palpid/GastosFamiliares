---

description: "Task list template for feature implementation"
---

# Tasks: Subida automática de la copia de seguridad diaria a Telegram

**Input**: Design documents from `/specs/035-agent-telegram-backup-upload/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md (todos
presentes)

**Tests**: no solicitados explícitamente en la spec; `cargo test` cubre los caminos sin red real
(sin canal/token configurado, canal inválido) — la subida real a Telegram se valida a mano vía
`quickstart.md`, igual que el resto de `specs/032` que depende de la Bot API real.

**Organization**: una sola historia de usuario (P1) — sin historias adicionales en `spec.md`.

## Format: `[ID] [P?] [Story] Description`

## Path Conventions

Todo dentro de `agent/` — ver `plan.md` § Project Structure.

---

## Phase 1: Setup

- [X] T001 Activada la feature `multipart` de `reqwest` en `agent/Cargo.toml`.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: el método de bajo nivel para subir un fichero a Telegram, sin el cual la historia de
usuario no es alcanzable.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T002 Añadido `TelegramApi::send_document` en `agent/src/telegram/api.rs` —
  `multipart/form-data` a `sendDocument`, mismo criterio de errores que el resto de `TelegramApi`.

**Checkpoint**: en este punto, el agente puede subir un fichero arbitrario a un chat de Telegram —
la historia de usuario puede conectar esto a la copia de seguridad.

---

## Phase 3: User Story 1 - La copia diaria llega también a Telegram sin intervención (Priority: P1) 🎯 MVP

**Goal**: tras crear con éxito cualquier copia de seguridad (automática o manual), si hay canal y
token configurados, el fichero se sube solo — sin afectar nunca al resultado de la copia local.

**Independent Test**: con `Backup:TelegramChannelId`/`Telegram:BotToken` configurados y el bot con
permiso de escritura, disparar una copia manual y comprobar que el fichero aparece en el canal en
menos de 1 minuto (quickstart.md, Validación 1).

### Implementation for User Story 1

- [X] T003 [US1] Implementado — con un cambio de diseño real respecto al plan: en vez de una sola
  función `try_upload_to_telegram(conn, ...)` async, se dividió en `resolve_telegram_upload_target`
  (síncrona: `Backup:TelegramChannelId`/`Telegram:BotToken`, con los mismos 3 caminos "se omite" de
  FR-002/003) y `upload_backup_to_telegram` (async, sin `&Connection` en su firma) — ver T004 para
  el porqué (bug real de compilación, no una preferencia estética).
- [X] T004 [US1] **Cambio real respecto al plan** (research.md, Decisión 2 revisada): `create_backup`
  NO pasa a `async fn` — se queda síncrona a propósito. Un `&Connection` como parámetro de una
  `async fn` contamina como `!Send` el estado inicial de su propio generador con independencia de
  si se usa tras el `.await`, lo que rompía `tokio::spawn` en `main.rs` (`run_daily_loop`) al
  compilar de verdad — error real encontrado en esta misma implementación, no anticipado en el
  plan. En su lugar, cada llamador resuelve el destino de subida de forma síncrona (con
  `&Connection`, sin cruzar ningún `await`) y luego llama a la subida asíncrona por separado, ya
  sin `&Connection`.
- [X] T005 [US1] `run_daily_loop` y `rpc::dispatch::handle_backup_route` (Trigger) actualizados con
  el patrón resuelto en T004: `create_backup` (síncrona) → `resolve_telegram_upload_target`
  (síncrona) → `upload_backup_to_telegram(...).await` (sin `&Connection`). El test existente de
  `create_backup` se queda `#[test]` (síncrono, sin cambios) — ya no hacía falta `#[tokio::test]`.
- [X] T006 [US1] 5 tests unitarios nuevos, sin red real: sin canal (omite), canal no numérico
  (omite), canal válido sin token (omite), canal+token válidos (devuelve el destino), y
  `create_backup` completo sin ningún ajuste de Telegram configurado (sigue creando la copia,
  FR-004).
- [~] T007 [US1] Validaciones 1-4 de `quickstart.md` — **NO verificadas con una llamada de red
  real** en esta sesión (sin credenciales de un bot/canal de Telegram real disponibles aquí, a
  diferencia de T006/T011 de specs/036, donde sí había CLIs instaladas). Verificado en su lugar:
  los 3 caminos "se omite" (Validaciones 3 y 4, T006, sin red) y que un fallo de subida nunca
  afecta a la copia local (T006, `create_backup_sin_telegram_configurado_sigue_creando_la_copia`).
  Queda pendiente que el usuario repita `quickstart.md` con su propio bot/canal para confirmar el
  camino feliz real (Validación 1) y el fallo de permiso con red real (Validación 2).

**Checkpoint**: en este punto, la copia de seguridad se sube sola a Telegram cuando está
configurado — la historia es funcional y verificable de forma independiente. Es el MVP (única
historia) de esta spec.

---

## Phase 4: Polish & Cross-Cutting Concerns

- [X] T008 [P] `cargo test` (231/231), `cargo clippy --all-targets -- -D warnings` (limpio) y
  `cargo fmt --check` (limpio) en `agent/`.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: sin dependencias — puede empezar de inmediato.
- **Foundational (Phase 2)**: depende de Setup (T001, la feature `multipart`) — bloquea la
  historia de usuario.
- **US1 (Phase 3)**: depende de Foundational completo.
- **Polish (Phase 4)**: depende de que la historia esté implementada.

### Parallel Opportunities

- Ninguna significativa — spec pequeña, con una sola historia y dependencias secuenciales claras
  (T002 → T003 → T004 → T005/T006 → T007).

---

## Implementation Strategy

### MVP First (única historia)

1. Phase 1 (Setup) + Phase 2 (Foundational) → `send_document` disponible.
2. Phase 3 (US1) → la copia de seguridad se sube sola. Resuelve el motivo original de esta spec.
