# Research: Informes oficiales y filtros comunes

## Decisión 1 — Dónde vive el filtro común

**Decisión**: se amplía `agent/src/domain/reports.rs::ReportFilter` (hoy solo `from_date`,
`to_date`, `article_id`, `group_by`) con todas las dimensiones de FR-001, y cada función de
informe (`aportacion_vs_gasto`, `evolucion_temporal`, etc., más los nuevos de esta spec) construye
su `WHERE` SQL añadiendo solo las condiciones de los campos que le aplican — un filtro no
aplicable a un informe concreto simplemente no se usa en su consulta (FR-005/Edge Cases), sin
necesitar ninguna tabla de "qué filtro aplica a qué informe": cada función de informe ya sabe
sobre qué tablas consulta.

**Rationale**: mismo patrón ya establecido (`domain::reports`, un `struct` de filtro + funciones
puras por tipo de informe) — extenderlo es más barato que introducir un motor de filtros genérico
nuevo (Principio VII: cambio mínimo).

## Decisión 2 — Filtro de categoría (subárbol) sobre una columna de texto libre

**Hallazgo real**: `ticket_lines.category` es `TEXT` (nombre de la categoría en el momento de la
compra), no una FK a `categories.id` — a diferencia de lo que un filtro "por categoría y su
subárbol" sugeriría a primera vista. `categories` sí es una tabla real con
`parent_category_id` autorreferenciado.

**Decisión**: el filtro de categoría resuelve primero, en Rust, el subárbol completo de nombres
(consulta recursiva simple sobre `categories` a partir del `category_id` filtrado) y después
filtra `ticket_lines.category IN (...)` por esos nombres. Mismo mecanismo ya usado por
`consumo_articulo`/`top_productos` para `generic_article` (también texto libre, resuelto contra
`generic_articles` por nombre).

**Rationale**: consistente con cómo el resto del sistema ya relaciona artículos/categorías de
texto libre con su catálogo — no se introduce ninguna migración para convertir `category` en FK
(cambiar el esquema de `ticket_lines` rompería el histórico y no es necesario para resolver el
filtro).

## Decisión 3 — "Estado de posible duplicado" no es un filtro real a nivel de ticket

**Hallazgo real**: un movimiento marcado como `Duplicate` en `bank_statement_records` nunca llega
a convertirse en `Ticket` (se rechaza antes, en `bank_import::confirm`) — no existe ningún ticket
que pueda estar "marcado como duplicado". FR-001 lo lista como dimensión mínima del filtro común,
pero la spec.md también dice explícitamente en Assumptions que la vista de calidad/duplicados ya
la cubre `specs/039` y queda fuera de esta spec.

**Decisión**: se resuelve la tensión a favor de las Assumptions (más específicas y ya verificadas
por código) — el control de filtro de "posible duplicado" no se implementa como filtro real de
ticket (no hay ningún dato que filtrar), y no se documenta como `NEEDS CLARIFICATION` porque la
propia spec.md ya deja constancia expresa de por qué queda fuera. Ver FR-001 en plan.md para la
redacción final que reflejará esto explícitamente.

## Decisión 4 — Informe de ingresos/gastos/ahorro (US2) ya hereda la exclusión de specs/039

