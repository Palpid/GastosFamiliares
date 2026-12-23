# Spec: Formalización de API REST y autenticación en el agente remoto

Puerto de `specs/006-rest-api-and-auth` (baseline .NET) al agente Rust — última pieza de FR-023
que **no** era una capacidad de negocio nueva, sino la formalización del contrato transversal que
ya sostenía las 11 rondas anteriores (specs/018-028).

## Estado de partida

El despacho genérico (`rpc::dispatch::dispatch`, FR-011/FR-023 de `specs/017`) ya implementaba,
desde la Fase 6 de `specs/017`, todo lo que `specs/006` describe **salvo un endpoint**:

- FR-001 (login + token): `POST /api/auth/login` — implementado desde `specs/017` T042.
- FR-002 (mismo error genérico en credenciales inválidas): `auth::login::validate_credentials`
  devuelve un único tipo de error sin distinguir usuario inexistente de contraseña incorrecta →
  401 en ambos casos (ya así desde `specs/017`).
- FR-003 (enums como texto): todos los DTOs de dominio (`#[serde(rename_all = "camelCase")]`,
  variantes de enum en `PascalCase`/texto vía `#[derive(Serialize)]` por defecto de Rust) ya
  serializan como texto, no como número — sin trabajo adicional.
- FR-004 (Swagger): no aplica al agente — el contrato es `contracts/rpc-operations.md` de cada
  spec, no HTTP+Swagger; el Worker es la única superficie HTTP real y es un traductor opaco
  (`worker/src/index.ts`).
- FR-005 (sin versionado de rutas): igual en el agente — `/api/...` plano.
- **FR-006 (hallazgo crítico del baseline .NET: solo Backups exige autorización)**: en el agente
  esto está **corregido, no reproducido** (tal como fijó FR-024 de `specs/017`) — cada
  `handle_X_route` de cada una de las 11 capacidades portadas hasta ahora llama a
  `require_session` como primera línea, sin excepciones salvo el propio login.
- FR-007 (mapeo de excepciones a HTTP): `domain_error_to_status` — `NotFound`→404,
  `Validation`→400, `Conflict`→409, `Internal`→500; sesión inválida/ausente→401
  (`auth::middleware::require_session`); operación no reconocida→501 (extra respecto al baseline
  .NET, que no tiene ese concepto al ser rutas fijas por controller).
- FR-008 (no arranca sin secreto JWT): no aplica igual — el agente genera y persiste su propio
  `session.key` en el primer arranque (`identity::load_or_generate_secret`), no depende de
  configuración externa.

## Gap real encontrado

**FR-001** también exige "existe un endpoint para obtener el usuario actual a partir del token"
(`GET /api/auth/me` en el baseline, `AuthUseCases.GetCurrentUserAsync`) — este no existía en
`rpc::dispatch`. Es la única pieza de código nueva de esta spec.

## Functional Requirements

- **FR-001**: `GET /api/auth/me` devuelve `{ id, name, username, role }` del miembro identificado
  por el `sub` (member id) del token de sesión — no un eco de los campos que ya viaja el propio
  JWT (`username`, `role`), porque `name` no viaja en el token y debe leerse de la tabla
  `members` (mismo comportamiento que `AuthUseCases.GetCurrentUserAsync`, que relee el miembro en
  vez de confiar en el claim).
- **FR-002**: `GET /api/auth/me` sin token válido → 401, igual que cualquier otra ruta protegida.

## Success Criteria

- **SC-001**: las 11 capacidades ya portadas (specs/018-028) siguen exigiendo sesión válida sin
  excepciones — verificado por inspección (cada `handle_X_route` empieza con `require_session`),
  no por un mecanismo nuevo.
- **SC-002**: `GET /api/auth/me` con un token válido devuelve el perfil correcto del miembro.

## Dependencies

- `specs/019-agent-member-management` (`domain::members::get_detail`, reutilizado tal cual).

## Evidence

- `agent/src/rpc/dispatch.rs::handle_me` (nuevo).
- `agent/src/auth/middleware.rs::require_session` (ya existente, reutilizado en las 12 rondas).
- `src/GastosFamiliares.WebApi/Controllers/AuthController.cs`,
  `src/GastosFamiliares.Application/UseCases/AuthUseCases.cs` (baseline .NET).
