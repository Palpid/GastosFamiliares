**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Servicios de IA (visión e interpretación de texto)

**Feature Branch**: `015-ai-vision-and-text-services`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

Desacopla completamente el sistema del proveedor concreto de IA usado tanto para OCR de tickets (visión) como para reconocimiento de formato de extractos bancarios (interpretación de texto), permitiendo intercambiar el proveedor activo sin reiniciar el proceso.

## User Scenarios & Testing

1. El sistema procesa un ticket usando el proveedor de visión actualmente activo.
2. El sistema aprende el formato de un extracto bancario usando el proveedor de interpretación de texto activo.
3. Un administrador cambia el proveedor activo desde el backoffice y el cambio surte efecto sin reiniciar la aplicación.
4. El sistema arranca sin ninguna clave de API de IA configurada.

### Edge Cases

- Sin clave de API configurada: el servicio arranca "deshabilitado" y solo falla con un mensaje claro si se intenta usar, nunca al arrancar.
- Proveedor de tipo CLI: usa un mecanismo de reintento propio, distinto del HTTP.

## Functional Requirements

- **FR-001** (CONFIRMED): Existen dos servicios de IA independientes — visión (para tickets) e interpretación de texto (para extractos bancarios) — sin implementación compartida entre ambos.
- **FR-002** (CONFIRMED): Un único adaptador HTTP por servicio sirve a todo proveedor que hable el protocolo estándar de chat compatible con OpenAI; el proveedor, modelo y URL concretos son datos de catálogo, no distintas clases de código.
- **FR-003** (CONFIRMED): Existen adaptadores adicionales que invocan un ejecutable local como subproceso en vez de hacer una llamada HTTP — tratados como una extensión del catálogo (tipo de transporte), no como una excepción al diseño anterior.
- **FR-004** (CONFIRMED): Los adaptadores de tipo CLI cuentan con un mecanismo de reintento dedicado, distinto del de los adaptadores HTTP.
- **FR-005** (CONFIRMED): Sin clave de API configurada, el sistema arranca con un servicio "deshabilitado" que lanza un error claro solo si se intenta usar, nunca al arrancar — preservando que el servicio de IA siempre sea resoluble en el sistema de inyección de dependencias.
- **FR-006** (CONFIRMED): El adaptador activo de cada servicio se puede intercambiar en caliente, sin reiniciar el proceso, cuando cambia la configuración correspondiente.

## Success Criteria

- **SC-001**: El sistema arranca correctamente tanto con como sin claves de API de IA configuradas.
- **SC-002**: Añadir un nuevo proveedor de IA compatible con el protocolo HTTP estándar no requiere código nuevo, solo una entrada de catálogo.

## Dependencies

- `001-ticket-capture-vision` (consumidor del servicio de visión).
- `007-bank-statement-import` (consumidor del servicio de interpretación de texto).
- `013-settings-and-ai-provider-catalog` (selección/activación del proveedor).

## Evidence

- `src/GastosFamiliares.Infrastructure/Services/` — adaptadores y proxies de visión y de interpretación de texto (8 ficheros de test dedicados).
- `Docs/MODELOS_IA.md`.
- Decisiones: `Docs/DecisionesArquitectura.md` D005, D017, D025, D036, D037, D040.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F15, RF15.1–RF15.6).

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
