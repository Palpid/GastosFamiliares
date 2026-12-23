# Feature: Portar la dirección visual validada del prototipo a la app real

## Objetivo

Llevar a `frontend/src/` las mejoras visuales concretas que validamos en el prototipo aislado
(`Docs/Gastos Familiares/`, feature 055) y que NO están cubiertas por el rediseño ya mergeado en
`origin/develop` (specs/051 "Gauntlet de experiencia de producto"), que resolvió la mayor parte del
mismo territorio (affordance de edición, jerarquía WCAG, responsive, tipografía Fraunces/Manrope,
estados vacíos) mientras trabajábamos en el prototipo sin saberlo.

## Contexto y decisiones ya tomadas con el usuario

- La rama `feature/055-visual-redesign-gauntlet` estaba 94 commits detrás de `origin/develop`
  (3 días de trabajo real, specs/047-053) — ya rebasada sobre `origin/develop` actual, sin
  conflictos (ver `odd/tasks/055-visual-redesign-gauntlet.md` T09c).
- Un explorador de solo lectura mapeó specs/047-053 y confirmó que specs/051 ya cubre: affordance
  de edición de ticket (T01, exactamente lo que hicimos en el prototipo sin saberlo), jerarquía del
  Dashboard (T02), tipografía (T06), estados vacíos (T05), WCAG 2.2 AA (T08/T10), responsive
  completo (specs/050 + T03). El reparto automático de tickets (`SplitBlock.tsx`) YA existe en la
  app real desde antes de specs/047 — no hacía falta portarlo, era una falsa alarma nuestra.
- El usuario comparó visualmente el Dashboard real (demo `HVXW-NE3X`, ya con specs/051) contra el
  del prototipo y prefirió estéticamente el prototipo — confirmado con capturas: el real usa una
  paleta de categorías cálida de 10 tonos (`frontend/src/utils/colors.ts`, ya rica en diseño, pero
  la muestra con solo 2 categorías con gasto en el periodo visto se leyó monocroma) y tarjetas KPI
  (`.kpi-hero`/`.kpi-row`, specs/051 T02) sin diferenciación semántica por urgencia; el prototipo
  tiene tarjetas KPI con color de alerta (duplicados en rojo), saldo de aportación con flecha+color
  según signo, tipografía serif en cifras, gráfico de evolución con degradado y punto destacado.
- Verificado con `codegraph_explore`: `BackupsTab` (`frontend/src/pages/SettingsPage.tsx:1333`)
  SIGUE con el campo cron crudo (`cronExpression`, placeholder `0 0 3 * * ?`) — specs/051 no lo
  tocó. La simplificación a Frecuencia+Hora que hicimos en el prototipo (T07b de la feature 055)
  SÍ es una mejora genuina pendiente de portar, no duplicada.
- Decisión del usuario: portar SOLO estas piezas concretas (no rehacer specs/051 por encima, no
  tocar nada que ya esté resuelto ahí).

## Alcance de esta ronda

1. **Dashboard — diferenciación semántica de KPIs**: en `frontend/src/widgets/KpiWidget.tsx`,
   la KPI secundaria "Pendientes de revisión" ya tiene color condicional
   (`data.pendingCount > 0 ? 'var(--warn)' : ...`) — verificar si falta en alguna otra KPI
   secundaria y si el prototipo (`page-dashboard.jsx`) tiene una pieza equivalente sin portar
   (p.ej. "Posibles duplicados" en rojo/alerta).
2. **Dashboard — gráfico de evolución temporal**: comparar `TemporalEvolutionWidget`/su chart
   actual contra el `LineChart` del prototipo (`page-dashboard.jsx:344-421` — gradiente de área,
   sombra en la línea, solo 2 etiquetas numéricas destacadas en vez de todas, unidad de redondeo
   del eje Y escalada a la magnitud de `maxValue`). Portar lo que falte sin romper datos reales.
3. **Dashboard — donut de categorías**: confirmar si `DonutChart`/`CategoryBreakdownWidget` ya usa
   bien la paleta de 10 colores de `colors.ts` (puede que el problema fuera solo la muestra de
   datos de la demo, no el código) antes de tocar nada ahí.
4. **Dashboard — aportación vs gasto por miembro**: comparar `MemberSplitWidget` contra el
   prototipo (flecha + color semántico según signo del saldo, barras de progreso).
5. **Configuración → Backups**: reemplazar el campo cron crudo de `BackupsTab`
   (`frontend/src/pages/SettingsPage.tsx:1333`) por el mismo selector de Frecuencia+Hora validado
   en el prototipo (`page-settings.jsx`, función `buildCronExpression`), con el cron equivalente
   como detalle avanzado opcional.

## Fuera de alcance

- Cualquier cosa ya resuelta por specs/051 (afectar de nuevo `TicketDetailPage.tsx`/`.line-field`,
  estados vacíos, WCAG, responsive, tipografía Fraunces/Manrope).
- El reparto automático de `SplitBlock.tsx` — ya existe, no se toca.
- Cambios de backend/agente — esta ronda es solo `frontend/src/`.

## Verificación aplicable

- `cd frontend && npx tsc -b` (sin errores de tipos) y `npx eslint .` (sin errores nuevos).
- Dev server real (`npm run dev`, puerto 5173) + navegador real — captura antes/después, consola
  sin errores nuevos.
- No hay suite de tests dedicada para `frontend/` (`package.json` no define script `test`).

## Tareas

- [x] T01 — Builder: Dashboard. Verificado contra el prototipo con `codegraph_explore`: KPIs
      secundarias y donut de categorías ya estaban bien (no se tocaron — "Posibles duplicados"
      no tiene campo equivalente en `DashboardSummaryResponse`, sería funcionalidad nueva fuera
      de alcance; el "monocromo" del donut era la muestra de datos de la demo, no el código).
      Portado lo que faltaba genuinamente: `EvolutionChart.tsx` (sombra `drop-shadow` en el
      trazo + etiquetas numéricas solo en el punto actual y el pico histórico, mismo patrón que
      el prototipo) y `MemberSplitWidget.tsx` (flecha ↑/↓ junto al color semántico del saldo, que
      ya existía). `tsc -b`/`eslint` limpios. Verificado por el orquestador con `git diff` línea
      por línea — coincide exactamente con lo reportado por el Builder.
- [x] T02 — Builder: `BackupsTab`, selector Frecuencia+Hora. Port 1:1 de
      `buildCronExpression` del prototipo (tipado) + `parseCronExpression` nuevo (best-effort,
      3 patrones Quartz simples) para interpretar un cron ya guardado — si no coincide con
      ninguno, NO se inventa una equivalencia: se muestra Diario 03:00 en los controles con un
      aviso visible, y el cron real queda intacto en el detalle avanzado y se reenvía sin tocar
      si el usuario guarda sin interactuar con los controles. Verificado en vivo contra el stack
      local real (`mcp-gateway`+`agent`, InstanceId `VEJZ-WBF8`): round-trip guardar→recargar
      correcto para Diario/Semanal/Mensual, y el caso borde (cron complejo inyectado a mano en
      SQLite) se comporta como se diseñó. `tsc -b` limpio, `eslint` sin warnings nuevos (9
      preexistentes, confirmado con `git stash` antes/después). Verificado por el orquestador con
      `git diff` — coincide con lo reportado. Datos de prueba y procesos locales restaurados por
      el propio Builder al terminar.
