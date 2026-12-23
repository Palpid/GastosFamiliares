# Feature Specification: Catálogo de productos a través del agente remoto

**Feature Branch**: `021-agent-product-catalog`

**Created**: 2026-08-25

**Status**: Draft

**Input**: Cuarta ronda de port de capacidades de negocio al agente remoto. Porta
`specs/004-product-catalog`: categorías, artículos genéricos y sus equivalencias. Las tablas
`generic_articles`/`article_equivalences` ya existen desde `specs/018-agent-ticket-lifecycle`
(`V3__tickets_full.sql`, para la normalización de línea de ticket) — esta ronda añade `categories`
y extiende `generic_articles` con los campos que le faltan (`origin`, `isActive`, `code`,
`vatRate`, `keywords`, `description`), sin duplicar tablas.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mantener categorías y artículos genéricos (Priority: P1)

Un miembro adulto crea/edita categorías y artículos genéricos desde el portal remoto, con
prevención de nombres duplicados.

**Why this priority**: sin categorías ni artículos genéricos reales, la normalización de línea de
ticket (`specs/018`) solo puede crear artículos "huérfanos" de categoría, y el catálogo nunca crece
de forma gestionada.

**Independent Test**: crear un artículo genérico y verificar que un segundo con el mismo nombre se
rechaza explícitamente; editarlo y confirmar los cambios.

**Acceptance Scenarios**:

1. **Given** un nombre de artículo genérico no usado, **When** se crea, **Then** se guarda con
   origen `Manual` por defecto si no se especifica uno reconocido (FR-002).
2. **Given** un artículo genérico ya existente, **When** se intenta crear otro con el mismo nombre,
   **Then** se rechaza explícitamente (FR-001).
3. **Given** una categoría existente, **When** se edita su nombre/descripción/estado, **Then** los
   cambios persisten.

---

### User Story 2 - Consultar equivalencias de un artículo genérico (Priority: P2)

Un miembro adulto consulta y borra las equivalencias texto-específico → artículo-genérico
existentes (la creación automática ya la cubre `specs/018` FR-005).

**Why this priority**: mantenimiento de las equivalencias que se van acumulando automáticamente;
menos frecuente que gestionar el catálogo de artículos en sí.

**Independent Test**: listar las equivalencias de un artículo genérico concreto y borrar una.

**Acceptance Scenarios**:

1. **Given** varias equivalencias creadas (manualmente o por `specs/018` FR-005), **When** se
   listan filtradas por `genericArticleId`, **Then** se devuelven solo las de ese artículo.
2. **Given** una equivalencia existente, **When** se borra, **Then** una normalización posterior
   sobre ese texto específico deja de encontrarla (degrada a "sin match", no falla — mismo
   criterio que SC-002 de `specs/004`, ya implementado en `specs/018`).

### Edge Cases

- Crear un artículo genérico con un `origin` no reconocido (ni `Manual` ni `Predefinido`): se
  guarda como `Manual` por defecto, sin rechazar la petición (FR-002).
- Categoría con `parentCategoryId` apuntando a otra categoría: se preserva el campo (ya presente en
  el esquema .NET) aunque `specs/004` FR-005 describe las categorías como lista plana sin
  jerarquía funcional — no se introduce ninguna lógica de árbol aquí, solo se persiste el campo.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El portal remoto MUST rechazar la creación de un artículo genérico con un nombre ya
  existente, con un mensaje explícito — exactamente como FR-001 de `specs/004`.
- **FR-002**: El portal remoto MUST asignar origen `Manual` a un artículo genérico creado sin
  `origin` o con un valor no reconocido — exactamente como FR-002 de `specs/004`.
- **FR-003**: El portal remoto MUST permitir listar, consultar, crear y editar categorías y
  artículos genéricos, con los mismos campos que `specs/004`.
- **FR-004**: El portal remoto MUST permitir listar (opcionalmente filtradas por
  `genericArticleId`) y borrar equivalencias.
- **FR-005**: Toda operación MUST exigir sesión válida (FR-024 de `specs/017-remote-local-agent`).
- **FR-006**: Cualquier operación sobre un recurso inexistente MUST responder "no encontrado"
  explícito.
- **FR-007**: El canal self-hosted existente MUST seguir funcionando sin cambios (Principio VII).

### Key Entities

- **Category**: nombre, descripción, categoría padre opcional, estado activo — lista plana en la
  práctica (FR-005 de `specs/004`).
- **GenericArticle**: nombre único, categoría, origen (`Manual`/`Predefinido`), estado activo,
  código, IVA, palabras clave, descripción, contador de equivalencias.
- **ArticleEquivalence**: ya existente desde `specs/018` — sin cambios de modelo, solo se añade
  consulta filtrada y borrado por el canal remoto.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Ninguna creación de artículo genérico produce un nombre duplicado.
- **SC-002**: El canal self-hosted pasa sus pruebas existentes sin modificación.

## Assumptions

- FR-003 de `specs/004` (solo artículos activos se envían a la IA de clasificación) depende de
  `specs/015-ai-vision-and-text-services`, no portada aún — el filtro por `isActive` queda
  disponible para cuando esa capacidad lo necesite, pero esta ronda no implementa el envío a IA.
- No se introduce lógica de jerarquía de categorías (`parentCategoryId` es un campo persistido sin
  comportamiento de árbol, igual que en el sistema actual).
