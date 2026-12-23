**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: API REST y autenticación

**Feature Branch**: `006-rest-api-and-auth`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Expone todas las capacidades del sistema como API HTTP consumida por el frontend SPA, con autenticación JWT, documentación interactiva vía Swagger, y un mapeo consistente de errores de negocio a códigos HTTP.

## User Scenarios & Testing

1. Un usuario inicia sesión con usuario/contraseña y obtiene un token JWT.
2. El frontend SPA consume los ~70 endpoints de los 17 controllers para toda la funcionalidad del backoffice.
3. Un desarrollador explora/prueba la API vía Swagger UI, incluyendo pegar el token JWT para autorizar peticiones.

### Edge Cases

- Login con usuario inexistente o contraseña incorrecta: mismo mensaje genérico en ambos casos, sin distinguir cuál falló.
- Arranque del host sin la clave secreta JWT configurada: el proceso no llega a levantar el servidor.

## Functional Requirements

- **FR-001** (CONFIRMED): El login valida usuario/contraseña contra la entidad de miembro unificada y devuelve un token JWT; existe un endpoint para obtener el usuario actual a partir del token.
- **FR-002** (CONFIRMED): Login con credenciales inválidas (usuario inexistente o contraseña incorrecta) responde con el mismo error genérico en ambos casos.
- **FR-003** (CONFIRMED): Los enums del dominio se serializan como texto en las respuestas JSON, no como números.
- **FR-004** (CONFIRMED): La API se documenta interactivamente vía Swagger, con descripciones en los 17 controllers y soporte de token Bearer reutilizable desde la propia UI.
- **FR-005** (INFERRED): No existe versionado de rutas (`/api/v1/...`); todas las rutas son planas bajo `/api/`.
- **FR-006** (CONFIRMED, hallazgo crítico): Solo el controller de copias de seguridad exige autorización explícita. El resto de los 16 controllers (incluyendo gestión de miembros con cambio de contraseña, ajustes con claves de API de IA, y todos los CRUD de negocio) son alcanzables sin un token JWT válido, pese a que toda la infraestructura de autenticación JWT está completamente montada — no existe una política de autorización por defecto aplicada globalmente.
- **FR-007** (CONFIRMED): Las excepciones de negocio se mapean consistentemente a HTTP: no autorizado→401, no encontrado→404, violación de regla de negocio→400, argumento inválido→400, conflicto de operación→409, cualquier otra→500 genérico. La respuesta siempre sigue el formato estándar de "problem details".
- **FR-008** (CONFIRMED): El proceso no arranca si la clave secreta de JWT no está configurada — falla de forma explícita y registrada al inicio, sin fallback silencioso.

## Success Criteria

- **SC-001**: Cada uno de los ~70 endpoints inventariados responde según su contrato documentado (ruta, verbo, forma de respuesta).
- **SC-002**: Toda excepción de negocio lanzada por un caso de uso se traduce a una respuesta HTTP con código y forma consistentes, nunca a un stack trace crudo.

## Dependencies

- Contrato transversal: todas las demás features de este baseline dependen de esta.
- `012-member-management` (entidad de autenticación).

## Evidence

- `src/GastosFamiliares.WebApi/Program.cs` (registro de autenticación/autorización, pipeline, Swagger).
- `src/GastosFamiliares.WebApi/Middleware/ErrorHandlerMiddleware.cs` (mapeo de excepciones).
- `src/GastosFamiliares.WebApi/Controllers/*.cs` (17 ficheros).
- `src/GastosFamiliares.Application/UseCases/AuthUseCases.cs`.
- Tests: un `*ControllerTests.cs` por controller salvo Backups y Health.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F6, RF6.1–RF6.8, corregido en auditoría); auditoría completa en `Docs/AuditoriaEspecificacionesFuncionales.md` §1.1 y §1.5 — origen de FR-006 y FR-007/FR-008 de esta spec.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
