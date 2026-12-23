# Tasks: Informes oficiales y filtros comunes

**Input**: Design documents from `/specs/041-common-report-filters/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/rpc-operations.md, quickstart.md

**Tests**: se incluyen — mismo patrón ya usado por specs 037-040 (tests unitarios por función de
informe + un test `dispatch()` de extremo a extremo por historia).

## Phase 1: Setup

- [x] T001 `agent/src/domain/reports.rs`: renombrar `ReportFilter::article_id` a
  `generic_article_id` (compatibilidad: el JSON sigue aceptando `articleId`, mismo campo) y
  añadir el resto de campos de FR-001 (ver data-model.md) — sin lógica todavía, solo el `struct`
  ampliado; actualizar los `use` de `article_id` en las funciones de informe existentes.

---

## Phase 2: User Story 1 - Aplicar los mismos filtros en cualquier informe (Priority: P1) 🎯 MVP

**Goal**: barra de filtros común, visible, con reset, navegación coherente, "sin datos" explícito,
y acceso al detalle desde un total agregado.

**Independent Test**: aplicar un filtro de miembro + fechas en un informe, verificar que se acota,
sigue visible, se puede restablecer, y se conserva al navegar a otro informe compatible.

- [x] T002 [P] [US1] `agent/src/domain/reports.rs`: cada función de informe existente
  (`aportacion_vs_gasto`, `evolucion_temporal`, `top_productos`, `top_categorias`,
  `consumo_articulo`) añade a su `WHERE` las condiciones de los campos de `ReportFilter` (T001)
  que le aplican — un campo no aplicable se ignora sin error (FR-005); tests (incluye el caso de
  pasar un filtro no aplicable a un informe y comprobar que no falla).
- [x] T003 [US1] `agent/src/domain/reports.rs`: resolver el filtro de categoría contra su
  subárbol (`categories.parent_category_id`, research.md Decisión 2) — función
  `resolve_category_subtree_names(conn, category_id) -> Vec<String>`, usada por cualquier informe
  filtrado por categoría; tests (categoría con hijos, categoría hoja, categoría inexistente).
  Aplica también a T012 (evolución de categoría, US3).
- [x] T004 [US1] `agent/src/domain/reports.rs`: cuando el resultado de cualquier informe no tiene
  ninguna fila, `ReportResponse` incluye un indicador explícito de "sin datos" (campo booleano o
  `table_data` vacío ya interpretable como tal — decidir el más simple sin romper el contrato
  existente); test.
- [x] T005 [US1] Frontend `frontend/src/reports/ReportLayout.tsx`: ampliar la barra de filtros a
  las 15 dimensiones de FR-001 (periodo con intervalo personalizado, tipo de movimiento, pagador,
  receptor de ingreso, beneficiario del gasto — controles independientes, FR-008 — categoría,
  artículo genérico, producto, establecimiento, tipo de establecimiento, cuenta, origen, estado de
  validación, estado de conciliación, agrupación temporal); cada página de informe declara qué
  subconjunto le aplica.
- [x] T006 [US1] Frontend `ReportLayout.tsx`: filtros activos siempre visibles (sin menú oculto),
  acción "Restablecer todos"; periodo por defecto = mes actual, nunca recordado entre visitas
  (FR-002, Clarifications).
- [x] T007 [US1] Frontend `ReportLayout.tsx`: al navegar entre informes, conservar los filtros
  aplicables al destino y descartar sin error los que no aplican (FR-005).
- [x] T008 [US1] Frontend: desde cualquier total agregado de un informe, enlace/acción al detalle
  de los movimientos que lo componen (FR-007) — reutiliza la navegación ya existente a
  `ReportDetailPage.tsx`.

**Checkpoint**: US1 funcional — el filtro común ya funciona sobre los 5 informes existentes de
specs/026, sin ningún informe nuevo todavía.

---

## Phase 3: User Story 2 - Consultar ingresos, gastos y ahorro con comparación (Priority: P1)

**Goal**: nuevo informe `IngresosGastosAhorro` con comparación periodo anterior e interanual,
excluyendo transferencias/liquidaciones por construcción (research.md Decisión 4).

**Independent Test**: con datos de 2 periodos consecutivos y una transferencia interna marcada,
consultar el informe de un periodo — ver ingresos, gastos, ahorro neto, % ahorro, comparación, y
la transferencia fuera de los totales.

- [x] T009 [US2] `agent/src/domain/reports.rs`: función `ingresos_gastos_ahorro(conn, filter)` —
  `SUM(total)` sobre `tickets` por `type` en el periodo (FR-009), calcula el mismo rango
  desplazado al periodo anterior y al interanual, `None`/ausente si ese periodo comparado no
  tiene ningún ticket (FR-010, Edge Cases); tests (incluye el caso sin datos suficientes para la
  comparación, y el caso con una transferencia interna/liquidación ya conciliada que no debe
  aparecer en ningún total, FR-011 — confirma research.md Decisión 4 con un test real, no solo
  por inspección de código).
- [x] T010 [US2] `agent/src/domain/reports.rs::get_report`: registrar `"IngresosGastosAhorro"` en
  el `match` existente (mismo despacho genérico, sin ruta nueva).
- [x] T011 [US2] Frontend `frontend/src/reports/IngresosGastosAhorroReport.tsx`: nueva página,
  usa `ReportLayout` con el subconjunto de filtros aplicable (solo periodo); test `dispatch()` de
  extremo a extremo en `agent/src/rpc/dispatch.rs` (informe con transferencia interna excluida,
  comparación interanual ausente indicada explícitamente).

**Checkpoint**: US1 y US2 funcionan juntas — el filtro común ya cubre también el informe nuevo.

---

## Phase 4: User Story 3 - Explorar categorías, artículos y proveedores en detalle (Priority: P2)

**Goal**: evolución temporal por categoría, comparación de precio de un artículo entre
establecimientos, informe de proveedor.

**Independent Test**: con compras del mismo artículo en 2 establecimientos, ver su evolución
temporal y la comparación de precio entre ambos.

- [x] T012 [US3] `agent/src/domain/reports.rs`: función `evolucion_categoria(conn, filter)` —
  evolución temporal de gasto de una categoría (y su subárbol, T003), agrupación temporal
  configurable (FR-012); registrar `"EvolucionCategoria"` en `get_report`; tests.
- [x] T013 [US3] `agent/src/domain/reports.rs`: función `comparacion_precio_articulo(conn,
  filter)` — precio medio por unidad de un artículo genérico, agrupado por
  proveedor/establecimiento (FR-013); registrar `"ComparacionPrecioArticulo"`; tests.
- [x] T014 [US3] `agent/src/domain/reports.rs`: función `informe_proveedor(conn, filter)` — gasto
  total, nº compras, importe medio, desglose por categoría/artículo de un proveedor (FR-014);
  registrar `"InformeProveedor"`; tests.
- [x] T015 [US3] Frontend: 3 páginas nuevas (`EvolucionCategoriaReport.tsx`,
  `ComparacionPrecioReport.tsx`, `InformeProveedorReport.tsx`), mismo patrón que las existentes;
  test `dispatch()` de extremo a extremo de los 3 informes nuevos.

**Checkpoint**: US1, US2 y US3 funcionan juntas.

---

## Phase 5: User Story 4 - Detectar gastos recurrentes sin aplicarlos en silencio (Priority: P3)

**Goal**: vista de solo lectura de propuestas de gasto recurrente (research.md Decisión 5),
calculada bajo demanda, sin persistencia.

**Independent Test**: con un gasto del mismo importe y proveedor 3 meses consecutivos, verlo
propuesto como recurrente sin que se haya modificado ningún dato del ticket.

- [x] T016 [P] [US4] Crear `agent/src/domain/recurring_expenses.rs`: `list_proposals(conn) ->
  Result<Vec<RecurringExpenseProposal>, DomainError>` — agrupa por `provider_id` (fallback
  `generic_article`), detecta ≥3 apariciones consecutivas con periodicidad aproximadamente
  constante (±3 días sobre 7/30/365, Clarifications), marca `variable_amount` si el importe varía
  >10% entre apariciones, `status: PriceChanged` si la última aparición se desvía del histórico,
  `status: MissingExpected` si ya pasó un periodo completo desde la fecha esperada sin nueva
  aparición (Clarifications); tests (secuencia de 3 iguales, cambio de precio, ausencia tras
  periodo esperado, importe variable tipo factura de luz — Edge Cases).
- [x] T017 [US4] `agent/src/rpc/dispatch.rs`: nueva ruta `GET /api/recurring-expenses` →
  `domain::recurring_expenses::list_proposals`; test `dispatch()` de extremo a extremo.
- [x] T018 [US4] Frontend `frontend/src/reports/RecurringExpensesView.tsx`: nueva página, lista de
  propuestas con su estado (`Active`/`PriceChanged`/`MissingExpected`) claramente distinguible de
  una clasificación confirmada (FR-017) — solo lectura, ninguna acción de esta vista escribe en
  ningún ticket.

**Checkpoint**: las 4 historias funcionan juntas.

---

## Phase 6: Exposición MCP (obligatoria)

- [x] T019 [P] Actualizar el doc comment de `ReportFilterInput`/`gastos_get_report` en
  `mcp-gateway/bin/mcp-server/src/tools.rs` para listar los 4 `reportType` nuevos (mismo patrón
  que specs/040 con `FamilyContributions` — sin tool nueva, ya reenvían genéricamente).
- [x] T020 [P] Nueva tool `gastos_list_recurring_expenses` en `tools.rs` (sin parámetros, reenvía
  a `GET /api/recurring-expenses`) — actualizar el test de conteo de herramientas
  (`el_catalogo_registra_todas_las_herramientas_sin_duplicados_ni_fallos_de_schema`, ver el
  comentario que pide mantenerlo al día en cada spec).

---

## Phase 7: Polish

- [x] T021 `cargo test`/`clippy`/`fmt` limpios en `agent/` y `mcp-gateway/` (343 + 14 tests; el
  único fallo de `mcp-gateway` es preexistente, confirmado con `git stash` que ya fallaba en el
  árbol sin modificar — no relacionado con esta spec).
- [x] T022 `npm run build`/`lint` limpios en `frontend/` (0 errores; 30 warnings preexistentes del
  mismo patrón `set-state-in-effect` ya presente en el resto del código).
- [x] T023 Ejecutado en vivo: worker (control plane autoalojado) + agente real compilado + build
  real del frontend, todo en local, navegador real contra `http://localhost:8787/<InstanceId>/...`.
  Los 4 escenarios de `quickstart.md` verificados con datos sembrados directamente en la BD del
  agente. Encontrados y corregidos 2 bugs reales que ningún test automático había cubierto:
  1. `client.ts::reportFilterBody` convertía todo a `String(v)` antes de enviarlo como cuerpo JSON
     del canal remoto — cualquier filtro numérico (`genericArticleId`, `categoryId`, `providerId`,
     etc.) llegaba como `"1"` en vez de `1`; el agente no puede deserializar un string en un campo
     `Option<i64>`, y `parse_body_or_default` silencia el error devolviendo el filtro entero vacío
     (mensaje engañoso: "falta categoryId" en vez de reflejar el fallo real de tipos). Afectaba a
     TODOS los informes con algún filtro numérico en modo remoto, incluido `articleId` de
     `ConsumoArticulo` (specs/026) — no solo a los filtros nuevos de esta spec.
  2. `TopCategoriasReport.tsx` leía `row['Importe']` pero el backend devuelve la columna como
     `"Importe Total"` — desajuste de nombre preexistente de specs/026, mostraba siempre 0,00 €/0 %
     sin relación con ningún filtro. Corregido de paso al encontrarlo en la misma superficie que se
     estaba verificando.
  También confirmado (no es un bug, comportamiento esperado del research.md Decisión 4): la
  comparación "periodo anterior" usa el mismo nº de días desplazado hacia atrás, no el mes natural
  — para un periodo de 30 días (mes de 30 días) el rango anterior puede no cubrir el día 1 de un
  mes de 31 días (p. ej. septiembre 30 días → anterior = 2 ago-31 ago, no incluye el 1 de agosto).
  Mismo patrón ya usado por `dashboard.rs::get_previous_period_total`, documentado aquí para quien
  lo redescubra.

