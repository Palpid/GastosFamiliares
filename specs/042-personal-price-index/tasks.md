# Tasks: Evolución de precios e IPC personal

**Input**: Design documents from `/specs/042-personal-price-index/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/rpc-operations.md,
quickstart.md

**Tests**: se incluyen — mismo patrón ya usado por specs 037-041 (tests unitarios por función +
un test `dispatch()` de extremo a extremo por historia de usuario).

## Phase 1: Setup

- [x] T001 Crear `agent/src/domain/price_index.rs` (módulo vacío, doc comment inicial citando
  `specs/042-personal-price-index` y research.md) y registrar `pub mod price_index;` en
  `agent/src/domain/mod.rs`.

---

## Phase 2: Foundational (bloqueante para todas las historias)

**Purpose**: normalización de unidad (research.md Decisión 1) — la usan las 4 historias.

**⚠️ CRITICAL**: ninguna historia puede implementarse sin esta fase.

- [x] T002 [P] `agent/src/domain/price_index.rs`: `enum UnitFamily { Mass, Volume, Length,
  Count }` + `fn normalize_line(quantity: f64, unit: Option<&str>, line_total: f64) ->
  Option<NormalizedLine>` (data-model.md) — aplica la tabla de conversión de research.md Decisión
  1 (`Kg`/`g`→Kg ÷1000, `L`/`ml`→L ÷1000, `m` sin conversión, `U.` sin conversión); `None` si
  `unit` no es ninguno de los reconocidos, está ausente, o `quantity <= 0`. Tests (una conversión
  por familia, unidad desconocida, `quantity` inválida, servicio `U.` con `quantity=1`).
- [x] T003 `agent/src/domain/price_index.rs`: `fn fetch_normalized_lines(conn, generic_article_id,
  from, to) -> Result<(Vec<NormalizedLine>, i64), DomainError>` — consulta `ticket_lines` de ese
  artículo en el rango (mismo criterio de `validation_status = 'Valid'` que el resto de
  `domain::reports`), aplica T002 a cada línea, devuelve las válidas más el conteo de excluidas
  (FR-003). Reutilizado por T004/T008/T018. Tests (mezcla de líneas válidas y excluidas, rango sin
  ninguna línea).

**Checkpoint**: normalización lista — las historias de usuario pueden implementarse en cualquier
orden (independientes entre sí salvo T009, que documenta su única dependencia extra).

---

## Phase 3: User Story 1 - Ver la evolución real del precio de un artículo (Priority: P1) 🎯 MVP

**Goal**: evolución del precio unitario normalizado de un artículo genérico, con mínimo/media/
máximo/último, y aviso explícito de líneas sin comparación válida.

**Independent Test**: varias compras del mismo artículo genérico con cantidades distintas →
consultar su evolución, ver precio por unidad normalizada (no el importe de línea) de cada compra.

- [x] T004 [US1] `agent/src/domain/price_index.rs`: `pub fn article_price_evolution(conn,
  generic_article_id, from, to) -> Result<ArticlePriceEvolution, DomainError>` (data-model.md) —
  usa T003, calcula `min/avg/max/last_price` (`None` si no hay ninguna línea válida, nunca `0.0`).
  Tests (evolución con subida/bajada, sin ninguna línea válida → todos `None`, línea sin unidad
  reconocida cuenta en `excludedLinesCount`).
- [x] T005 [US1] `agent/src/rpc/dispatch.rs`: `parse_price_index_route`/`handle_price_index_route`
  nuevos (mismo patrón `parse_*_route` que el resto de capacidades) — primera ruta,
  `GET /api/price-index/evolution?genericArticleId=&fromDate=&toDate=`; registrar en el `match`
  principal de `dispatch()`. Test `dispatch()` de extremo a extremo.
- [x] T006 [P] [US1] Frontend `frontend/src/api/client.ts`/`types.ts`: tipos `ArticlePriceEvolution`/
  `PricePoint` (data-model.md) y `priceIndex.getEvolution(genericArticleId, filters)`.
- [x] T007 [US1] Frontend `frontend/src/reports/PriceEvolutionReport.tsx`: selector de artículo
  genérico, gráfico temporal del precio unitario normalizado, tarjetas mín/media/máx/último, aviso
  cuando `excludedLinesCount > 0`.

**Checkpoint**: US1 funcional de forma independiente — MVP de esta spec.

---

## Phase 4: User Story 2 - Distinguir "he gastado más" de "ha subido el precio" (Priority: P1)

**Goal**: descomponer el cambio de gasto entre dos periodos en efecto-precio/efecto-cantidad (y
efecto-hábitos a nivel de categoría).

**Independent Test**: mismo artículo, doble cantidad al mismo precio entre 2 periodos → el gasto
total sube pero el sistema no lo presenta como subida de precio.

- [x] T008 [P] [US2] `agent/src/domain/price_index.rs`: `pub fn decompose_article_spend(conn,
  generic_article_id, period1, period2) -> Result<ArticleSpendDecomposition, DomainError>`
  (research.md Decisión 2, mean-split) — usa T003 para obtener cantidad/precio normalizado medio
  de cada periodo; `habits_only: true` si el artículo solo tiene datos válidos en uno de los dos
  periodos (todo el gasto de ese periodo, sin repartir entre precio/cantidad). Tests (mismo precio
  doble cantidad, mismo cantidad distinto precio, artículo nuevo en periodo 2 → `habits_only`).
- [x] T009 [US2] `agent/src/domain/price_index.rs`: `pub fn decompose_category_spend(conn,
  category_id, period1, period2) -> Result<CategorySpendDecomposition, DomainError>` — resuelve el
  subárbol de la categoría (hace falta exponer `reports::resolve_category_subtree_names` como
  `pub(crate)` para reutilizarla aquí sin duplicar la lógica de subárbol, Principio VII), obtiene
  los `generic_article_id` con `category_id` en ese subárbol, aplica T008 a cada uno y agrega
  `price_effect`/`quantity_effect`; suma a `habits_effect` el gasto completo de los artículos con
  `habits_only`. Tests (categoría con 2 artículos estables + 1 nuevo en periodo 2).
- [x] T010 [US2] `agent/src/rpc/dispatch.rs`: ruta
  `GET /api/price-index/spend-decomposition` (query `genericArticleId` XOR `categoryId` +
  `period1From`/`period1To`/`period2From`/`period2To`) — error de validación explícito si se
  reciben ambos identificadores o ninguno. Test `dispatch()` de extremo a extremo (las dos
  variantes).
- [x] T011 [P] [US2] Frontend `client.ts`/`types.ts`: tipos `ArticleSpendDecomposition`/
  `CategorySpendDecomposition` y `priceIndex.getSpendDecomposition(...)`.
- [x] T012 [US2] Frontend `frontend/src/reports/SpendDecompositionReport.tsx`: selector de
  artículo o categoría, 2 selectores de periodo, desglose visual precio/cantidad/hábitos.

**Checkpoint**: US1 y US2 funcionan de forma independiente.

---

## Phase 5: User Story 3 - Consultar el IPC personal de la familia (Priority: P2)

**Goal**: índice Laspeyres con periodo base fijo configurable, contribuyentes, y sustitución de
artículo con empalme de índice (sin saltos artificiales).

**Independent Test**: histórico de precios normalizados de varios artículos → consultar el índice
de un periodo, ver un valor agregado con el periodo base indicado explícitamente.

- [x] T013 [P] [US3] `agent/src/domain/price_index.rs`: `pub fn get_settings(conn) ->
  Result<PriceIndexSettings, DomainError>` / `pub fn set_settings(conn, settings) ->
  Result<PriceIndexSettings, DomainError>` — vía `domain::settings::get_one`/`set_many` existente,
  claves `PriceIndex:BaseFromDate`/`PriceIndex:BaseToDate` (research.md Decisión 3). Tests (sin
  configurar → ambos `None`; upsert idempotente).
- [x] T014 [US3] `agent/src/domain/price_index.rs`: `pub fn compute_personal_ipc(conn, to_date) ->
  Result<PersonalPriceIndex, DomainError>` (research.md Decisiones 3 y 4) —
  1. Error de validación explícito si `get_settings` no tiene periodo base configurado.
  2. Cesta base: todo `generic_article_id` con al menos una `NormalizedLine` (T002/T003) en el
     periodo base, con su `q_i,0` (cantidad total) y `p_i,0` (precio unitario normalizado medio).
  3. Para cada posición de la cesta, si no hay compras en el periodo `t`: buscar sustituto de la
     misma `category_id` (T009 puede reutilizar la resolución de subárbol si aplica) sin compras
     en el periodo base pero sí entre el fin del periodo base y `t`; si lo hay, aplicar el empalme
     `p_i,0 × q_i,0 × (p_sustituto,t / p_sustituto,t*)`; si no, esa posición no aporta al periodo
     `t` (el denominador nunca cambia).
  4. `index_value = 100 × Σ contribuciones(t) / Σ(p_i,0 × q_i,0)`; `contributors` ordenados por
     `|contribution_to_change|` descendente, con `substitution` no nulo cuando aplique (FR-015).
  Tests (índice sin cambios de precio = 100, subida real de un artículo, sustitución con empalme
  sin salto de nivel, artículo de la cesta base sin sustituto simplemente no aporta).
- [x] T015 [US3] `agent/src/rpc/dispatch.rs`: rutas `GET /api/price-index/settings`,
  `PUT /api/price-index/settings`, `GET /api/price-index/ipc?toDate=`. Tests `dispatch()` de
  extremo a extremo (configurar periodo base → consultar índice; consultar sin configurar →
  error).
- [x] T016 [P] [US3] Frontend `client.ts`/`types.ts`: tipos `PriceIndexSettings`/
  `PersonalPriceIndex`/`IndexContributor`/`BasketSubstitution` y
  `priceIndex.getSettings/setSettings/getIpc(...)`.
- [x] T017 [US3] Frontend `frontend/src/reports/PersonalIpcReport.tsx`: ajuste del periodo base
  (si no está configurado, formulario para fijarlo), valor del índice con el periodo base
  explícito, lista de contribuyentes con indicación visual de sustitución.

**Checkpoint**: US1, US2 y US3 funcionan de forma independiente.

---

## Phase 6: User Story 4 - Comparar precios entre establecimientos y contextos (Priority: P3)

**Goal**: precio unitario normalizado del mismo artículo genérico comparado entre
establecimientos, con normalización real de unidad (mejora sin romper `specs/041`).

**Independent Test**: mismo artículo genérico comprado en 2 establecimientos → ver el precio
unitario normalizado de cada uno, uno al lado del otro.

- [x] T018 [US4] `agent/src/domain/price_index.rs`: `pub fn compare_establishment_prices(conn,
  generic_article_id, from, to) -> Result<EstablishmentPriceComparison, DomainError>` (research.md
  Decisión 5) — usa T003, agrupa por ubicación (si el ticket la tiene) o proveedor (mismo criterio
  `COALESCE(loc.name, prov.name, ...)` que `reports.rs::comparacion_precio_articulo`, sin tocar esa
  función). Tests (2 establecimientos con presentaciones de tamaño distinto, normalizados al mismo
  €/unidad canónica).
- [x] T019 [US4] `agent/src/rpc/dispatch.rs`: ruta
  `GET /api/price-index/establishment-comparison?genericArticleId=&fromDate=&toDate=`. Test
  `dispatch()` de extremo a extremo.
- [x] T020 [P] [US4] Frontend `client.ts`/`types.ts`: tipo `EstablishmentPriceComparison`/
  `EstablishmentPrice` y `priceIndex.compareEstablishments(...)`.
- [x] T021 [US4] Frontend `frontend/src/reports/EstablishmentPriceComparisonReport.tsx`: selector
  de artículo genérico, comparación visual de precio normalizado por establecimiento.

**Checkpoint**: las 4 historias funcionan juntas.

---

## Phase 7: Exposición MCP (obligatoria)

- [x] T022 [P] `mcp-gateway/bin/mcp-server/src/tools.rs`: 6 tools nuevas —
  `gastos_get_price_index_settings`, `gastos_set_price_index_settings`,
  `gastos_get_price_evolution`, `gastos_get_spend_decomposition`, `gastos_get_personal_ipc`,
  `gastos_compare_establishment_prices` — cada una reenviando 1:1 a su ruta (contracts/
  rpc-operations.md), con su `Input` struct de parámetros; actualizar el test de conteo
  (`el_catalogo_registra_todas_las_herramientas_sin_duplicados_ni_fallos_de_schema`) en el mismo
  commit.

---

## Phase 8: Polish

- [x] T023 Añadir navegación a las 4 páginas nuevas (enlace desde `ReportsPage.tsx` o una sección
  nueva del menú lateral, coherente con cómo `specs/041` añadió "Gastos Recurrentes" fuera del
  array `REPORTS`) y sus rutas en `App.tsx`.
- [x] T024 `cargo test`/`clippy`/`fmt` limpios en `agent/` y `mcp-gateway/`.
- [x] T025 `npm run build`/`lint` limpios en `frontend/`.
- [x] T026 Ejecutado en vivo: mismo stack real que `specs/041` T023 (worker autoalojado + agente
  real compilado + build real del frontend), navegador real, datos sembrados directamente en la BD
  del agente. Los 4 escenarios verificados con resultados exactos:
  - Evolución de precio: mín/media/máx/último correctos, línea sin unidad excluida y contada.
  - Comparación de establecimientos: botella de 2L y pack de 6×330ml normalizados al mismo €/L
    (Mercadona 1.13€/L, Carrefour 1.20€/L, medias ponderadas por cantidad correctas).
  - Descomposición gasto/precio: por artículo (doble cantidad mismo precio → solo efecto cantidad,
    FR-006) y por categoría (identidad exacta `efecto_precio + efecto_cantidad + habits_effect =
    Δgasto` verificada con decimales reales, incluida la ausencia/aparición de artículos).
  - IPC personal: cesta base con pesos correctos (62.5/12.5/25.0%), sustitución detectada y
    empalmada sin salto de nivel (Aceite de oliva → Pasta desde 2026-08-12), índice final 112.5
    verificado a mano cifra a cifra contra el cálculo esperado.
  Ningún bug encontrado en la implementación esta vez (a diferencia de specs/041 T023) — spec 042
  aguantó la verificación en vivo sin fallos. Hallazgo aparte, de la herramienta de navegador, no
  de la app: el clic sintético de la extensión no disparó el submit en 2 botones distintos
  (login y "Guardar periodo base") sin ningún error visible; `el.click()` vía JS sí funcionó — ya
  reportado como feedback de producto, no requiere ninguna acción en este repo.

---

## Dependencies & Execution Order

- **Setup (T001)** → Foundational (T002-T003) → todas las historias.
- **US1 (T004-T007)**, **US2 (T008-T012)**, **US3 (T013-T017)**, **US4 (T018-T021)**: independientes
  entre sí una vez completada la fase Foundational — T009 (US2) es la única que además reutiliza
  `resolve_category_subtree_names` de `reports.rs` (exponerla `pub(crate)`, sin modificar su
  lógica).
- **Exposición MCP (T022)**: depende de que existan las rutas de T005/T010/T015/T019.
- **Polish (T023-T026)**: depende de que las historias que se quieran entregar ya estén completas.

## Parallel Opportunities

- T002 y T003 son secuenciales entre sí (T003 usa T002), pero toda la fase Foundational puede
  avanzar en paralelo con la redacción de tests de las historias de usuario.
- Una vez completada la fase Foundational, US1/US2/US3/US4 son paralelizables entre sí (ficheros y
  lógica sin solape, salvo la exposición compartida de `resolve_category_subtree_names` en T009).
- Dentro de cada historia, las tareas de frontend (`[P]`, tipos/cliente) son paralelizables con la
  tarea de página que las consume solo hasta que esta última las necesita.

## Implementation Strategy

### MVP (User Story 1 sola)

Con Setup + Foundational + Fase 3 (US1) ya se cumple el problema central: ver el precio unitario
normalizado real de un artículo en vez de su importe de línea.

### Entrega incremental

1. Setup (T001) + Foundational (T002-T003) → normalización lista.
2. + US1 (T004-T007) → MVP: evolución de precio de un artículo.
3. + US2 (T008-T012) → distinguir gasto de precio, por artículo y por categoría.
4. + US3 (T013-T017) → IPC personal con periodo base y sustitución.
5. + US4 (T018-T021) → comparación entre establecimientos normalizada.
6. Exposición MCP (T022) + Polish (T023-T026).
