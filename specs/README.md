# Índice de especificaciones — GastosFamiliares

Este índice cataloga las entradas de `specs/`. Las especificaciones `RETROSPECTIVE / AS-IS` documentan comportamiento **ya implementado**, reconstruido por reverse engineering a partir del repositorio (ver `Docs/EspecificacionesFuncionalesReconstruidas.md` y `Docs/AuditoriaEspecificacionesFuncionales.md`). No representan trabajo pendiente ni requieren `plan.md`/`tasks.md`.

| Spec | Feature | Type | Status | Confidence |
| ---- | ------- | ---- | ------ | ---------- |
| [001-ticket-capture-vision](001-ticket-capture-vision/spec.md) | Captura y extracción de tickets por IA de visión | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [002-ticket-review-lifecycle](002-ticket-review-lifecycle/spec.md) | Revisión, edición y ciclo de vida de tickets | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [003-expense-splits](003-expense-splits/spec.md) | Repartos de gasto y aportación | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [004-product-catalog](004-product-catalog/spec.md) | Catálogo de clasificación de productos | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [005-providers-and-locations](005-providers-and-locations/spec.md) | Proveedores y locales | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [006-rest-api-and-auth](006-rest-api-and-auth/spec.md) | API REST y autenticación | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta (incluye hallazgo crítico de autorización, ver FR-006) |
| [007-bank-statement-import](007-bank-statement-import/spec.md) | Importación de extractos bancarios | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [008-backups](008-backups/spec.md) | Copias de seguridad | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [009-periodic-expenses](009-periodic-expenses/spec.md) | Gastos periódicos (recurrentes) | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [010-dashboard](010-dashboard/spec.md) | Dashboard analítico | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [011-reports-and-export](011-reports-and-export/spec.md) | Informes y exportación CSV | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [012-member-management](012-member-management/spec.md) | Gestión de miembros familiares | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta (con hallazgo de discrepancia PRD/código, ver FR-004) |
| [013-settings-and-ai-provider-catalog](013-settings-and-ai-provider-catalog/spec.md) | Ajustes generales y catálogo de proveedores de IA | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [014-telegram-bot](014-telegram-bot/spec.md) | Bot de Telegram | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [015-ai-vision-and-text-services](015-ai-vision-and-text-services/spec.md) | Servicios de IA (visión e interpretación de texto) | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [016-seed-data-bootstrap](016-seed-data-bootstrap/spec.md) | Arranque y datos semilla | RETROSPECTIVE / AS-IS | IMPLEMENTED | Alta |
| [017-remote-local-agent](017-remote-local-agent/spec.md) | Portal remoto con agente local (Cloudflare + agente Rust) | NEW FEATURE | Draft | Media — arquitectura bien definida por el usuario; ver Assumptions en spec.md sobre alcance/relación con el despliegue actual |

## Feature activa

`017-remote-local-agent` es la feature activa registrada en `.specify/feature.json` — es trabajo de diseño hacia adelante (no retrospectivo). Antes de `/speckit-plan`, revisar las Assumptions documentadas en su `spec.md`: relación con el despliegue self-hosted actual (specs/001-016), alcance funcional del agente Rust, política de aprobación de agentes nuevos, y la desviación consciente del Principio V de `.specify/memory/constitution.md` (dependencia de infraestructura externa obligatoria).

## Features descartadas del baseline retrospectivo

No toda capacidad identificada en el reverse engineering se convirtió en spec — dos no representan una capacidad funcional real del sistema:

- **F17 — Conciliación bancaria explícita**: descartada porque nunca se implementó (la tabla `BankReconciliations` es un placeholder vacío desde la migración `V4`, decisión D038 nunca materializada). No hay comportamiento AS-IS que documentar; convertirla en spec habría descrito una intención de diseño, no un sistema existente. Ver `Docs/EspecificacionesFuncionalesReconstruidas.md` (F17) si en el futuro se retoma como feature nueva a especificar con `/speckit.specify`.
- **F18 — Incidencias reportadas de la v1**: descartada porque es un registro histórico de bugs (`Docs/incidencias_de_la_version1.md`), no una capacidad del producto — no encaja como "feature" en el sentido de Spec Kit. Permanece como documentación auxiliar en `Docs/`.

## Numeración

Siguiente número disponible para una spec nueva: **018**.

## Relación con `Docs/`

Este índice y las 16 specs normalizan la fuente funcional retrospectiva. Los documentos de origen en `Docs/` se conservan como documentación de apoyo, no se han eliminado ni modificado:

- `Docs/EspecificacionesFuncionalesReconstruidas.md` — inventario funcional completo (F1–F18), trazabilidad y gap analysis originales.
- `Docs/AuditoriaEspecificacionesFuncionales.md` — auditoría de esa reconstrucción contra el repositorio (clasificación SUPPORTED/PARTIALLY SUPPORTED/UNSUPPORTED/CONTRADICTED/LEGACY), origen de varias correcciones aplicadas a estas specs.
- `Docs/DecisionesArquitectura.md` — decisiones arquitectónicas (D001–D041) citadas como evidencia en varias specs.
- `Docs/PRD_GestionGastosFamiliares_v1.0.md`, `Docs/UX_Specs_GestionGastosFamiliares_v1.0.md` — documentación de producto original, citada como evidencia de intención.
- `Docs/incidencias_de_la_version1.md` — registro histórico de bugs de la v1 (feature F18 descartada arriba).