---

## Dependencies & Execution Order

- **Setup (T001)** → todas las historias (todas dependen del `ReportFilter` ampliado).
- **US1 (T002-T008)**: T003 (subárbol de categoría) la reutiliza también T012 (US3) — implementar
  T003 antes de T012.
- **US2 (T009-T011)** y **US3 (T012-T015)**: independientes entre sí, ambas dependen de Setup.
- **US4 (T016-T018)**: independiente de US2/US3 — solo depende de Setup (usa `tickets`/
  `providers`/`generic_articles` directamente, no del filtro común).
- **Exposición MCP (T019-T020)**: depende de que T010/T012/T013/T014 (nuevos `reportType`) y T017
  (nueva ruta) ya existan.

## Parallel Opportunities

- T002 (aplicar filtro a informes existentes) y T016 (recurrentes) son paralelizables — ficheros
  y lógica sin solape.
- T019 y T020 son paralelizables entre sí.

## Implementation Strategy

### MVP (User Story 1 sola)

Con Setup + Fase 2 (US1) ya se cumple el problema central: el filtro común funciona sobre los 5
informes ya existentes, sin necesitar ningún informe nuevo.

### Entrega incremental

1. Setup (T001) + US1 (T002-T008) → MVP: filtro común sobre lo ya existente.
2. + US2 (T009-T011) → informe de ingresos/gastos/ahorro.
3. + US3 (T012-T015) → categoría/artículo/proveedor en detalle.
4. + US4 (T016-T018) → recurrentes.
5. Exposición MCP (T019-T020) + Polish (T021-T023).
