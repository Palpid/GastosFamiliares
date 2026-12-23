# Implementation Plan: Ciclo de vida completo de tickets a través del agente remoto

**Branch**: `018-agent-ticket-lifecycle` | **Date**: 2026-08-25 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/018-agent-ticket-lifecycle/spec.md`

## Summary

Portar al agente Rust (`agent/`) el ciclo de vida completo de tickets ya CONFIRMED en
`specs/002-ticket-review-lifecycle` + `specs/003-expense-splits` (revisión completa, gasto manual,
transición de estado, borrado en cascada, navegación, normalización de línea), extendiendo el
patrón ya demostrado en la Fase 6 de `specs/017-remote-local-agent` (puerto de dominio +
despacho RPC genérico + validación de sesión sin excepciones) en vez de crear uno nuevo. Sin
cambios en el backend .NET ni en el frontend React — el frontend ya llama exactamente a estas rutas
(`frontend/src/api/client.ts`, objeto `tickets`) y las servirá indistintamente el backend .NET
(self-hosted) o el agente Rust (remoto) según el canal por el que se acceda.

## Technical Context

**Language/Version**: Rust (edición y toolchain ya fijadas en `agent/Cargo.toml`, sin cambios)

**Primary Dependencies**: las ya presentes en `agent/` (`rusqlite` bundled, `serde`/`serde_json`,
`base64`) — ninguna dependencia nueva

**Storage**: SQLite local del agente (`agent/src/storage/migrations.rs`), migración aditiva nueva
(`V3__tickets_full.sql`) que añade `ticket_lines`, `expense_splits`, `contribution_splits`,
`generic_articles`, `article_equivalences`, `members` (subconjunto mínimo: id/nombre, sin
password/rol todavía — la autenticación ya la resuelve `agent/src/auth/login.rs` sobre su propia
fuente), y añade a `tickets` las columnas que faltan frente al esquema `V2__tickets_minimal.sql`
(estado de validación/procesamiento, proveedor, local, método de entrada, imagen, etc.)

**Testing**: `cargo test` (unit, mismo patrón que `agent/src/domain/tickets.rs` ya tiene)

**Target Platform**: igual que `specs/017-remote-local-agent` (Windows/Linux/macOS, mismo binario)

**Project Type**: extensión de un proyecto ya existente (agente Rust + Worker Cloudflare +
frontend React ya construidos en `specs/017-remote-local-agent`) — no es un proyecto nuevo

**Performance Goals**: sin objetivo nuevo — hereda los de `specs/017-remote-local-agent` (latencia
de operación de negocio dominada por el RTT WebSocket, no por SQLite local)

**Constraints**: el frontend NO cambia (Principio VII); las rutas HTTP lógicas (`operation` en el
despacho RPC) deben coincidir carácter a carácter con lo que ya emite
`frontend/src/api/client.ts` vía `secureChannel.ts`, incluidas las que llevan un id de ticket
variable en la ruta (p. ej. `PUT /api/tickets/42/review`) — el despacho actual
(`agent/src/rpc/dispatch.rs`) solo hace *match* exacto de operaciones sin parámetros; esta feature
lo extiende para parsear el id de la ruta, sin romper las dos operaciones ya existentes
(`POST /api/auth/login`, `GET /api/tickets`)

**Scale/Scope**: una capacidad de negocio completa (la 2ª de las 16 de FR-023, tras `tickets`
mínimo de la Fase 6) — 11 FRs, 8 operaciones RPC nuevas (`GET /api/tickets/ids`,
`GET /api/tickets/{id}`, `POST /api/tickets` [gasto manual], `PUT /api/tickets/{id}/review`,
`DELETE /api/tickets/{id}`, `PATCH /api/tickets/{id}/status`, `GET /api/tickets/{id}/image`,
`POST /api/tickets/normalize`)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **Principio V (proceso único, self-contained)**: esta feature vive enteramente dentro del agente
  Rust — mismo binario único ya excepcionado explícitamente por la constitución para
  `specs/017-remote-local-agent`. No añade ninguna dependencia de infraestructura externa nueva más
  allá del relay Cloudflare ya aprobado. **Cumple, sin necesitar excepción adicional.**
- **Principio II (migraciones aditivas)**: `V3__tickets_full.sql` sigue el patrón de
  `agent/src/storage/migrations.rs` (ficheros SQL versionados, changelog) y es puramente aditiva
  (`CREATE TABLE IF NOT EXISTS`, `ALTER TABLE ... ADD COLUMN` — nunca `DROP`/`DELETE`), coherente
  con el espíritu del Principio II aunque ese principio en su letra literal describe Dapper/Evolve
  del backend .NET (que sigue rigiendo sin cambios; esta feature no lo toca). **Cumple por
  analogía deliberada, no por aplicación literal** — el agente Rust aún no tiene sus propios
  principios de constitución (pendiente de la enmienda futura anotada en
  "Transición arquitectónica en curso").
- **Principio VII (extender contratos, no romperlos)**: no se modifica ninguna ruta HTTP ni forma
  de DTO del backend .NET; las operaciones RPC del agente replican carácter a carácter las rutas ya
  consumidas por `frontend/src/api/client.ts`. El canal self-hosted no se toca. **Cumple.**
- **Principio VI (config en BD)**: no aplica — esta feature no introduce configuración operativa
  nueva.
- **Principios I, III, IV**: rigen el código .NET, que esta feature no modifica. No aplican al
  código Rust nuevo (ver nota de la constitución sobre enmienda futura pendiente para el agente).

**Resultado**: sin violaciones. No se requiere entrada en "Complexity Tracking".

## Project Structure

### Documentation (this feature)

```text
specs/018-agent-ticket-lifecycle/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md         # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output
└── tasks.md             # Phase 2 output (speckit-tasks)
```

### Source Code (repository root)

```text
agent/
├── migrations/
│   └── V3__tickets_full.sql          # nueva — líneas, repartos, artículos, equivalencias, columnas de ticket que faltan
├── src/
│   ├── domain/
│   │   ├── tickets.rs                 # se extiende: de "solo list()" a las 8 operaciones del ciclo de vida completo
│   │   └── mod.rs                     # sin cambios de forma, solo doc actualizada (ya no queda "solo tickets mínimo")
│   ├── rpc/
│   │   └── dispatch.rs                # se extiende el match de "operation" para soportar rutas con {id} y los 8 nuevos casos
│   └── storage/
│       └── migrations.rs              # sin cambios de lógica — recoge V3 automáticamente (ya versiona por fichero)

# NO se toca: worker/ (el gateway ya reenvía cualquier "<MÉTODO> /api/..." tal cual, sin conocer
# las operaciones concretas — contracts/http-api-gateway.md) ni frontend/ (ya llama exactamente a
# estas rutas desde antes de que existiera specs/017).
```

**Structure Decision**: extensión pura de los ficheros ya existentes de `specs/017-remote-local-agent`
(Fase 6, T039–T041) — ni un directorio ni un componente nuevo. `worker/` y `frontend/` quedan
intactos porque el contrato HTTP↔RPC ya es agnóstico a qué operaciones concretas soporta el agente
(gateway genérico) y el frontend ya emitía estas rutas contra el backend .NET desde
`specs/002-ticket-review-lifecycle`.

## Complexity Tracking

*Sin violaciones — tabla no aplicable.*
