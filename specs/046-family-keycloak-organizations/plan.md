# Implementation Plan: Un email de Keycloak no puede ser administrador de dos familias a la vez

**Branch**: `046-family-keycloak-organizations` | **Date**: 2026-09-01 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/046-family-keycloak-organizations/spec.md`

## Summary

Tras dos pivotes en la misma sesión (ver spec.md para el relato completo — Keycloak Organizations
implementado y descartado; alta obligatoria del admin en el primer arranque implementada y
descartada), el diseño final es un único cambio: un email de Keycloak no puede ser administrador
de dos familias a la vez. Control implementado con un atributo (`familyInstanceId`) en el propio
usuario de Keycloak, sin ninguna infraestructura adicional. El admin local se sigue sembrando por
defecto (`admin`/`admin123`) exactamente como antes de esta spec — el control solo se activa en
el momento en que alguien vincula Keycloak (MCP) con un email real.

## Technical Context

**Language/Version**: Rust (`mcp-gateway/crates/keycloak-admin`) — la única parte del sistema que
cambia en el diseño final

**Primary Dependencies**: `reqwest` (cliente HTTP ya existente en `keycloak-admin`) — sin
dependencias nuevas

**Storage**: un atributo más (`familyInstanceId`) en el `UserRepresentation` ya existente de
Keycloak — sin tabla ni entidad nueva en ningún sitio, sin cambio de esquema SQLite

**Testing**: `cargo test` (`mcp-gateway`), verificación en vivo contra el realm real
(`quickstart.md`)

**Target Platform**: `mcp-gateway` en el VPS autoalojado (Docker, specs/034)

**Project Type**: extensión de un componente ya existente — ningún proyecto nuevo

**Performance Goals**: sin requisitos específicos — la comprobación ocurre en el mismo camino
crítico ya existente de vinculación MCP

**Constraints**: ninguna nueva — el diseño final no toca el arranque del agente, el login, ni
introduce ningún flujo obligatorio

**Scale/Scope**: un atributo más por usuario de Keycloak; sin límite de familias distinto del que
ya impone Keycloak a nivel de realm

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Esta feature es código de `mcp-gateway` — la "Transición arquitectónica en curso" de la
constitución (§ Arquitectura) establece que los Principios I y IV no rigen ese código todavía por
diseño explícito. Del resto:

- **Principio V (un solo proceso self-contained)**: sin cambios — Keycloak ya era dependencia
  existente desde specs/037, esta spec no añade ningún servicio nuevo.
- **Principio VII (cambio mínimo, extender contratos)**: cumple — se extiende
  `ensure_user`/`POST /internal/keycloak/ensure-user` con un atributo más, sin tocar el resto del
  sistema (el alta del admin y Keycloak Organizations, ambos considerados, quedaron descartados
  precisamente por no ser el cambio mínimo necesario).

**Resultado**: PASS, sin excepciones nuevas.

## Project Structure

### Documentation (this feature)

```text
specs/046-family-keycloak-organizations/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── keycloak-organizations.md
└── tasks.md
```

### Source Code (repository root)

```text
mcp-gateway/
└── crates/keycloak-admin/src/
    ├── client.rs   # ensure_user(email, instance_id) + atributo familyInstanceId
    └── routes.rs   # reenvía instance_id ya recibido a ensure_user

agent/
└── src/rpc/dispatch.rs   # keycloak_warning_message reconoce el 409 emailBelongsToOtherFamily
```

**Structure Decision**: cambio contenido casi enteramente en `mcp-gateway/crates/keycloak-admin`,
con un ajuste puntual en el manejo de errores del agente — ningún componente nuevo.

## Complexity Tracking

*Sin violaciones que justificar — Constitution Check en PASS.*