**Hallazgo real**: las transferencias internas y liquidaciones de tarjeta NUNCA se convierten en
`Ticket` (`bank_import.rs::confirm_one`, comentario explícito: "un movimiento que ya es pata de
una transferencia interna, o el cargo de una liquidación de tarjeta, nunca debe confirmarse como
ticket normal"). Por tanto, FR-011 ya se cumple automáticamente por construcción en cualquier
consulta que sume sobre `tickets` — no hace falta ningún `WHERE` adicional para excluirlas.

**Decisión**: el nuevo informe `IngresosGastosAhorro` es una función más de `reports.rs`, agrega
`SUM(total)` sobre `tickets` por `type` (`Ingreso`/`Gasto`) en el periodo, calcula ahorro neto
(`ingresos - gastos`) y `% ahorro` (`ahorro / ingresos`, `None` si ingresos = 0), y repite la
misma agregación para el periodo anterior (mismo rango de días, desplazado) y el interanual
(mismo rango, un año antes) — devolviendo `null`/ausente si ese periodo comparado no tiene ningún
ticket, en vez de una variación de 0%/infinito (FR-010, Edge Cases).

## Decisión 5 — Detección de gastos recurrentes (US4)

**Decisión**: nuevo módulo `agent/src/domain/recurring_expenses.rs`, cálculo bajo demanda (sin
tabla propia, sin job en background) — se recalcula cada vez que se consulta la vista, mismo
espíritu que el resto de informes (solo lectura, sin estado propio):

1. Agrupar tickets de tipo `Gasto` por `provider_id` (si existe) o, si no, por
   `ticket_lines.generic_article` (fallback) — candidatos a "mismo gasto recurrente".
2. Dentro de cada grupo, ordenar por fecha y buscar secuencias de ≥3 apariciones consecutivas
   cuyo intervalo entre fechas consecutivas sea aproximadamente constante (periodicidad: ±3 días
   de tolerancia sobre 7/30/365 días — semanal/mensual/anual) — umbral de las Clarifications.
3. Un grupo que cumple (2) se propone como recurrente. Si las últimas N apariciones tienen
   importes que varían más de un umbral (10%) entre sí, se marca `variableAmount: true`
   (Edge Cases: "recurrente con importe variable" como la factura de la luz) — sin que eso lo
   excluya de la propuesta.
4. Si la última aparición esperada (fecha de la penúltima + el intervalo detectado) ya pasó hace
   más de un periodo completo sin una aparición nueva, se marca `status: "MissingExpected"`
   (Clarifications: "ausencia = 1 periodo completo").
5. Si la aparición más reciente tiene un importe que se desvía del histórico del grupo más allá
   del umbral de variación normal, se marca `status: "PriceChanged"`.

Es una vista de solo lectura (FR-017) — no persiste ninguna propuesta ni cambia ningún ticket;
"confirmar" o "descartar" una propuesta (mencionado en la Independent Test de US4) es, en esta
ronda, solo un estado de UI/interacción del usuario con la vista, no una escritura en BD — no hay
ningún requisito en spec.md de que el sistema recuerde qué propuestas se confirmaron entre
sesiones, así que no se añade tabla para eso ahora (si se pidiera en el futuro, sería una
ampliación aditiva).

**Rationale**: mismo principio de "cambio mínimo" — no se introduce infraestructura de
clasificación automática persistente para una funcionalidad P3 que la propia spec exige que sea
"nunca aplicada en silencio".

## Decisión 6 — Comparación de precio entre establecimientos + informe de proveedor (US3)

**Decisión**: dos funciones más en `reports.rs`:
- `comparacion_precio_articulo(generic_article_id)`: precio medio por unidad del artículo,
  agrupado por `provider_id`/`location_id`, en el periodo.
- `informe_proveedor(provider_id)`: gasto total, número de compras, importe medio, y desglose por
  categoría/artículo, para ese proveedor en el periodo.

Ambas reutilizan el mismo patrón `ChartSeries`/`ReportRow` ya existente.

## Decisión 7 — Frontend: filtro común en `ReportLayout.tsx`

**Decisión**: `frontend/src/reports/ReportLayout.tsx` (ya existe, envuelve las 5 pantallas de
informe actuales) gana la barra de filtros completa (FR-001 a FR-008) — cada página de informe
declara qué subconjunto de filtros le aplica (prop de configuración), `ReportLayout` los
renderiza todos activos/visibles y descarta al navegar los que no aplican al destino (FR-005).

**Rationale**: único punto ya compartido por todas las pantallas de informe — evita duplicar la
barra de filtros en cada página.

## Exposición MCP (obligatoria, ver feedback del usuario)

Los nuevos tipos de informe se sirven a través del despacho genérico ya existente
(`gastos_get_report`/`gastos_export_report_csv` en `mcp-gateway`, que ya reenvían cualquier
`reportType` — igual que ocurrió con `FamilyContributions` en specs/040, cero tools nuevas
necesarias ahí). La vista de recurrentes (US4) sí es una capacidad nueva sin equivalente en
`gastos_get_report` (no es un `reportType` con filtro de fechas simple, es su propia consulta) —
necesita una tool MCP dedicada, `gastos_list_recurring_expenses`.
