# Research: Evolución de precios e IPC personal

## Decisión 1 — Unidad canónica: ya existe, sin migración de catálogo

**Hallazgo real**: `ticket_lines.unit` ya es una columna `TEXT` poblada con un vocabulario fijo y
cerrado — `vision_processing.rs` (prompt de IA, línea ~252) restringe explícitamente los valores
a `"U."` (unidades), `"Kg"`, `"g"`, `"L"`, `"ml"`, `"m"`, y el propio comentario del prompt dice
**"NO conviertas unidades (no transformes 400g a 0.4kg)"** — la conversión se deja deliberadamente
para consumo posterior, que es exactamente esta spec.

**Decisión**: la "unidad canónica" que el Assumption de spec.md dejaba como posible trabajo futuro
de catálogo **no hace falta** — se deriva directamente del propio valor de `unit` de cada línea,
agrupando en familias con un único factor de conversión fijo:

| Familia | Unidades de entrada | Canónica | Factor |
|---|---|---|---|
| Masa | `Kg`, `g` | `Kg` | `g → Kg`: `÷1000` |
| Volumen | `L`, `ml` | `L` | `ml → L`: `÷1000` |
| Longitud | `m` | `m` | sin conversión |
| Recuento/servicio | `U.` | `U.` | sin conversión |

Una línea con `unit` fuera de este vocabulario, `unit` ausente, o `quantity <= 0` se marca "sin
comparación válida" (FR-003) — nunca se inventa una conversión.

**Rationale**: cero migración de esquema, cero gobernanza de catálogo nueva — resuelve la
Assumption de spec.md ("revisión caso por caso... posible spec aparte") con lo que el sistema ya
captura hoy. Principio VII (cambio mínimo).

**Servicios (clase/hora/sesión/mensualidad, FR-002)**: no existe una unidad más fina que `U.` en
los datos capturados hoy — un servicio se registra como `quantity=1, unit="U."`, así que "precio
por unidad" ya equivale a "precio por sesión/clase/mensualidad" para el artículo genérico que
represente ese servicio. No se introduce ninguna unidad nueva para esto; es la familia
Recuento/servicio aplicada tal cual.

## Decisión 2 — Descomposición gasto = precio × cantidad (US2)

**Decisión**: para dos periodos con cantidad `q₀,q₁` y precio unitario normalizado `p₀,p₁` de un
mismo artículo, el cambio de gasto `Δgasto = q₁p₁ - q₀p₀` se reparte con el método del "punto
medio" (mean split), simétrico y exacto (la suma de los dos efectos siempre reproduce `Δgasto`
exactamente, sin depender del orden de los periodos):

```text
efecto_precio    = (p₁ - p₀) × (q₀ + q₁) / 2
efecto_cantidad  = (q₁ - q₀) × (p₀ + p₁) / 2
Δgasto           = efecto_precio + efecto_cantidad   (identidad exacta)
```

**Alternativas consideradas**: descomposición asimétrica (`Δp·q₁ + Δq·p₀`) — descartada por
depender de qué periodo se toma como base, dando resultados distintos según el orden de
comparación; el método del punto medio no tiene ese problema.

A nivel de categoría (Historia 2, escenario 3): se aplica la misma fórmula por artículo y se suman
los efectos de precio y de cantidad de todos los artículos con datos válidos en ambos periodos. Un
artículo presente solo en uno de los dos periodos (aparece o desaparece, Edge Cases) aporta su
gasto completo a un tercer bucket, "cambio de hábitos" (ni precio ni cantidad son comparables sin
el otro periodo) — nunca se fuerza a `q₀=0`/`p₀=0` para ese artículo, que inventaría una variación
de precio infinita o nula sin sentido.

## Decisión 3 — IPC Laspeyres: cálculo bajo demanda, periodo base en `settings`

**Decisión**: mismo espíritu que el resto de `domain::reports`/`domain::recurring_expenses` —
sin tabla propia, se recalcula en cada consulta a partir de los tickets reales:

1. **Cesta base**: todo `generic_article_id` con al menos una línea normalizable dentro del
   periodo base configurado, con su cantidad total `q_i,0` y su precio unitario normalizado medio
   `p_i,0` de ese periodo.
