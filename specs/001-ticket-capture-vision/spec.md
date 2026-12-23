**Specification Type**: RETROSPECTIVE / AS-IS
**Implementation Status**: IMPLEMENTED
**Source of Truth**: Existing repository
**Purpose**: Document existing behaviour; no implementation is pending

# Feature Specification: Captura y extracción de tickets por IA de visión

**Feature Branch**: `001-ticket-capture-vision`
**Created**: 2026-08-25
**Status**: Retrospective baseline

## Overview

El sistema convierte una foto de ticket (recibida por Telegram) en datos estructurados — proveedor, líneas de producto, IVA, importes — sin intervención manual, usando un servicio de IA de visión. Todo lo que la IA no puede clasificar con confianza suficiente queda explícitamente marcado para revisión humana en vez de descartarse o bloquear el flujo.

## User Scenarios & Testing

1. Un miembro autorizado envía una foto por Telegram → se crea un ticket en `Pending` → se procesa en segundo plano → se envía un resumen con botones de vuelta al chat.
2. La IA no encuentra un artículo genérico coincidente para una línea → la línea queda marcada `RequiresReview=true` con código `UNKNOWN`.
3. El ticket coincide con otro ya existente (mismo proveedor + fecha + total) → se marca como posible duplicado y se avisa en el resumen de Telegram.
4. El proveedor detectado no existe en el catálogo → los datos detectados (tipo, dirección, NIF, etc.) se guardan en campos `Detected*` del ticket para poder dar de alta el proveedor en un toque (ver `002-ticket-review-lifecycle` y `005-providers-and-locations`).

### Edge Cases

- Ticket sin proveedor detectado: no se comprueba duplicado (FR-008 exige nombre no vacío).
- Catálogo de artículos genéricos vacío o con error de carga: el post-procesador marca todas las líneas para revisión en vez de fallar.
- Imagen no descargable desde Telegram: gestionado en `014-telegram-bot`, fuera de esta feature.

## Functional Requirements

- **FR-001** (CONFIRMED): Al recibir la foto, el ticket pasa a `ProcessingStatus.Processing` y se invoca al servicio de visión con la imagen y el catálogo activo de artículos genéricos (código/nombre/IVA/keywords) serializado como JSON.
- **FR-002** (CONFIRMED): Si la llamada a IA falla, el ticket pasa a `ProcessingStatus.Failed` y se devuelve un mensaje de error; el sistema nunca deja escapar una excepción no controlada en este flujo.
- **FR-003** (CONFIRMED): El código de artículo genérico de cada línea se valida contra el catálogo activo; si no está en catálogo o la IA no devolvió código, se fuerza `GenericArticleCode="UNKNOWN"`, `RequiresReview=true`, `ClassificationSource="Fallback"`.
- **FR-004** (CONFIRMED): Si una línea no trae tipo de IVA, se usa 21% (IVA general español) por defecto; si el artículo está en catálogo con IVA propio, ese IVA prevalece salvo que la línea ya traiga uno distinto del defecto.
- **FR-005** (CONFIRMED): Cuando faltan base imponible/cuota de IVA, se calculan a partir del total de línea y el tipo de IVA, tanto si el ticket desglosa IVA explícitamente como si va incluido en el precio.
- **FR-006** (CONFIRMED): Si la IA no detecta la unidad de medida de una línea, se aplica el valor por defecto `"U."` (unidades) — mismo patrón defensivo que el código `UNKNOWN`.
- **FR-007** (CONFIRMED): Si el nombre de proveedor extraído coincide (exacto/alias/subcadena) con un proveedor existente en catálogo, el ticket se enlaza automáticamente; si no hay coincidencia, se guardan los campos detectados (tipo, dirección, ciudad, CP, NIF, teléfono, email, web) para uso posterior.
- **FR-008** (CONFIRMED): Dos tickets se marcan como "posible duplicado" si coinciden en nombre de proveedor + fecha + total (excluyendo el propio ticket); esto no bloquea la creación, solo se informa.
- **FR-009** (CONFIRMED): Un fallo al guardar las líneas extraídas o al cargar el catálogo nunca aborta el procesado global del ticket — se registra como aviso y se continúa con datos parciales/seguros.

## Success Criteria

- **SC-001**: Un ticket enviado por Telegram siempre termina en estado `Completed` o `Failed`, nunca queda indefinidamente en `Processing`.
- **SC-002**: Cada línea de ticket procesada tiene siempre `GenericArticleCode`, tipo de IVA, unidad y base/cuota rellenos (con el valor real detectado o con su valor por defecto documentado).

## Dependencies

- `014-telegram-bot` (origen de la imagen y del disparo del procesado).
- `015-ai-vision-and-text-services` (servicio de IA que realiza la extracción).
- `004-product-catalog` (catálogo de artículos genéricos usado para clasificar).
- `005-providers-and-locations` (catálogo de proveedores usado para el enlace automático).

## Evidence

- `src/GastosFamiliares.Application/UseCases/VisionProcessingUseCases.cs` (método `ProcessTicketAsync`, `PostProcessLine`).
- Test: `tests/GastosFamiliares.Application.Tests/UseCases/VisionProcessingUseCasesTests.cs`.
- Migraciones: `V6__Add_unit_to_ticket_lines.sql`.
- Decisiones: `Docs/DecisionesArquitectura.md` D012, D031, D032.
- Documentación de producto: `Docs/PRD_GestionGastosFamiliares_v1.0.md` §5.2; `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` §2.1.
- Reverse engineering previo: `Docs/EspecificacionesFuncionalesReconstruidas.md` (F1, RF1.1–RF1.9), auditado en `Docs/AuditoriaEspecificacionesFuncionales.md` sin cambios de clasificación para esta feature.

## Retrospective Status

This specification describes functionality already implemented in the repository. No plan, task generation or implementation phase is required for this baseline specification.
