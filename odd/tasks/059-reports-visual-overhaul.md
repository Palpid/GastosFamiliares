# Feature: Port completo del sistema de Informes a la dirección visual del prototipo

## Objetivo

El usuario comparó el sistema de Informes real contra el prototipo ("el sistema de informes era
más chulo") y pidió portar los 14 informes por completo, no solo un retoque puntual.

## Contexto y alcance real (verificado con `codegraph_explore` + lectura directa)

- El prototipo tiene **6** informes mock (`Docs/.../page-reports.jsx`): por categoría, por
  proveedor, evolución, productos, precios, miembros — cada uno con su color de pestaña
  (`--chart-1..6`, variables CSS) y una visualización a medida (donut+tabla con barra, lista
  rankeada con `money-display`, line chart).
- El real (`frontend/src/reports/`, `frontend/src/pages/ReportsPage.tsx` + `ReportDetailPage.tsx`)
  tiene **9 tipos de informe reales** (backend de verdad, filtros comunes de hasta 15 campos
  — specs/041 —, export CSV, deep-link a tickets filtrados) más `RecurringExpensesView`,
  `PriceEvolutionReport`, `SpendDecompositionReport`, `PersonalIpcReport`,
  `EstablishmentPriceComparisonReport` fuera del array `REPORTS` (son más ricos funcionalmente
  que el prototipo, que no tiene nada de esto). **De 15 archivos en `frontend/src/reports/`, solo
  `TopCategoriasReport.tsx` usa un tratamiento visual rico** (DonutChart + `bar-track` +
  `money-display`); los otros 14 son tabla HTML plana + 2-3 cards de `stat-value` genéricas
  (ver `InformeProveedorReport.tsx` como caso típico).
- El sistema de color para gráficos **ya existe** y es más rico que el del prototipo:
  `frontend/src/utils/colors.ts` exporta `CHART_COLORS` (= `CATEGORY_PALETTE`, 10 tonos, "single
  source of truth for chart colors used by all reports") y `getCategoryColor(id)`. El prototipo
  usa 7 variables CSS `--chart-1..7` fijas — el real no necesita añadir tokens nuevos, solo usar
  lo que ya hay.
- No es un port mecánico de CSS (como specs/058): cada informe tiene su propia forma de datos
  (`ReportLayout`'s `chartData`/`tableData`, ver `agent/src/domain/reports.rs`) y necesita una
  visualización diseñada para esa forma, no una clase copiada 1:1 del prototipo.

## Agrupación de trabajo (por patrón visual compartido, para reusar componentes)

1. **T01 — Identidad de color en la landing** (`ReportsPage.tsx`): cada card/informe recupera un
   color propio vía `getCategoryColor`/`CHART_COLORS` (índice fijo por tipo de informe, mismo
   patrón que ya usa el Dashboard), en vez de `var(--accent)` uniforme en `ReportSvgIcon`.
2. **T02 — Informes de lista rankeada** (reusar patrón de `TopProductsWidget`/prototipo
   `ReportProveedor`: índice numerado + nombre + metadato + `money-display` + barra fina):
   `TopProductosReport`, `InformeProveedorReport`, `ConsumoArticuloReport`.
3. **T03 — Informes de comparación con barras** (`bar-track`/`bar-fill` horizontal, mismo patrón
   que `MemberSplitWidget`): `ComparacionPrecioReport`, `EstablishmentPriceComparisonReport`,
   `AportacionVsGastoReport`.
4. **T04 — Informes de evolución temporal** (reusar `EvolutionChart` del Dashboard — gradiente,
   sombra, etiquetas solo en punto actual/pico): `EvolucionTemporalReport`,
   `EvolucionCategoriaReport`, `PriceEvolutionReport`, `IngresosGastosAhorroReport`,
   `PersonalIpcReport`.
5. **T05 — Casos únicos**: `SpendDecompositionReport`, `RecurringExpensesView` — diseño a medida,
   sin patrón compartido con los anteriores.

## Fuera de alcance

- Tocar `ReportLayout.tsx`/`ReportFilterBar.tsx`/backend (`agent/src/domain/reports.rs`) salvo que
  un informe necesite un campo nuevo en `chartData`/`tableData` para su visualización — evaluar
  caso por caso dentro de cada tarea, no de entrada.
- `TopCategoriasReport.tsx` — ya tiene el tratamiento rico, no se toca.

## Verificación aplicable (por tarea)

- `cd frontend && npx tsc -b && npx eslint src/reports/<archivo>.tsx` — sin errores.
- Dev server real + navegador contra instancia local con datos reales, cada informe afectado.

## Tareas

- [x] T01 — Identidad de color en la landing.

      **Verificación realizada:** `npx tsc -b` sin errores, `npx eslint src/pages/ReportsPage.tsx`
      sin issues. Verificado en vivo en `http://localhost:5173/HVXW-NE3X/reports`: las 14 cards
      tienen cada una su color propio (borde superior + icono a juego, vía `getCategoryColor`),
      sin tokens CSS nuevos — reusa `CHART_COLORS`/`getCategoryColor` que ya existía como "single
      source of truth" en `colors.ts`.
- [x] T02 — Informes de lista rankeada (3 archivos).

      **Verificación realizada:** `cd frontend && npx tsc -b` sin errores; `npx eslint
      src/reports/TopProductosReport.tsx src/reports/InformeProveedorReport.tsx
      src/reports/ConsumoArticuloReport.tsx` sin issues. Verificado en vivo (navegador real)
      contra `http://localhost:5173/HVXW-NE3X/reports/...` con datos reales sembrados
      (`fromDate=2026-01-01&toDate=2026-11-03`): las 3 tablas muestran #, nombre en negrita,
      metadato secundario, barra `.bar-track`/`.bar-fill` coloreada con `CHART_COLORS` e importe
      en `.td-numeric.cell-strong`; 0 errores/warnings en consola. `TopProductosReport` conserva
      el BarChart existente y añade la barra al pie de tabla. `InformeProveedorReport` conserva
      las 3 cards de resumen intactas y rankea solo el desglose. `ConsumoArticuloReport` sustituyó
      el renderer de columnas dinámicas por columnas fijas (Artículo/Categoría/Tickets/Cantidad/
      Importe Total, forma real de `reports.rs::consumo_articulo`) — desviación menor sobre el
      plan, justificada porque la forma de datos es fija y ya viene ordenada DESC por importe,
      igual que el patrón ya usado en `TopCategoriasReport`. Nota de datos preexistente (no
      introducida por este cambio): `ConsumoArticulo` puede traer una fila con `Artículo` vacío
      cuando `tl.generic_article` es NULL (a diferencia de `informe_proveedor`, que sí filtra
      `tl.generic_article IS NOT NULL`) — fuera de alcance de T02 (tocaría backend).
- [x] T03 — Informes de comparación con barras (3 archivos).

      **Verificación realizada:** `cd frontend && npx tsc -b` sin errores; `npx eslint
      src/reports/ComparacionPrecioReport.tsx src/reports/EstablishmentPriceComparisonReport.tsx
      src/reports/AportacionVsGastoReport.tsx` → 0 errores, 1 warning (`react-hooks/set-state-in-effect`
      en `EstablishmentPriceComparisonReport.tsx`) — confirmado preexistente con `git stash` antes de
      este cambio, no introducido por T03. Verificado en vivo (navegador real) contra
      `http://localhost:5173/HVXW-NE3X/reports/...`:
      - `ComparacionPrecioArticulo?...&genericArticleId=3` (Aceite de oliva): cada establecimiento
        tiene su propio color (`CHART_COLORS` vía `<Cell>` en el `BarChart` de recharts, coherente
        con la fila de tabla correspondiente), barra `.bar-track`/`.bar-fill` bajo el nombre
        proporcional al precio medio máximo del conjunto — igual criterio que T02.
      - `AportacionVsGasto?fromDate=2026-01-01&toDate=2026-11-03`: reconstruido siguiendo el
        lenguaje visual de `MemberSplitWidget` (Dashboard) — avatar + color por miembro, flecha
        ↑/↓ semántica en el balance, dos barras (Aportación verde/`--ok`, Gasto rojo/`--danger`)
        normalizadas al máximo del conjunto. Confirmado en vivo con datos reales (Administrador,
        David, Juan, Loli, Oriol) con colores y balances correctos.
      - `establishment-comparison` (selector de artículo, probado con Leche entera, Aceite de
        oliva, Gasolina, Arroz): aplicado el mismo tratamiento (color por establecimiento + barra
        proporcional), pero **no se pudo verificar visualmente con datos no vacíos** — los 8
        artículos genéricos seedeados devuelven "Sin compras normalizables" (distintos counts de
        líneas excluidas por artículo, p. ej. 146/4/148 — confirma que el filtrado por artículo
        funciona, pero ninguna línea normaliza a unidad comparable en esta instancia). Esto es una
        limitación preexistente del dataset sembrado (normalización de unidades en
        `priceIndex.compareEstablishments`), no introducida por este cambio — fuera de alcance de
        T03 (tocaría backend/seed data). tsc + eslint cubren este archivo igualmente.

      **Deviación sobre el plan:** `AportacionVsGastoReport` necesitaba `memberId` para
      `getMemberColor(id)` pero `reports.rs::aportacion_vs_gasto` no lo expone en `tableData` (solo
      el nombre). Resuelto sin tocar backend: se añadió un `useEffect` en el propio componente que
      llama a `members.getAll()` (API cliente ya existente, mismo patrón que
      `EstablishmentPriceComparisonReport` usa con `genericArticles.getAll()`) para construir un
      mapa nombre→id y así reusar el color real de cada miembro; fallback a `CHART_COLORS` cíclico
      si el nombre no se encuentra en el catálogo. Verificado en vivo que los colores se resuelven
      correctamente.
- [x] T04 — Informes de evolución temporal (5 archivos evaluados, 3 modificados).

      **Verificación realizada:** `cd frontend && npx tsc -b` sin errores; `npx eslint
      src/reports/EvolucionTemporalReport.tsx src/reports/EvolucionCategoriaReport.tsx
      src/reports/PriceEvolutionReport.tsx src/reports/IngresosGastosAhorroReport.tsx
      src/reports/PersonalIpcReport.tsx` → 0 errores, 2 warnings (`react-hooks/set-state-in-effect`
      en `PersonalIpcReport.tsx` y `PriceEvolutionReport.tsx`) — ambos confirmados preexistentes
      con `git stash` (`PersonalIpcReport.tsx` ni se tocó; `PriceEvolutionReport.tsx` ya daba ese
      warning antes del cambio). Verificado en vivo (navegador real) contra
      `http://localhost:5173/HVXW-NE3X/reports/...` con datos reales sembrados
      (`fromDate=2026-01-01&toDate=2026-11-03`):
      - `EvolucionTemporal` y `EvolucionCategoria?categoryId=1`: sustituido el `LineChart` de
        recharts por `EvolutionChart` del Dashboard (gradiente, sombra, etiqueta solo en
        punto actual/pico). Confirmado en el código fuente (`reports.rs::evolucion_temporal`/
        `evolucion_categoria`) que ambos informes devuelven **siempre una única serie** ("Gasto
        Total" — `groupBy` solo cambia la granularidad día/semana/mes/año, nunca añade series),
        así que no hace falta solapar múltiples `EvolutionChart` ni tocar el componente. Color
        por informe vía `getCategoryColor(3)`/`getCategoryColor(7)` (mismo índice que su card en
        `ReportsPage.tsx`, T01). Añadido un `formatPeriodLabel` local en cada archivo (duplicado
        intencionadamente, no hay utils compartido en el surface permitido) para los 3 formatos
        de periodo que `EvolutionChart.defaultFormatLabel` no cubre (`YYYY-MM`, `YYYY-Www`,
        `YYYY` — ver `reports.rs::temporal_date_format`). Verificado en vivo: ambos renderizan
        la curva con datos reales (ene-oct 2026), sin errores de consola.
      - `PriceEvolutionReport`: mismo patrón, serie única (`unitPriceNormalized` por fecha),
        `color={getCategoryColor(11)}` y `formatValue` con el sufijo `€/{unitFamily}` (Kg/L/m/
        unidad) en vez del `defaultFormatValue` en EUR puro de `EvolutionChart`. **No se pudo
        verificar visualmente con datos no vacíos**: probados los 8 artículos genéricos sembrados
        (Aceite de oliva, Leche entera, Gasolina, Arroz, Pasta — mismos conteos ya documentados en
        T03: 146/4/148/150 líneas excluidas) y los 8 devuelven "Sin compras normalizables" — el
        mismo problema de normalización de unidades del dataset sembrado ya señalado en T03 para
        `compareEstablishments`, que también afecta a `priceIndex.getEvolution`. Confirmado por
        red (peticiones `price-index/evolution` distintas por artículo, no una respuesta cacheada)
        y por consola (0 errores). tsc + eslint cubren el archivo igualmente.
      - **`IngresosGastosAhorroReport` — desviación justificada, no modificado:** leído
        `reports.rs::ingresos_gastos_ahorro` antes de tocar nada — el `chartData` de este informe
        **no es una serie temporal**: las 3 (hasta 5) series son "Actual"/"Periodo Anterior"/
        "Interanual" y los puntos son las 3 categorías fijas Ingresos/Gastos/Ahorro Neto, no
        instantes de tiempo ordenados. Es una comparación categórica (mismo tipo de dato que T03,
        que ya lo dejó como `BarChart` agrupado con `CHART_COLORS`), no una evolución temporal —
        forzarlo en `EvolutionChart` (pensado para un eje X cronológico con una sola métrica)
        habría producido un gráfico engañoso, no una visualización rota en el sentido de
        "no compila", pero sí semánticamente incorrecta. Se mantiene el `BarChart` existente
        (ya coherente con el lenguaje visual de T03). Verificado en vivo que sigue funcionando
        sin cambios ni errores de consola.
      - **`PersonalIpcReport` — desviación justificada, no modificado:** leído
        `price_index.rs::compute_personal_ipc` antes de tocar nada — `getIpc(toDate)` devuelve
        **un único valor instantáneo** (índice en `toDate` vs. periodo base fijo), no un array de
        puntos históricos; no hay ninguna serie existente que mapear a `EvolutionDataPoint[]`.
        Construir una serie histórica real requeriría llamar al endpoint repetidamente con fechas
        de corte distintas (nueva lógica de fetching, no un simple "cambiar el renderizado del
        gráfico" como pide el encargo) — fuera del límite explícito de esta tarea ("solo cambiar
        el renderizado, dejar las llamadas a la API intactas"). Se mantiene el `stat-value--lg`
        actual sin tocar. Confirmado en vivo que el informe sigue cargando sin errores de consola
        (aunque en esta instancia el periodo base seguía sin configurar / no se guardó bien desde
        el selector de fecha nativo durante la verificación — comportamiento preexistente de ese
        formulario, no relacionado con T04).
- [x] T05 — Casos únicos (2 archivos).

      **Diseño:** sin patrón compartido con T01-T04, cada archivo tiene su propio tratamiento.
      - `SpendDecompositionReport.tsx`: leído `price_index.rs::decompose_article_spend`/
        `decompose_category_spend` antes de diseñar — la forma real es un puente entre dos
        totales (`spendPeriod1` → `spendPeriod2`) descompuesto en `quantityEffect`/`priceEffect`
        (+ `habitsEffect` en categoría), donde cada efecto es una contribución acumulativa, no un
        valor independiente. Se sustituyeron las 4-5 cards sueltas de `stat-value` (sin relación
        visual entre ellas) por un **puente/waterfall** nuevo (`SpendBridge`): cada fila es una
        barra flotante sobre `.bar-track`/`.bar-fill` (reusado, con `position: relative/absolute`
        para desplazar el segmento en vez de empezar siempre en 0), que arranca donde terminó la
        anterior — así se ve de un vistazo cuánto "empuja" cada causa el total. Los dos extremos
        (`Gasto periodo 1`/`Gasto periodo 2`) van en `var(--ink-2)` (tono neutro-fuerte, no
        semántico) para no confundirse con los efectos coloreados; `Efecto precio` mantiene el
        rojo/verde (`--danger`/`--ok`) que ya tenía el código original (nunca presenta "comprar
        más" como inflación); `Efecto cantidad` en `--info` (neutral, es una elección, no un
        juicio); `Cambio de hábitos` en `--neutral`. Arriba se mantiene un resumen compacto de 2
        cifras + badge de delta neutro (`badge-neutral`, deliberadamente sin juicio de valor) con
        flecha `Icon` (mismo componente que `AportacionVsGastoReport`, T03). La tabla de
        desglose por artículo (solo categoría) se conserva pero con las celdas de efecto precio
        coloreadas por signo, igual criterio que el puente.
      - `RecurringExpensesView.tsx`: no es un informe con filtros comunes (specs/041 la excluye
        explícitamente) ni un gráfico — es una lista de revisión de solo lectura (sin acciones de
        aprobar/rechazar en este archivo; las apariciones nunca escriben en ningún ticket, per el
        comentario ya existente en el código). Sustituida la tabla HTML plana por una **lista de
        cards** (`.card`/`.card-body`, reusado), una por propuesta, con una tira de puntos
        (`OccurrenceDots`, nuevo) que representa hasta las últimas 8 apariciones (más reciente a
        la derecha y más opaca) coloreada según `status` (`--info`/`--warn`/`--danger`, mismos
        tonos que ya usaba `STATUS_CLASS` vía `badge-*`) — comunica el ritmo de la recurrencia sin
        necesitar una serie temporal para 3-8 puntos. Importe, última aparición y badge de estado
        se mantienen tal cual.

      **Verificación realizada:** `cd frontend && npx tsc -b` sin errores; `npx eslint
      src/reports/SpendDecompositionReport.tsx src/reports/RecurringExpensesView.tsx` → 0
      errores, 2 warnings (`react-hooks/set-state-in-effect`, uno por archivo) — confirmados
      preexistentes con `git stash`/`git stash pop` antes de este cambio (mismos 2 warnings en el
      HEAD base). Verificado en vivo (navegador real) contra
      `http://localhost:5173/HVXW-NE3X/reports/...`:
      - `reports/recurring`: 1 propuesta real sembrada (Gasolina, mensual, 4 apariciones) — card
        con tira de puntos y badge "Propuesta" renderizados correctamente, 0 errores de consola.
      - `reports/spend-decomposition?categoryId=<Alimentación>` con periodos amplios
        (2026-01-01/05-31 vs 2026-06-01/11-03): puente renderizado con las 5 filas (P1, cantidad,
        precio, hábitos, P2) y tabla de desglose por artículo, 0 errores de consola. **No se pudo
        verificar con valores no-cero**: los 8 artículos genéricos seedeados y todas las
        categorías/periodos probados devuelven `0.00 €` en todas las filas — mismo problema de
        normalización de unidades del dataset sembrado ya documentado en T03
        (`compareEstablishments`) y T04 (`priceIndex.getEvolution`), que aquí afecta a
        `fetch_normalized_lines`/`total_spend` (ninguna línea normaliza a una familia de unidad
        comparable en esta instancia). Confirmado que no es un bug de este cambio: la aritmética
        (barras en 0% de ancho mínimo, `+0.00 €`, sin `NaN`/`Infinity`) se comporta igual con
        datos reales que con datos de prueba manuales. También probado con `genericArticleId=
        Gasolina` (artículo con apariciones reales confirmadas en `reports/recurring`) en varios
        rangos de periodo — siempre `habitsOnly: true` (sin familia de unidad dominante común
        entre periodos), que renderiza correctamente el mensaje de aviso existente en vez del
        puente. tsc + eslint cubren ambos archivos igualmente.

**Cierre (T01-T05 completas):** las 14 cards de la landing tienen color propio (T01); 3 informes
usan lista rankeada (T02); 3 usan comparación de barras (T03); 5 evaluados con 3 modificados a
`EvolutionChart` de evolución temporal, 2 dejados sin cambios con justificación documentada (T04);
los 2 casos sin patrón compartido (`SpendDecompositionReport`/`RecurringExpensesView`) tienen
diseño a medida propio (T05). Ningún archivo fuera de `frontend/src/reports/`+`ReportsPage.tsx`
tocado; backend/`ReportLayout.tsx`/`ReportFilterBar.tsx` sin modificar en todo el feature.
Limitación transversal documentada y no resuelta (fuera de alcance, es del dataset sembrado, no
del código): la normalización de unidades (`price_index.rs`) no produce compras normalizables
para los artículos genéricos sembrados en esta instancia, lo que impidió verificar visualmente con
datos no-cero varias visualizaciones de precio/cantidad en T03, T04 y T05.