2. **Periodo base configurable**: 2 claves nuevas en la tabla `settings` ya existente
   (`domain::settings`, mecanismo genérico clave/valor del Principio VI) —
   `PriceIndex:BaseFromDate` / `PriceIndex:BaseToDate`. Sin valor configurado, el índice no se
   puede calcular y el sistema lo indica explícitamente (FR-007a: "indicar explícitamente cuál es
   el periodo base vigente en cualquier consulta").
3. **Índice de un periodo `t`**:
   `L_t = 100 × Σᵢ(p_i,t × q_i,0) / Σᵢ(p_i,0 × q_i,0)` — cada artículo de la cesta base valorado a
   su precio vigente en `t`, ponderado por la cantidad fija del periodo base (definición estándar
   de Laspeyres, Clarifications).
4. Un artículo de la cesta base sin compras en el periodo `t` **no** aporta `p_i,t × q_i,0` — ver
   Decisión 4 (sustitución) para el tratamiento real antes de excluirlo sin más.

**Rationale**: reutiliza el mecanismo de `settings` ya existente (Principio VII: extender, no
introducir tabla nueva) y el patrón "solo lectura, recalculado en cada consulta" ya establecido
por `domain::reports`/`domain::recurring_expenses` — si se añade o corrige una compra del periodo
base a posteriori, el índice la refleja automáticamente sin ninguna migración de datos derivados.

## Decisión 4 — Sustitución de artículo (FR-014/FR-015): detección + empalme de índice

**Hallazgo real**: `generic_articles.category_id` ya vincula cada artículo genérico a su
categoría/familia (catálogo `specs/006`) — suficiente para detectar sustituciones sin inventar un
mecanismo de correspondencia nuevo, tal como ya adelantaba la Clarification de spec.md.

**Decisión** (detectado y recalculado bajo demanda, igual que el resto de esta spec — sin tabla de
sustituciones persistida):

1. Para una posición de la cesta base (artículo `i`) sin ninguna compra en el periodo `t`
   consultado: buscar candidatos a sustituto entre los `generic_article_id` de la **misma
   `category_id`** que `i` que **no formen ya parte de la cesta base** y que tengan compras entre
   el fin del periodo base y `t`.
2. Si hay candidatos, el sustituto es el que tiene la compra más próxima en el tiempo a la última
   compra registrada de `i` (empate → el de mayor gasto acumulado desde su primera aparición).
3. **Empalme (chain-splicing)**: la contribución de esa posición de la cesta a partir del periodo
   de sustitución `t*` no usa el precio absoluto del sustituto (saltaría de golpe a un nivel de
   precio de un producto distinto, sin relación con `p_i,0`), sino su **variación relativa** desde
   `t*`:
   `contribución_i(t) = p_i,0 × q_i,0 × (p_sustituto,t / p_sustituto,t*)` para `t ≥ t*`.
   Esto preserva la continuidad de esa posición del índice (mismo peso `q_i,0`, mismo nivel de
   partida) sin mezclar niveles de precio de dos productos distintos — técnica estándar de
   empalme/encadenamiento de índices de precios (splicing), aplicada aquí al nivel de una sola
   posición de la cesta en vez de al índice completo.
4. Sin ningún candidato de sustitución, la posición simplemente deja de aportar al numerador desde
   que faltan compras (Edge Cases: "no debe tratarse como una caída de precio... simplemente no
   participa") — el denominador (`Σ p_i,0 × q_i,0`, fijo del periodo base) no cambia nunca.
5. **Visibilidad (FR-015)**: la respuesta de la API expone qué posiciones fueron sustituidas —
   `{ fromArticleId, toArticleId, effectiveDate }` — nunca una continuidad silenciosa.

**Alternativas consideradas**: usar el precio absoluto del sustituto directamente (más simple, sin
empalme) — descartada porque violaría FR-006/el espíritu de FR-005 (una sustitución hacia un
artículo más caro o más barato de la misma familia produciría un salto de índice indistinguible de
una subida/bajada de precio real, exactamente el tipo de error que esta spec existe para evitar).

## Decisión 5 — Comparación entre establecimientos: nueva función normalizada, `specs/041` no se toca

**Hallazgo real**: `specs/041-common-report-filters` ya implementó `comparacion_precio_articulo`
(`reports.rs`) — precio medio por establecimiento, pero calculado como
`SUM(line_total) / SUM(quantity)` **sin pasar por ninguna normalización de unidad** (spec.md
Assumptions de 042 ya lo anticipa: "puede haberse construido antes con una comparación más
básica").

**Decisión**: la Historia 4 de esta spec (FR-010) se implementa como una función **nueva** en el
módulo nuevo de esta spec (`domain::price_index`), con el precio normalizado real de Decisión 1 —
`comparacion_precio_articulo` de `specs/041` **no se modifica ni se elimina** (Principio VII: no
se rompe un contrato ya enviado por modificar su comportamiento como efecto colateral de otra
spec; ambas funciones coexisten, la de 042 es estrictamente más correcta pero la de 041 sigue
sirviendo su propio `reportType` con su propio filtro común tal cual).

**Contexto de consumo (FR-011)**: sigue sin capturarse en el sistema (mismo Assumption ya
registrado en `specs/041`) — la comparación por contexto de esta spec queda sin ningún dato con el
que operar; se documenta como inactiva, no se implementa código muerto para ella todavía.

## Decisión 6 — Nuevo módulo de dominio, rutas RPC propias (no el despacho genérico de `reports.rs`)

**Decisión**: `agent/src/domain/price_index.rs` nuevo (mismo patrón que
`domain::recurring_expenses` de `specs/041`) — las formas de petición/respuesta de esta spec
(evolución de un artículo con min/media/máx/último, descomposición precio/cantidad, índice con
lista de contribuyentes y sustituciones, comparación de establecimientos) no encajan en el
`ReportFilter`/`ReportResponse` genérico de `reports.rs` (pensado para series `ChartSeries` +
tabla homogénea, no para esta variedad de formas). Rutas nuevas bajo `/api/price-index/*` en
`rpc/dispatch.rs`, mismo patrón `parse_*_route`/`handle_*_route` ya usado por cada capacidad.

**Exposición MCP (obligatoria)**: 6 tools nuevas en `mcp-gateway` — sin parámetros o con los
mismos filtros que sus rutas — `gastos_get_price_index_settings`,
`gastos_set_price_index_settings`, `gastos_get_price_evolution`,
`gastos_get_spend_decomposition`, `gastos_get_personal_ipc`,
`gastos_compare_establishment_prices` (6 tools; el catálogo de tools registra el conteo exacto,
actualizar el test de `tools.rs` en el mismo commit que se añadan).
