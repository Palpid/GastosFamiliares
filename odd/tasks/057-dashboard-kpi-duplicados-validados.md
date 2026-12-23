# Feature: KPIs de Dashboard — Posibles duplicados y Tickets validados

## Objetivo

Completar el port del Dashboard del prototipo (feature 056): el usuario prefiere explícitamente
el set de KPIs del prototipo (`Gasto del periodo / Pendientes de revisión / Posibles duplicados /
Tickets validados`) al actual (`Gasto del periodo / Pendientes de revisión / Categorías activas /
Productos distintos`). A diferencia del resto de 056, esto no es un port visual: "Posibles
duplicados" no existe como dato ni como lógica en el backend real — requiere diseño nuevo.

## Contexto y decisión de alcance

- Verificado con `codegraph_explore` contra `agent/src/domain/dashboard.rs` y
  `frontend/src/api/types.ts`: `DashboardSummaryResponse`/`ValidationStatus` no tienen ningún
  campo ni estado relacionado con duplicados. `ValidationStatus` es solo
  `Pending | Valid | Invalid | NeedsReview`.
- Verificado contra `git show feature/055-visual-redesign-gauntlet:"Docs/Gastos Familiares/page-dashboard.jsx"`:
  en el prototipo "duplicado" es un **estado mock estático** (`t.status === 'duplicate'` en datos
  fijos), no el resultado de ningún algoritmo — el prototipo nunca definió qué hace que un ticket
  sea duplicado.
- Decisión de diseño (mía, no del usuario — hay que elegir una semántica real): un ticket es
  "posible duplicado" cuando **otro ticket del mismo periodo comparte proveedor + fecha + importe
  total** (alta repetida del mismo ticket, el caso real más común). Solo se consideran tickets con
  `provider_id` asignado — sin proveedor no hay base de comparación fiable. Es un cálculo derivado
  en cada consulta (igual que `pending_count`), NO un estado persistido — se decide así para evitar
  tocar el enum `ValidationStatus` y su ciclo de vida, que es un cambio de más alcance y riesgo.
- El usuario eligió explícitamente "las dos, duplicados incluido" frente a "solo lo barato" o
  "solo el estilo" (pregunta con `AskUserQuestion`, 3 opciones, respuesta registrada en la sesión).
- La jerarquía hero+3 secundarias de `KpiWidget.tsx` (specs/051 T02) NO se revierte — ya es una
  mejora aceptada de WCAG/jerarquía visual. Lo que cambia es el CONTENIDO de los 3 slots
  secundarios: de (Pendientes / Categorías activas / Productos distintos) a (Pendientes / Posibles
  duplicados / Tickets validados) — mismo layout, mismo patrón `.kpi--sm`.

## Alcance

1. **Backend** (`agent/src/domain/dashboard.rs`):
   - `get_valid_count(conn, from, to) -> i64`: `COUNT(*) FROM tickets WHERE validation_status =
     'Valid' AND ticket_date BETWEEN ?1 AND ?2` (mismo patrón que `get_pending_count`).
   - `get_total_count(conn, from, to) -> i64`: `COUNT(*) FROM tickets WHERE ticket_date BETWEEN
     ?1 AND ?2` (cualquier estado).
   - `get_duplicate_count(conn, from, to) -> i64`:
     ```sql
     SELECT COUNT(*) FROM tickets t1
     WHERE t1.provider_id IS NOT NULL AND t1.ticket_date >= ?1 AND t1.ticket_date <= ?2
     AND EXISTS (
       SELECT 1 FROM tickets t2
       WHERE t2.id != t1.id AND t2.provider_id = t1.provider_id
       AND t2.ticket_date = t1.ticket_date AND t2.total = t1.total
       AND t2.ticket_date >= ?1 AND t2.ticket_date <= ?2
     )
     ```
     (cuenta tickets, no grupos — cada fila duplicada es revisable individualmente, igual que en
     el prototipo).
   - Añadir `valid_count: i64`, `total_count: i64`, `duplicate_count: i64` a
     `DashboardSummaryResponse` (con `#[serde(rename_all = "camelCase")]` ya puesto a nivel de
     struct, sale como `validCount`/`totalCount`/`duplicateCount`) y cablearlos en `get_summary`.
   - Tests unitarios siguiendo el patrón existente (`conn_with_schema`/`seed_ticket` del módulo de
     tests de `dashboard.rs`): necesita una variante de `seed_ticket` (o parámetro nuevo) que
     permita fijar `provider_id`, más un `INSERT INTO providers` en el seed. Casos mínimos:
     - dos tickets con mismo proveedor+fecha+importe → `duplicate_count == 2`.
     - dos tickets con mismo proveedor+fecha pero importe distinto → `duplicate_count == 0`.
     - ticket sin `provider_id` → nunca cuenta como duplicado aunque coincida fecha+importe.
     - `valid_count`/`total_count` con mezcla de estados, análogo a
       `total_spent_solo_cuenta_tickets_validos`.

