**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Ajustes generales y catálogo de proveedores de IA

**Feature Branch**: `013-settings-and-ai-provider-catalog`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Expone y permite editar configuración operativa clave/valor en base de datos, con recarga en caliente de los servicios afectados, y permite elegir/probar el proveedor de IA activo (visión y texto) desde el backoffice sin tocar ficheros de configuración ni reiniciar el proceso.

## User Scenarios & Testing

1. Un administrador consulta o edita un ajuste general desde el backoffice.
2. Un administrador consulta el catálogo de proveedores de IA disponibles (visión/texto).
3. Un administrador prueba la conexión a un proveedor de IA antes de activarlo.

### Edge Cases

- Proveedor de tipo CLI (invoca un ejecutable local): el test de conexión verifica que el ejecutable exista y arranque, no que esté autenticado.
- Proveedor "custom" no presente en el catálogo: exige que la propia petición aporte URL base y modelo.

## Functional Requirements

- **FR-001** (CONFIRMED): Los ajustes generales son genéricos clave/valor sobre una tabla en base de datos, con caché en memoria y notificación de cambio para recarga en caliente de los servicios afectados (Telegram, proveedor de IA activo).
- **FR-002** (CONFIRMED): El catálogo de proveedores de IA de visión y de texto se lee de la configuración estática de la aplicación, no de base de datos — la base de datos solo guarda cuál está activo y su clave de API.
- **FR-003** (CONFIRMED): Cada entrada del catálogo tiene un tipo de transporte (HTTP por defecto, o CLI); el test de conexión se comporta distinto según el tipo — para CLI verifica que el ejecutable exista y arranque, para HTTP hace una petición mínima real con la clave de API dada.
- **FR-004** (CONFIRMED): El test de conexión nunca deja escapar una excepción al llamador — todo fallo (timeout, red, proceso no encontrado, respuesta de error) se devuelve como una respuesta exitosa a nivel de transporte con un indicador de éxito/fallo y un mensaje descriptivo.
- **FR-005** (CONFIRMED): Un proveedor "custom" no presente en el catálogo estático exige que la propia petición aporte URL base y modelo; si no, se rechaza.

## Success Criteria

- **SC-001**: Cambiar el proveedor de IA activo o su clave de API surte efecto sin reiniciar el proceso.
- **SC-002**: El test de conexión siempre devuelve una respuesta interpretable por el frontend, nunca un error de transporte sin manejar.

## Dependencies

- `015-ai-vision-and-text-services` (proveedores probados/activados desde aquí).
- `008-backups` (comparte el mismo mecanismo de ajustes en base de datos).

## Evidence

- `src/GastosFamiliares.WebApi/Controllers/SettingsController.cs`, `ProvidersController.cs` (catálogo/test-connection).
- `src/GastosFamiliares.Infrastructure/Services/SettingsProvider.cs`.
- `Docs/MODELOS_IA.md`.
- Tests: `SettingsControllerTests.cs`, `SettingsProviderTests.cs`.
- Documentación de producto: `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §3.11.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F13, RF13.1–RF13.5).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