2. **Frontend — tipos** (`frontend/src/api/types.ts`): añadir `validCount: number`,
   `totalCount: number`, `duplicateCount: number` a la interfaz `DashboardSummaryResponse`.

3. **Frontend — `KpiWidget.tsx`**: sustituir las cards "Categorías activas" y "Productos
   distintos" de `.kpi-row` por:
   - "Posibles duplicados": `data.duplicateCount`, color `var(--danger)` cuando > 0 (mismo patrón
     que `pendingCount`/`var(--warn)` ya existente), meta "revisar antes de eliminar" cuando > 0.
   - "Tickets validados": `data.validCount`, meta `de {data.totalCount} totales`.
   - No interactivas (sin `onClick`/`navigate`) — no existe una vista de "solo duplicados" a la
     que enlazar sin inventar un filtro que no existe; mismo criterio que las cards que sustituyen.
   - `activeCategories`/`distinctProducts` (cálculos locales ya no usados) se eliminan si quedan
     huérfanos.

## Fuera de alcance

- Cualquier endpoint o UI para "resolver"/fusionar/eliminar duplicados — el KPI es solo señal,
  igual que en el prototipo.
- Tocar `ValidationStatus` o el ciclo de vida de validación de tickets.
- Revertir la jerarquía hero+secundarias de specs/051.

## Verificación aplicable

- `cd agent && cargo test dashboard::` (tests nuevos + existentes en verde).
- `cd frontend && npx tsc -b && npx eslint .` (sin errores, sin warnings nuevos).
- Verificación en vivo contra el stack local (`mcp-gateway` en 8090 + `agent` con
  `--control-plane ws://127.0.0.1:8090/agent-connect`, InstanceId `HVXW-NE3X`, ya levantados en
  esta sesión) con datos de prueba que generen al menos un duplicado real.

## Tareas

- [x] T01 — Builder: backend (`dashboard.rs`) + frontend (`types.ts`, `KpiWidget.tsx`) según el
      diseño de arriba, con tests Rust en verde y verificación en vivo.

      **Verificación realizada:**
      - `cargo test dashboard::` → 11 passed (7 existentes + 4 nuevos:
        `valid_count_y_total_count_con_mezcla_de_estados`,
        `duplicate_count_dos_tickets_mismo_proveedor_fecha_e_importe`,
        `duplicate_count_mismo_proveedor_y_fecha_pero_importe_distinto_no_cuenta`,
        `duplicate_count_sin_provider_id_nunca_cuenta_aunque_coincida_fecha_e_importe`).
      - `npx tsc -b` → sin salida, sin errores. `npx eslint .` → 0 errores, 36 warnings
        (idénticos a los preexistentes, ninguno en `KpiWidget.tsx`/`types.ts`).
      - Verificación en vivo: recompilado `gastos-agent`, reiniciado el proceso (mismo comando,
        InstanceId `HVXW-NE3X`), y comprobado en `http://localhost:5173/HVXW-NE3X/dashboard` vía
        navegador. Insertado temporalmente un ticket duplicado real en SQLite (mismo
        proveedor/fecha/importe que el ticket #2081, "Compra en Mercadona", 2026-10-28, 5,80 €,
        provider_id=1) y confirmado que al navegar a "Octubre 2026" la card "Posibles duplicados"
        pasó a mostrar `2` con meta "revisar antes de eliminar" (detectó el par 2081+ticket nuevo
        por igualdad exacta de `total`; un tercer ticket preexistente, #2185, con el mismo
        proveedor/fecha pero `total` con un residuo de coma flotante distinto de 5.8 exacto, quedó
        correctamente excluido — confirma que la igualdad es estricta, tal como especifica el
        diseño). La card "Tickets validados" mostró `363 de 387 totales`. Revertido el ticket de
        prueba tras la verificación para no alterar los datos de la sesión padre.
