# 051 — Gauntlet de experiencia de producto (landing + app + sistema de diseño)

## Objetivo

Elevar GastosFamiliares (landing pública + app de gestión de gastos familiares) a un nivel de
ejecución visual y de UX competitivo (referencia: Mercury/Linear/Stripe para dirección visual y
precisión de producto, Monarch Money para UX financiera familiar), sin sacrificar claridad,
accesibilidad (WCAG 2.2 AA) ni rendimiento (Core Web Vitals) por espectacularidad. Protocolo:
BUILD → INSPECT → COMPARE → CRITIQUE → IMPROVE → REPEAT por área, sin número fijo de rondas,
seguido de un Gauntlet de integración y una auditoría adversarial final (con Critic de contexto
fresco y, para el diff de código, `/codex:adversarial-review`).

## Por qué (brief original del usuario)

Encargo explícito del usuario (verbatim conservado en el historial de la conversación): rediseño
completo autónomo, Lead Agent → Builders → Critics, inspección de artefactos reales (no solo
código), barra externa de referencias reales verificadas, sin interrupciones salvo bloqueo real.

## Barra externa (verificada por agente de investigación, WebSearch/WebFetch, 2026-10-25)

- **A. Landing/storytelling**: Mercury (mercury.com) — arco narrativo tesis→4 pilares→prueba
  social con cifras→features con microinteracción→cierre. Linear y Stripe como alternativas de
  "storytelling discreto".
- **B. Precisión de producto**: Stripe — números tabulares (`font-feature: tnum`) en toda cifra
  financiera, requisito de corrección objetivo. Linear — un solo color de acento con reglas
  estrictas, resto en escala de grises/opacidad.
- **C. UX financiera**: Monarch Money — dashboard único que responde "¿cómo estamos como
  familia?" (multi-usuario), el más alineado al dominio real. YNAB (presupuesto base cero,
  estado por categoría inmediato), Revolut (comparación vs. media 3 meses, proyección de cierre).
- **D. Estándares**: WCAG 2.2 AA como gate objetivo (criterios priorizados para datos financieros:
  1.4.3, 1.4.11, 1.3.1, 2.4.7, 2.4.11, 2.5.8, 3.3.2, 4.1.2, 1.4.10, 3.3.8). Core Web Vitals
  (LCP≤2.5s, INP≤200ms, CLS≤0.1). Heurísticas de Nielsen 1/2/3/4/6 priorizadas para finanzas.

## Inspección real del producto (agente de inspección + verificación directa del Lead Agent,
navegador real vía brave-devtools, backend .NET `:5159` + frontend Vite `:5173`)

### Routing
Landing (`LandingPage.tsx`) solo se sirve cuando `VITE_DEPLOY_TARGET==='worker' && !instanceId`
— inalcanzable en el flujo self-hosted real (mayoría de despliegues), que va directo a `/login`.
App protegida bajo `/*` con `Layout` (sidebar + topbar): dashboard, tickets(+detalle), catalogs,
banks, bank-imports(+review), reports(+5), settings(7 tabs).

### Hallazgo de máxima prioridad — edición/guardado de tickets (confirmado por el usuario, 3
reportes directos, verificado con evidencia de código en `frontend/src/pages/TicketDetailPage.tsx`)
1. El toggle "Editar"/"Hecho" de la cabecera (línea 696-697) solo hace
   `setEditingHeader(!editingHeader)` — no guarda. El guardado real (`handleSave`, línea 424-460)
   es un botón "Guardar" aparte en la barra superior (línea 561-562), sin relación visual con el
   toggle. Los botones "Ticket anterior/siguiente" navegan sin ningún guard de cambios sin
   guardar (sin `beforeunload`, sin `window.confirm` — confirmado, no existe en el archivo).
   **Riesgo real: pérdida silenciosa de datos.**
2. Las líneas del ticket (tabla "Líneas del ticket", línea 892+) son editables SIEMPRE, sin
   ningún gate — inconsistente con la cabecera, que sí lo tiene.
3. Los inputs de línea usan `border:none, background:transparent` (línea 896-905 y siguientes) —
   cero affordance visual de que son editables.
4. Los inputs de cabecera en modo edición (`HeaderField.tsx`, clase `.input`) usan
   `background: var(--bg-elev)` — el mismo token que usa `.card` (`styles.css:777` vs. `:812`).
   En modo oscuro son el mismo color exacto (`#232020`), diferenciados solo por un borde de 1px
   de bajo contraste (`#3d3631`). **Causa raíz confirmada de "no queda claro que se puede editar".**

Dirección de fix acordada con el usuario: modo "view" se mantiene como está; modo edición debe
leerse inequívocamente como editable (fondo/borde distintivos, no el mismo token que el
contenedor); las líneas deben tener el mismo gate view/edit que la cabecera (consistencia); el
guardado debe ser inequívoco — un único punto de guardado visible, con indicador de cambios sin
guardar y protección ante navegación con cambios pendientes.

### Dashboard (`/dashboard`, 1440 + 375 capturados)
4 KPI cards idénticas (mismo tamaño/peso, número en serif grande) sin jerarquía. 3 widget-cards
iguales debajo. Estados vacíos: texto gris centrado, sin ilustración ni CTA. Mobile: colapsa a
columna única correctamente, sin roturas.

### Tickets (`/tickets`, 1440 + 375)
Filtros fijos a la izquierda + tabla. Badges de estado consistentes con tokens de color. Mobile:
filtros se apilan ENCIMA de la tabla, ocupando toda la pantalla antes de llegar al contenido —
mala jerarquía de scroll.

### Settings (`/settings`, 1440 + 375) — la más reveladora
7 tabs horizontales + tabla de miembros. **Overflow horizontal confirmado por captura real a
375px** — tabs y tabla de miembros desbordan sin adaptación, columna "TELEGRAM" cortada. El
commit `5521e76` ("cierra overflow tablet del dashboard") NO cubrió Settings. Sin menú mobile
dedicado — el único control es el mismo icono de colapsar sidebar que en desktop; al colapsar,
el nav desaparece sin reemplazo.

### Tokens de diseño ya existentes (`styles.css:5-129`, reutilizar, no reinventar)
Paleta cálida (`--bg:#faf7f2`, acento terracota `--accent:#c5613a`), estados funcionales con par
color+bg (`--ok/--ok-bg`, etc.), tipografía ya distinguida `--font-sans:Manrope` /
`--font-display:Fraunces` / `--font-mono:JetBrains Mono` (infrautilizada fuera de KPIs y
landing), spacing `--s-1..--s-16`, radios `--r-sm..xl`, dark mode completo vía `[data-theme]`,
densidad configurable vía `[data-density]`.

### Gaps priorizados por impacto (agente de inspección + Lead Agent)
1. **Edición/guardado de tickets** (ver arriba) — máxima prioridad, confianza/control.
2. **Jerarquía visual plana generalizada** — dashboard/landing/settings: N cards del mismo peso,
   sin foco primario. Gap estructural de mayor impacto para el nivel "Awwwards".
3. **Overflow mobile sin resolver** en Settings (confirmado); sospecha fundada en Banks/
   Catalogs/BankImports/Reports (no auditadas aún).
4. **Sin navegación mobile dedicada** (drawer/hamburguesa).
5. **Landing desconectada del flujo real** — solo existe en build Worker; self-hosted (caso
   mayoritario) nunca la ve. Decidir su rol real en el journey antes de rediseñarla.
6. **Estados vacíos sin diseño propio** en toda la app.
7. **Tipografía display infrautilizada** fuera de KPIs/landing.
8. **Sistema de diseño compartido landing↔app** — consolidación transversal, se cierra al final.

## Alcance y tareas

- [x] **T01 (máxima prioridad)** — Rediseñar edición/guardado de `TicketDetailPage`: gate
  view/edit unificado (cabecera + líneas), affordance visual clara en modo edición, guardado
  inequívoco con indicador de cambios sin guardar y protección de navegación. Builder + Critic
  independiente (fricción, casos límite: guardar con error de red, split inválido al guardar,
  navegar entre tickets con cambios pendientes).

  **Implementado (Builder, 2026-10-25)** — `frontend/src/pages/TicketDetailPage.tsx`,
  `frontend/src/components/HeaderField.tsx`, `frontend/src/styles.css`:
  - Estado `editingHeader` renombrado a `editing`, único y compartido por cabecera y líneas.
    Las líneas del ticket (texto leído, artículo específico, genérico+Combobox+normalizar,
    cantidad, unidad, P.U., IVA, eliminar línea, "Añadir línea") ahora solo muestran inputs
    cuando `editing` es true; en modo vista muestran texto plano (antes eran inputs
    `border:none/background:transparent` siempre activos, sin gate).
  - Toggle local "Editar"/"Hecho" de la tarjeta de cabecera eliminado (no guardaba nada —
    causa raíz del hallazgo #1). Sustituido por un único control a nivel de página en la barra
    superior: fuera de edición muestra "Editar"; dentro de edición muestra "Cancelar" +
    "Guardar" (nunca ambos estados a la vez, nunca un botón "Guardar" activo sin estar en modo
    edición). "Guardar" llama a `handleSave` (sin cambios en el payload) y solo sale de modo
    edición si la petición tiene éxito; si falla, se queda en edición con el toast de error ya
    existente. "Cancelar" descarta cambios en memoria, resetea los refs de auto-match
    (`providerMatchedRef`/`articleMatchedRef`/`splitsInitializedRef`) y llama a `loadData()`
    para recargar los datos originales del servidor, sin tocar la API de guardado.
  - Affordance visual: nueva clase `.field-editing` (aplicada en `HeaderField.tsx` y a los
    `<select>`/`<input type="date">` de proveedor/local/fecha) y `.line-field` (líneas de la
    tabla) en `styles.css`. Ambas usan `background: var(--bg-sunken)` +
    `border-color: var(--accent)` — reutilizan tokens ya existentes (ninguno nuevo). Decisión
    de diseño: `--bg-sunken` por sí solo da ~1.16:1 de contraste frente a `--bg-elev` en ambos
    temas (paleta cálida deliberadamente de bajo contraste tonal) — insuficiente como única
    señal. El borde con `--accent` sí es la señal real: ~4.08:1 en modo claro y ~3.96:1 en modo
    oscuro contra `--bg-elev` (ratios de contraste WCAG calculados a mano sobre los hex de
    `styles.css:7-115`), por encima del mínimo 3:1 de WCAG 2.2 1.4.11 (contraste no textual).
    Verificado visualmente en navegador real (capturas en claro y oscuro): los inputs se leen
    inequívocamente como editables frente a la `.card` que los contiene en los dos temas.
    `.input`/`.select` globales (Settings, Catalogs, etc.) NO se tocaron — el cambio queda
    acotado a `TicketDetailPage`/`HeaderField`, dentro del allowed-edit-surface de T01.
  - Protección de navegación: `confirmPendingChanges()` (usa `window.confirm`, mismo patrón que
    `handleDelete` ya tenía) antes de "Ticket anterior"/"Ticket siguiente", antes de
    `handleDelete`, y antes del breadcrumb "Tickets" — este último interceptado con
    `onClickCapture` en un `<div>` que envuelve `<PageHeader/>`, ya que `PageHeader.tsx` renderiza
    el breadcrumb con un `onClick` propio sin hook de override y no está en el allowed-edit-surface
    de T01; se intercepta en fase de captura y se cancela con `preventDefault`/`stopPropagation`
    solo si el usuario declina el confirm. Sin `beforeunload` (fuera de alcance acordado).
  - Verificación: `npm run build` limpio (tsc + vite build). `npm run lint` limpio, 36 warnings
    preexistentes / 0 errores, sin warnings nuevos en los archivos tocados. Navegador real
    (brave-devtools, :5173 y :5159, login admin/admin123, ticket de prueba creado vía "Nuevo
    gasto manual"): capturas en claro y oscuro confirmando el borde de acento en cabecera y
    líneas; ciclo completo Editar→editar proveedor+nº ticket→Guardar→toast "Cambios
    guardados"→reload real→`GET /api/tickets/1` confirma `ticketNumber` persistido; guard de
    navegación verificado en ambas direcciones (breadcrumb "Tickets" en edición: declinar el
    confirm mantiene en la página y en modo edición; aceptar navega a `/tickets` y descarta el
    cambio sin guardar). Petición `PUT /api/tickets/1/review` inspeccionada directamente:
    payload enviado por el frontend es idéntico al que `handleSave` ya construía antes de T01
    (no se tocó su forma), confirmando que el mecanismo de guardado en sí no cambió de contrato.
  - **Hallazgo colateral, fuera de alcance de T01**: en esta misma verificación, `providerId`
    enviado en el `PUT /api/tickets/1/review` (`{"providerId":1,...}`, confirmado en el request
    real) no persistió tras recargar — el ticket volvió a mostrar "Proveedor: —". El payload
    del frontend es correcto (sin cambios de T01); el comportamiento se origina en el backend
    .NET o en una regla de negocio no documentada para tickets de tipo "Gasto manual". No se
    investigó más a fondo por estar fuera del allowed-edit-surface de esta tarea (backend .NET,
    no `TicketDetailPage.tsx`/`HeaderField.tsx`/`styles.css`); queda para una tarea aparte si el
    usuario lo prioriza.
  - **Bloqueo de entorno, no de T01**: durante la verificación se confirmó un bug ya existente y
    ya commiteado en esta rama (commit `d69b1571`, "feat(frontend): sirve la landing desde el
    control-plane en cualquier build", 2026-10-25 11:41, autoría `my-user`, archivo
    `frontend/src/App.tsx`) que hace que **cualquier** recarga completa de página en modo
    self-hosted (sin prefijo `/<InstanceId>/` en la URL) muestre siempre la Landing pública en
    lugar de `/login`/la app — afecta a `/login` también, no solo a rutas protegidas. Confirmado
    determinista en `:5173` y `:5159` con build fresco (`npm run build`), no es un problema de
    caché. No se tocó `App.tsx` (fuera del allowed-edit-surface de T01): se verificó con un
    parche local temporal (`if (false && !instanceId)`) revertido con `git checkout --` antes de
    cualquier commit — `git diff frontend/src/App.tsx` confirma que el archivo quedó intacto.
    Este bug bloquea el acceso self-hosted normal del producto y debería priorizarse pronto,
    pero es ajeno al mecanismo de edición/guardado de T01.
- [x] **T02 (parcial — solo Dashboard, landing/settings quedan para T04/T03)** — Jerarquía
  visual del Dashboard: introducir foco primario, romper el patrón "N cards iguales".

  **Implementado (Builder, 2026-10-25)** — `frontend/src/pages/DashboardPage.tsx`,
  `frontend/src/widgets/KpiWidget.tsx`, `frontend/src/styles.css`:
  - **Jerarquía de KPIs** (Stripe/Mercury: la cifra que el usuario quiere ver primero).
    `KpiWidget` pasa de 4 cards `.kpi-grid` idénticas a una métrica primaria en `.kpi-hero`
    ("Gasto del periodo", valor a 42px/600 vía `.kpi-hero-value`, label normal sin cambios)
    seguida de una fila compacta `.kpi-row` con las 3 KPIs secundarias en cards `.kpi--sm`
    (valor a 18px vía `.kpi-value`, antes 28px). Reutiliza `--font-display` (Fraunces) ya
    existente en ambas escalas — ningún token nuevo. Skeleton de carga actualizado para
    anticipar la misma forma (hero + 3 minis) y evitar layout shift.
  - **Número tabular (Stripe)**: auditado el código — ya existía `.tabular`
    (`styles.css:1432`, infrautilizada) y `.td-numeric` (`:1039-1042`, lo aplica a toda celda
    numérica de tabla) con `font-variant-numeric: tabular-nums`. En el Dashboard faltaba en
    `.kpi-value` (28px/18px), `.top-products-qty`, `.top-products-amount`,
    `.top-products-rank` y `.pending-ticket-amount` — añadido directamente a esas reglas
    (mismo patrón que `.td-numeric`, consolidado en CSS en vez de inline, consistente con el
    resto del dashboard: `MemberSplitWidget`, `DonutChart`, `EvolutionChart` ya usaban
    `fontVariantNumeric: 'tabular-nums'` inline y se dejaron intactos — no rotos, no
    forzados a refactor fuera de alcance). Resultado: toda cifra monetaria/numérica visible
    en `/dashboard` usa tabular-nums, sin inconsistencia.
  - **Un solo acento, reservado a lo que importa (Linear/Mercury)**: nueva clase
    `.widget-priority` (borde izquierdo 3px + título en `--accent`, sin sombras/gradients
    nuevos) aplicada solo al widget "Tickets Pendientes" y solo cuando
    `data.pendingCount > 0` (prop `priority` en `SortableWidget`,
    `DashboardPage.tsx`) — dato concreto, no decoración permanente; verificado en
    navegador que desaparece cuando no hay pendientes y aparece al crear un ticket
    pendiente real. El resto de widgets secundarios (Por Categoría, Aportación vs Gasto,
    Top Productos) no se tocaron a fondo; Evolución Temporal ya tenía prioridad de espacio
    preexistente (`WIDGET_SPANS.temporalEvolution = 4`, ancho completo) — no se modificó.
  - Drag-and-drop (`@dnd-kit`) verificado intacto: modo "Personalizar" muestra drag-handle
    (⠿) y botón eliminar en todos los widgets, incluido el priorizado; `.widget-priority`
    coexiste con `.widget-editing`/`dashboard-grid--editing` sin romper el layout.
  - Verificación: `npx tsc -b` limpio. `npm run lint`: 36 warnings / 0 errores (mismo
    baseline que T01, sin warnings nuevos en los archivos tocados). Navegador real
    (brave-devtools, stack Rust real `:8090`/agent/`:5173`, login admin/admin123, instancia
    `CK8B-HJG2`): capturas en 1440px (claro y oscuro) y 375px con un gasto manual real
    creado (`1234,56 €`, Pendiente) — jerarquía hero/fila secundaria confirmada visualmente
    en ambos temas, acento del widget de pendientes visible y coherente en claro/oscuro,
    mobile colapsa a una columna sin overflow ni roturas. Los 3 procesos (mcp-gateway,
    agent, frontend) se pararon al terminar.
  - **Fuera de alcance de T02, no tocado**: landing y Settings (quedan para T03/T04 según
    el documento); el resto de widgets secundarios no recibió rediseño a fondo, solo se
    rompió el patrón "todos iguales" vía el widget priorizado + el ancho ya existente de
    Evolución Temporal, tal como pedía el alcance de esta tarea ("no hace falta rediseñar
    cada uno a fondo").
  - **Hallazgo colateral, fuera de alcance**: en la captura mobile (375px, modo claro) el
    eje Y de `EvolutionChart` (`frontend/src/components/EvolutionChart.tsx`, no tocado —
    fuera del allowed-edit-surface de T02) recorta la etiqueta superior ("1234,56 €" se ve
    como "234,56 €"). No se investigó ni se arregló; queda para una tarea de responsive si
    se prioriza (posible solapamiento con T03).
- [x] **T03** — Auditoría + fix responsive completo: Settings (overflow confirmado) + Banks/
  Catalogs/BankImports/Reports (sin auditar). Navegación mobile dedicada.

  **Implementado (Builder, 2026-10-25)** — `frontend/src/pages/SettingsPage.tsx`,
  `frontend/src/pages/BankImportsPage.tsx`, `frontend/src/components/Layout.tsx`,
  `frontend/src/components/EvolutionChart.tsx`, `frontend/src/styles.css`. Entorno real: stack
  Rust (`mcp-gateway` `:8090` + `agent` con instancia `78QG-KA0Q`, `admin`/`admin123`) +
  `frontend` `:5173`, capturas con `mcp__brave-devtools__*` en 320/375/390/768/1024/1280/1440px,
  comparando `scrollWidth` vs `clientWidth` en cada ancho (diff 0 salvo overflow deliberado y
  documentado). Datos de prueba creados: banco+cuenta ("Banco Test T03"), miembro admin con
  Telegram, ticket manual (1234,56 €) para poblar tablas/gráficos con contenido real.

  - **Settings (caso confirmado)** — a 375px la tabla de Miembros (7 columnas, incluida
    "Telegram") ya hacía scroll horizontal interno dentro de `.table-wrap`/`.tab-bar`
    (`overflow-x:auto`, patrón de specs/050 T07-fix-3) — no rompía la página (`document`
    diff:0), pero dejaba "Telegram"/"Permisos" fuera de la vista inicial por defecto, que es
    el problema real reportado ("columna TELEGRAM cortada"). Fix: nueva clase opt-in
    `.table--stack-mobile` (`styles.css`) que colapsa cada fila a una tarjeta apilada
    (`data-label` por `<td>`, vía `::before`) bajo 640px — todas las columnas visibles sin
    scroll, aplicada solo a la tabla de Miembros (el caso confirmado prioritario; el resto de
    tablas de Settings —Gastos periódicos, Backups— se dejan con el patrón de scroll existente,
    ya funcional, sin rediseño a fondo). Verificado con captura real en los 7 anchos: tarjetas
    apiladas 320-375-390px, tabla normal con scroll interno 768-1024px, tabla completa sin
    scroll 1280-1440px. El resto de pestañas de Settings (Telegram bot, Ajustes generales,
    Backups, Prompts MCP, EntitlementHub) verificadas limpias (diff:0) en los 7 anchos sin
    cambios necesarios.
  - **Banks, Catalogs, Reports (listado + detalle)** — auditadas en los 7 anchos, **ya estaban
    limpias** (diff:0), sin cambios. Todas usan el patrón `.table-wrap`/`.table` o grids de
    tarjetas ya responsive.
  - **BankImportsPage — overflow real confirmado y arreglado**: la tabla de importaciones
    (8 columnas: Archivo/Banco/Cuenta/Fecha/Registros/Estado + 2 de acciones) usaba
    `className="data-table"` (clase sin ninguna regla CSS — no existe `.data-table` en
    `styles.css`) con `width:'100%'` inline y **sin** envolver en `.table-wrap`, a diferencia de
    cada otra tabla del repo. Verificado estructuralmente inyectando una fila realista vía DOM
    (el entorno no tenía forma de generar una importación real sin IA de formato de extracto
    configurada — bloqueo documentado en commit `248f0b6`): confirmó overflow de página real a
    375/320px. Fix: envuelta en `.table-wrap` + clase `.table` (mismo patrón que el resto del
    repo). Verificado diff:0 en 320/375/768/1440px tras el fix.
  - **`.toolbar` — overflow real confirmado y arreglado**: la barra de selección de
    `BankStatementReviewPage` (4 botones + spacer + "Confirmar importación (N)") no tenía
    `flex-wrap`, igual que el resto de usos de `.toolbar` en el repo. Verificado inyectando el
    contenido real vía DOM en 375px: `scrollWidth:545` vs `clientWidth:375` (170px de overflow
    real de página, no solo visual). Fix global en `styles.css`: `.toolbar` gana
    `flex-wrap:wrap` bajo `max-width:640px` (mismo patrón que `.page-header`), con
    `.toolbar-spacer` a `flex:1 1 100%` para que el botón primario caiga a su propia fila.
    Verificado diff:0 en 320/375px tras el fix; sin cambios visuales en 768px+ (la regla solo
    aplica bajo 640px). Beneficia también a `GastosPeriodicosTab` (Settings) y cualquier otro
    uso de `.toolbar` en el repo.
  - **Hallazgo colateral de T02 — `EvolutionChart` (eje Y recorta la cifra superior)**:
    confirmado y arreglado. Causa raíz real (no era responsive/CSS, era un bug del propio SVG):
    las etiquetas del eje Y se dibujan con `textAnchor="end"` en `x = padding.left - 6 = 44`
    dentro de un `viewBox` fijo de `0 0 500 200` — para una cifra de 4 dígitos
    ("1.234,56 €", ~11 caracteres) el texto se extiende más allá de `x=0` y el SVG la recorta
    contra el borde izquierdo del `viewBox` (comportamiento por defecto, no depende del ancho
    de renderizado real — reproducible en cualquier viewport con esos datos, no solo mobile).
    Fix en `EvolutionChart.tsx`: `leftPadding` ahora se calcula dinámicamente a partir de la
    longitud del label más largo entre los ticks del eje Y (`maxLabelLen * 6 + 16`, con el
    `padding.left=50` original como mínimo), en vez de usar el valor fijo. Verificado en
    navegador real (dashboard, 375px, con el ticket de prueba de 1234,56 €): la cifra superior
    se lee completa ("1234,56 €"), sin recorte. También corrige el mismo defecto en cualquier
    otro consumidor de `EvolutionChart` (p. ej. `reports/EvolucionTemporalReport.tsx`).
  - **Hallazgo colateral nuevo — Dashboard, `grid-column: span N` no se clampaba bajo
    `grid-template-columns: 1fr`/`repeat(4,1fr)` (mismo patrón ya documentado en
    specs/050/051 para este mismo archivo)**: durante la verificación del fix de
    `EvolutionChart` se detectó overflow de página real en `/dashboard` a 375px
    (`scrollWidth:430` vs `clientWidth:375`, 55px) — el único track de
    `.dashboard-grid` resolvía a `401.875px` de ancho mínimo dentro de un contenedor de
    319px, porque `1fr`/`repeat(4,1fr)` no limitan el track al espacio disponible, solo a su
    contenido mínimo. Fix en `styles.css`: `grid-template-columns: repeat(4, minmax(0, 1fr))`
    (regla base) y `minmax(0, 1fr)` en el bloque `@media (max-width:768px)` que colapsa a una
    columna; además `min-width:0` en `.widget` para que el flex interno pueda encogerse.
    Verificado diff:0 en 320/375/768px tras el fix (antes: 55px de overflow a 375px, confirmado
    con captura real que mostraba la tarjeta de KPIs y el widget de pendientes cortados en el
    borde derecho).
  - **Hallazgo colateral sin arreglar, fuera del allowed-edit-surface de T03**: a 1024px
    (únicamente ese ancho — 768px y 1280/1440px verificados limpios) el Dashboard sigue
    teniendo un overflow residual pequeño (`scrollWidth:1024` vs `clientWidth:1014`, 10px),
    originado dentro del widget "Aportación vs Gasto" (una fila flex con `white-space`/ancho
    que no se encoge a su columna en ese ancho concreto, no relacionado con el fix de
    `grid-template-columns` de arriba). `frontend/src/widgets/*.tsx` no está en el
    allowed-edit-surface de esta tarea, así que no se tocó; se investigó `scrollbar-gutter:
    stable` en `html` como posible fix (no fue efectivo, se revirtió) antes de concluir que el
    origen real es el contenido interno del widget, no el layout de la grid. Queda para una
    tarea de responsive/dashboard si se prioriza.
  - **Navegación mobile (gap confirmado → arreglado)**: ya existía un patrón base de drawer
    off-canvas en `Layout.tsx`/`styles.css` (de un commit previo de specs/050, `763eb20`) —
    el mismo botón "Colapsar sidebar" abre el sidebar como overlay con backdrop bajo 640px en
    vez de modo icon-only. Lo que faltaba (confirmado con captura real) era el cierre al
    navegar: tocar un ítem de navegación con el drawer abierto dejaba el overlay cubriendo la
    página recién navegada. Fix: `Sidebar` recibe una prop `onNavigate` (callback
    `closeMobileDrawer` de `Layout`, no un `useEffect` sobre la ruta — ese patrón dispara el
    lint `react-hooks/set-state-in-effect` y habría sumado un warning nuevo) y la invoca desde
    `handleGroupClick` (grupos con navegación directa), el logo de marca y cada `NavLink` hijo;
    `closeMobileDrawer` solo actúa bajo `window.matchMedia('(max-width:640px)')`, así que en
    desktop/tablet el modo icon-only (`collapsed`) sigue intacto entre navegaciones (verificado:
    togglear a icon-only en 1440px y navegar por la SPA no lo resetea). Verificado en navegador
    real en 375px: abrir el drawer, navegar a Configuración (clic en grupo) y a Gastos
    periódicos (clic en hijo) cierran el drawer en ambos casos; clic en el backdrop también
    cierra. No se usa `Drawer.tsx` (el componente Radix existente) para este patrón — es
    navegación de sidebar, no un formulario modal; se dejó intacto, sin cambios.
  - Verificación: `npx tsc -b` limpio. `npm run lint`: 36 warnings / 0 errores — mismo baseline
    que T01/T02, sin warnings nuevos (el callback `onNavigate` en vez de un `useEffect` fue
    deliberado para evitar sumar un warning de `react-hooks/set-state-in-effect`). Los 3
    procesos (mcp-gateway, agent, frontend) se pararon al terminar.
- [x] **T04** — Rol de la landing en el journey real (self-hosted vs. worker) + rediseño con
  barra de Mercury/Linear/Stripe. Decisión de producto: ¿se sirve también en self-hosted?

  **Implementado (Builder, 2026-10-25)** — `frontend/src/pages/LandingPage.tsx`,
  `frontend/src/styles.css`. Rol de la landing: ya resuelto fuera de esta tarea — specs/052 T01
  la sirve en la raíz `/` tanto en self-hosted como en worker (verificado de nuevo en esta
  sesión navegando a `localhost:5173/` sin prefijo de instancia, con `mcp-gateway` real en
  `:8090`), así que esta tarea se centró en el rediseño con la barra Mercury.
  - **Arco narrativo (Mercury: tesis→pilares→prueba→features→CTA)**: nueva sección "Pilares"
    (id `pilares`, entre el Hero y "Qué es") con 4 afirmaciones concretas — "En tu ordenador",
    "Cifrado de extremo a extremo", "~77 herramientas MCP", "Eliges tú la IA" — cada una con
    numeral en `--font-display` + divisor superior (sin fondo/borde/sombra de card, deliberadamente
    distinto al bento de abajo). Las 4 no son afirmaciones nuevas: son literalmente las mismas
    frases ya verificadas y presentes más abajo en "Qué es"/"Tus datos" (local), "Cómo
    funciona"/backups (cifrado), "MCP" (~77 herramientas, dato ya existente en el código) y
    "Modelos de IA" (elección de proveedor) — solo se adelantan y se les da peso tipográfico
    propio. "Qué es" (grid de 4 feature-groups con hover `translateY`+sombra, ya existente) queda
    como el bloque de "features con microinteracción" de la barra Mercury, sin tocar.
  - **Prueba técnica verificable, no inventada**: se descartó explícitamente añadir cifras de
    usuarios/empresas (el producto es self-hosted sin telemetría — habría sido deshonesto, regla
    explícita del gauntlet). En su lugar, la sección "Qué no está implementado todavía" (ya
    existente, con los mismos 2 ítems reales, sin tocar) se reencuadra explícitamente como la
    prueba de confianza del producto: kicker "Estado del proyecto" → "Por qué puedes confiar en
    esta página"; subtítulo nuevo conecta la honestidad de la sección con la credibilidad del
    resto de la página ("Cualquier producto puede prometer que lo hace todo. Esta sección es la
    prueba de que esta página no lo hace…"). Ningún dato de la sección se modificó.
  - **Corrección de honestidad encontrada durante la verificación (no estaba en el diagnóstico
    original)**: el subtítulo de esa misma sección afirmaba "El proyecto está en migración activa
    de un sistema .NET a un agente en Rust — no todo se ha portado aún", pero `git log`/`fd`
    confirman que el retiro de .NET ya se cerró en esta misma rama (commits `f49630a`/`f258eed`,
    cerrado en `e0148e1`, specs/052 T03) — solo queda `tools/QueryDb.csproj`, una herramienta
    .NET independiente documentada como fuera de alcance, no el backend. La claim estaba
    desactualizada (ya no hay "migración activa"); corregida para no mencionar un estado ya
    superado, en vez de borrarla sin verificar (regla explícita de esta tarea).
  - **El `l-subnav` de 13(14) anclas — gap de máxima prioridad del diagnóstico —
    eliminado de la navegación principal**: la barra sticky de 14 anclas en pill (competía
    visualmente con el hero, debajo del `l-topnav` ya sticky) se quitó por completo del JSX y su
    CSS (`l-subnav-wrap`/`l-subnav`) se borró (dead code, nada la usa ya). El `l-topnav` principal
    se queda tal cual estaba (4 enlaces: Producto/Modelos de IA/Instalación/FAQ — ya tenía el peso
    correcto, no se tocó). Las 14 anclas no desaparecen: se trasladaron al footer, en una nueva
    `<nav className="l-footer-sitemap">` de texto pequeño (12.5px) y color apagado (`--ink-4`),
    sin pill/sticky — accesibles pero sin competir por atención, tal como pedía la tarea.
  - **Jerarquía tipográfica real (T02 aplicado a la landing)**: la landing tenía los 13 `<h2
    className="l-section-title">` a 44px exactos, sin diferencia entre narrativa primaria y
    contenido de referencia — el mismo "todo al mismo peso" ya corregido en el Dashboard. Nueva
    clase modificadora `.l-section-title--sub` (29px desktop / 23px mobile, mismo
    `--font-display`) aplicada a los 11 h2 de secciones de referencia/profundidad (Modelos de IA,
    MCP, Extractos bancarios, Cómo funciona, Instalación, Tus datos, Configuración inicial,
    Parámetros, Varias instancias, Copias de seguridad, FAQ); se dejaron a tamaño completo (44px)
    solo "Qué es" (features) y "Qué no está implementado" (prueba/confianza), además del Hero
    (72px, sin tocar) — igual que T02 diferenció KPI primario de secundarios en vez de dejarlos
    todos iguales.
  - **Tokens reutilizados, ninguno nuevo**: `--accent`, `--font-display`, `--ink-1/2/3/4`,
    `--line`/`--line-strong`, spacing en valores ya usados en el resto del fichero (20-32px). Sin
    gradients/glassmorphism/colores nuevos — los pilares usan solo tipografía + un borde superior
    de 2px, igual de austero que el resto del sistema de diseño.
  - Verificación: `npx tsc -b` limpio. `npm run lint`: 36 warnings / 0 errores — mismo baseline
    que T01/T02/T03, sin warnings nuevos. Navegador real (brave-devtools, `mcp-gateway` real en
    `:8090` + `frontend` `:5173`, sin instancia): capturas 1440px y 375px, claro y oscuro,
    confirmando el nuevo arco narrativo (pilares tras el hero, jerarquía de título visible entre
    "Qué es" a 44px y "Modelos de IA" a 29px, footer-sitemap legible y envolviendo en mobile sin
    overflow — `scrollWidth`/`clientWidth` idénticos a 375px en todo el recorrido, incluida la
    sección de pilares). Los 2 procesos (`mcp-gateway`, `frontend`) se pararon al terminar.
  - **Fuera de alcance de T04, no tocado**: el resto de secciones de referencia (Instalación,
    Parámetros, Varias instancias, etc.) no recibió rediseño de contenido/layout, solo el ajuste
    de peso tipográfico del título — su contenido ya estaba auditado y limpio de overflow por T03.
- [x] **T05** — Estados vacíos con diseño propio (onboarding, CTA, no solo texto gris).
- [x] **T06** — Sistema tipográfico: explotar `Fraunces`/`Manrope` con jerarquía de escala real.
- [x] **T07** — Consolidación del sistema de diseño compartido (tokens, componentes, landing↔app
  coherente) — transversal, al cierre de T01-T06.
- [x] **T08** — Accesibilidad WCAG 2.2 AA (criterios D de la barra) — continuo, verificado por
  área y al cierre.
- [x] **T09** — Rendimiento / Core Web Vitals — continuo, verificado por área y al cierre.
- [x] **T10** — Gauntlet de integración (sección 13 del brief): Critic de contexto fresco,
  recorrido landing→app→tareas financieras→responsive end-to-end.

  **Veredicto del Critic (contexto fresco, 2026-10-25)**: recorrido end-to-end completo
  (landing→login→Dashboard→edición/guardado de ticket→Settings→informes→responsive) —
  **PASS WITH MINOR NOTES**. 2 hallazgos bloqueantes, 2 menores diferidos.

  **Hallazgo 1 (bloqueante) — "Invalid Date" en "Recibido por Telegram" — corregido.**
  Causa raíz confirmada por el Lead Agent por inspección directa de código (sin
  re-diagnosticar): `agent/src/domain/tickets.rs:520` inserta `received_date` vía
  `CURRENT_TIMESTAMP` de SQLite, que produce un timestamp separado por espacio
  (`"2026-10-25 14:29:00"`, sin `T`, sin sufijo de zona). Las 4 páginas/widgets con
  `formatDate`/`formatTime` locales (no hay utilidad compartida, cada archivo tiene su
  propia copia) asumían "sin `T` ⇒ fecha sin hora" y le añadían `'T00:00:00'` de nuevo,
  produciendo `"2026-10-25 14:29:00T00:00:00"` → `Invalid Date`. `formatTime` no tenía el
  bug (pasaba el string crudo a `new Date()`, que Chrome/V8 parseaba de forma permisiva
  por suerte, no por corrección).
  - **Fix**: normalización `normalizeTimestamp()` añadida como copia local idéntica en
    los 4 archivos (sin consolidar en una utilidad compartida — fuera de alcance de este
    fix, decisión explícita del encargo): si el string contiene `T`, se usa tal cual; si
    contiene `:` (hora sin `T`), se sustituye el primer espacio por `T`; si no, se añade
    `'T00:00:00'` (fecha genuina sin hora). Aplicada a `formatDate` y `formatTime` en
    `frontend/src/pages/TicketDetailPage.tsx` (donde se observó el bug en vivo,
    `ticket.receivedDate` en la línea "Recibido por Telegram"), `frontend/src/pages/
    TicketsPage.tsx` (su `formatDate` no usaba `new Date()` — partía el string manualmente
    con `.split('-')` — se adaptó para normalizar primero y extraer la parte de fecha,
    defensivo ante un futuro uso con datetime), `frontend/src/pages/
    BankStatementReviewPage.tsx` y `frontend/src/widgets/PendingTicketsWidget.tsx`.
  - **Antes/después (reproducido en navegador real sin revertir el fix, usando el
    timestamp real del ticket de prueba vía `evaluate_script` con la lógica pre-fix vs.
    post-fix)**: `raw = "2026-10-25 14:29:00"` → antes: `"Invalid Date"`, después:
    `"25 oct 2026"`. Verificado en vivo en `/tickets/1` (ticket con `receivedDate`
    poblado, stack real `mcp-gateway:8090` + `agent` instancia `VEJZ-WBF8` +
    `frontend:5173`): la línea bajo la imagen del recibo muestra **"Recibido por
    Telegram el 25 oct 2026 a las 14:29"** (captura de pantalla tomada, fecha real, no
    "Invalid Date").
  - No se tocó `agent/src/domain/tickets.rs` (fuera del allowed-edit-surface,
    decisión explícita del encargo: cambiar el formato de timestamp en el backend
    arriesga romper otros consumidores de esa columna; normalizar en el parser del
    frontend es el fix seguro y acotado).

  **Hallazgo 2 (bloqueante) — filas de tabla seleccionables solo con ratón, sin acceso
  por teclado/lector de pantalla (WCAG 2.1.1/4.1.2) — corregido.** Confirmado en vivo por
  el Critic en `TicketsPage.tsx` (`/tickets`): cada fila era un `<tr className=
  "selectable" onClick={...}>` plano, sin `role`, sin `tabIndex`, invisible en el árbol
  de accesibilidad como elemento interactivo. El mismo patrón `.selectable` se repetía
  en 8 lugares de 4 archivos — corregidos los 8 de forma idéntica (mismo defecto raíz, la
  barra WCAG de T08 aplica a toda la app, no solo a Tickets):
  `frontend/src/pages/TicketsPage.tsx` (1), `frontend/src/pages/BanksPage.tsx` (2),
  `frontend/src/pages/SettingsPage.tsx` (3: Miembros, Gastos periódicos, Prompts MCP),
  `frontend/src/pages/CatalogsPage.tsx` (1).
  - **Fix**: cada `<tr>` gana `role="button"`, `tabIndex={0}` y
    `onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault();
    handleSelect(); } }}`, reutilizando la misma referencia de función ya cableada a
    `onClick` (variable local `handleSelect`, no lógica duplicada) — en los `.map()` con
    retorno implícito (`row => (<tr>...)`) se convirtió a cuerpo de bloque
    (`row => { const handleSelect = ...; return (<tr>...); }`) para poder declarar la
    referencia compartida; en los que ya tenían cuerpo de bloque solo se añadió la
    constante y se actualizó la etiqueta `<tr>`.
  - **`styles.css` — comprobado en vivo, no asumido**: la regla compartida
    `:focus-visible` de T08 (`styles.css:824-830`) listaba `.nav-item`, `.nav-child`,
    `.btn`, `.tab` — no `tr.selectable`, así que las filas habrían quedado alcanzables
    por Tab pero sin anillo de foco visible. Añadido `.table tbody tr.selectable:
    focus-visible` al selector compartido (mismo `outline: 2px solid var(--accent);
    outline-offset: 2px;`, ningún token nuevo, mismos ratios de contraste ya
    verificados por T08 en ambos temas).
  - **Verificado en navegador real** (brave-devtools, stack Rust `mcp-gateway:8090` +
    `agent` instancia `VEJZ-WBF8` + `frontend:5173`, login `admin`/`admin123`):
    - `/tickets`: snapshot de accesibilidad confirma la fila como `button` (antes:
      sin rol). `Tab` desde "Limpiar filtros" llega directamente a la fila
      (`document.activeElement` → `TR.selectable`, `role=button`); captura de pantalla
      confirma el anillo de foco terracota visible; `Enter` navega a `/tickets/1`
      (mismo destino que el click de ratón).
    - Spot-check en una segunda tabla corregida (`Settings` → Miembros y unidad
      familiar): snapshot confirma la fila como `button`; `Tab` desde el botón "Nuevo
      miembro" llega a la fila (`TR.selectable`, `role=button`); captura confirma el
      anillo de foco visible; `Enter` abre el drawer "Editar miembro" (mismo
      comportamiento que el click de ratón).
    - Sin errores de consola nuevos (único warning presente: `Missing Description...
      DialogContent`, preexistente de Radix, no relacionado con este fix).

  **Diferido explícitamente, documentado, no arreglado** (ambos hallazgos menores del
  veredicto del Critic):
  - **Filtros de Tickets expandidos por defecto en mobile (375px)** — entierran la tabla
    bajo los filtros. Menor: el toggle "Mostrar/Ocultar filtros" ya existente funciona
    correctamente; es un toque extra de scroll, no un callejón sin salida. Diferido.
  - **La landing no tiene variante de modo oscuro** — menor/probablemente intencional:
    página de marketing que mantiene un tono de marca cálido/claro consistente con
    independencia del tema del SO del visitante; el modo oscuro de la app sí funciona
    correctamente. Diferido, sin añadir un toggle ahora.

  **Verificación completa**: `npx tsc -b` limpio. `npm run lint`: 36 warnings / 0
  errores — mismo baseline que T01-T09, sin warnings nuevos en los archivos tocados.
  `npm run build`: éxito (`vite build --mode worker`, sin errores, bundle principal y
  32 chunks sin cambios de tamaño relevantes — el fix es puramente de lógica JS/CSS, no
  de bundling). El build escribe en `mcp-gateway/public/` según la configuración de
  Vite (`outDir`); esos ficheros quedaron modificados en el árbol de trabajo tras
  ejecutar `npm run build` como pedía la verificación, pero **no se añadieron al commit**
  (fuera del allowed-edit-surface de T10, re-sincronizar `mcp-gateway/public/` es tarea
  del Lead Agent, no de este fix). Los 3 procesos (`mcp-gateway`, `agent`, `frontend`) se
  pararon limpiamente al terminar (confirmado con `pgrep`, sin procesos residuales).
  **T10: implementado y verificado** (ver hash del commit en el historial de la rama).
- [x] **T11** — Auditoría adversarial final (sección 14): Critic independiente + `/codex:
  adversarial-review` sobre el diff completo de la rama. Backend (crecimiento de memoria sin
  límite en sesiones OAuth no autenticadas) corregido y verificado — ver entrada de Progreso
  de 2026-10-25 "Hallazgo de seguridad/estabilidad de T11". Frontend (recorrido final de
  producto con Critic de contexto fresco, 3 hallazgos: guardia de navegación incompleta,
  `ErrorBoundary` ausente en el code-splitting de rutas, foco/tab-order roto en `Combobox`)
  corregido y verificado — ver entrada de Progreso de 2026-10-25 "T11 (pase de corrección
  frontend) cerrado".

## Progreso

- 2026-10-25: Documento creado tras completar inspección real (agente de inspección) + barra
  externa (agente de investigación) + hallazgo directo del Lead Agent en `TicketDetailPage`
  (confirmado por el usuario con 2 reportes adicionales de usabilidad). Arranca T01.
- 2026-10-25: T01 cerrado (edición/guardado de tickets). T02 cerrado para Dashboard
  (jerarquía visual KPI primaria/secundaria + tabular-nums consistente + acento reservado
  al widget de pendientes, data-driven); landing y Settings quedan para T04/T03.
- 2026-10-25: T03 cerrado (auditoría + fix responsive + navegación mobile). Settings (tabla de
  Miembros) y BankImportsPage (tabla sin `.table-wrap`) tenían overflow real, arreglados;
  Banks/Catalogs/Reports ya estaban limpios. `.toolbar` (usado por
  `BankStatementReviewPage` y otros) ganó `flex-wrap` bajo 640px tras confirmar 170px de
  overflow real. Hallazgo colateral de T02 (`EvolutionChart` recorta el eje Y) arreglado:
  causa real era un bug de `viewBox` del SVG, no CSS responsive. Hallazgo colateral nuevo
  (Dashboard, mismo patrón `grid-column: span N` no clampado de specs/050/051) detectado y
  arreglado a 320-768px; queda un residual de 10px a 1024px exacto dentro de un widget fuera
  del allowed-edit-surface, documentado para tarea futura. Navegación mobile: ya existía el
  drawer off-canvas (specs/050), faltaba el cierre al navegar — arreglado vía callback
  `onNavigate` (no `useEffect`, para no sumar warnings de lint). `npx tsc -b` limpio, lint en
  baseline (36/0).
- 2026-10-25: T04 cerrado (rediseño de la landing con barra Mercury). Arco narrativo
  hero→pilares(4)→"Qué es"(features)→prueba de confianza reencuadrada→CTA; subnav de 14 anclas
  eliminado de la navegación principal (movido al footer, bajo peso); jerarquía tipográfica real
  entre secciones narrativas (44px) y de referencia (29px, nueva `.l-section-title--sub`).
  Corrección de honestidad encontrada en la verificación: el subtítulo de "Qué no está
  implementado" hablaba de una "migración activa" a .NET ya cerrada en esta rama (specs/052 T03)
  — corregido. `npx tsc -b` limpio, lint en baseline (36/0).
- 2026-10-25: Critic independiente (contexto fresco, navegó GastosFamiliares real + mercury.com,
  auditó honestidad contra el código) dio **FAIL** inicial a T04: cifra "~77 herramientas MCP"
  desactualizada (heredada de specs/037, hace dos meses — recontado contra
  `mcp-gateway/bin/mcp-server/src/tools.rs`: 106 hoy, no 77) y `.l-footer-sitemap a` con
  `--ink-4` fallando WCAG 1.4.3 (~2.37:1 claro / ~2.95:1 oscuro, umbral 4.5:1 — es navegación
  real, no decoración). Ambos corregidos (commit `94863c3`): cifra actualizada a ~106 en los 3
  sitios, color pasado a `--ink-2` (contraste holgado en los dos temas). Resto de T04 (arco
  narrativo, jerarquía tipográfica verificable en el DOM, eliminación real del subnav, responsive
  limpio en 4 combinaciones, claims de cifrado/proveedores de IA verificadas) confirmado **PASS**
  por el Critic sin necesitar retrabajo. Gap no bloqueante señalado para una iteración futura (no
  T04, no urgente): la sección "Qué es" usa iconos SVG genéricos en vez de capturas reales de la
  app (Mercury sí muestra su UI real en cada feature) — candidato para cuando T07 (consolidación
  del sistema de diseño) tenga más piezas de la app ya pulidas para reutilizar como material.
  **T04: PASS tras corrección.**
- 2026-10-25: Hallazgo de seguridad/estabilidad de T11 (revisión adversarial de Codex sobre el
  diff completo de la rama vs `develop`), fuera del alcance original T01-T10 pero exactamente lo
  que el paso adversarial de T11 debía detectar: **crecimiento de memoria sin límite por sesiones
  de login OAuth no autenticadas**. `session_or_create` (`mcp-gateway/bin/mcp-server/src/
  oauth_route.rs`), invocado desde `GET /{instance}/login` (alcanzable por cualquiera, antes de
  autenticar), creaba una entrada nueva en `LoginSessions` (mapa en memoria por instancia) en cada
  petición sin cookie válida, sin TTL ni cota de capacidad ni barrido alguno — un bot o atacante
  golpeando `/login` repetidamente sin aceptar cookies agotaba la memoria del proceso (acotado a
  la instancia afectada, no compartido entre familias, pero sin límite dentro de esa instancia).
  - **Fix**: `LoginSession` (`oauth_session.rs`) ganó un campo `created_at: Instant` (estado en
    memoria de un solo proceso, no necesita ser serializable). `new_session()` lo fija al crear;
    un login exitoso reemplaza la sesión anónima por una nueva (`login_submit`), así que una
    sesión ya autenticada también renueva su `created_at` en ese momento.
  - **TTL**: `SESSION_TTL = 1800s` (30 minutos) — un login+consentimiento real tarda segundos;
    30 minutos da margen generoso (recarga, distracción, red lenta) sin dejar crecer el mapa
    indefinidamente, y no afecta al camino ya autenticado porque ese `created_at` se renueva al
    completar el login.
  - **Cota de capacidad**: `MAX_SESSIONS_PER_INSTANCE = 1000` — este AS es un flujo de login por
    familia/instancia, no un SaaS multi-tenant con miles de logins concurrentes; 1000 da margen
    muy por encima del tráfico legítimo esperado mientras sigue acotando la memoria.
  - **Barrido**: `oauth_session::sweep_expired(sessions, now, ttl)` (función libre, recibe `now`
    inyectado para poder testearse sin dormir de verdad) se invoca dentro de `session_or_create`,
    con el `Mutex` ya bloqueado — sin tarea de fondo ni temporizador propio, "viaja gratis" en el
    mismo lock que ya hacía falta para leer/insertar. Solo afecta al camino de "sesión anónima
    nueva"; una sesión ya localizada por cookie (`SessionLookup::Found`) devuelve antes de tocar
    el barrido o el límite.
  - **Señal de "sin capacidad"**: `session_or_create` cambió su tipo de retorno de una tupla a un
    enum propio `SessionLookup { Found, Created, AtCapacity }`. El único llamador que crea
    sesiones nuevas (`login_page`; `approval_resolver` solo busca sesiones ya existentes, nunca
    crea una) responde `503 Service Unavailable` con un mensaje en español
    ("Demasiadas sesiones de inicio de sesión activas en este momento...") cuando recibe
    `AtCapacity`, en vez de insertar sin límite.
  - **Tests nuevos**: `oauth_session.rs` — `sweep_expired_elimina_sesiones_mas_antiguas_que_el_ttl`
    y `sweep_expired_conserva_sesiones_dentro_del_ttl`. `oauth_route.rs` —
    `session_or_create_rechaza_al_alcanzar_el_limite_de_capacidad`,
    `session_or_create_barre_expiradas_antes_de_comprobar_el_limite` (confirma que el barrido
    libera espacio antes de comprobar la cota) y
    `session_or_create_no_afecta_una_sesion_existente_aunque_otras_hayan_expirado` (confirma que
    una sesión localizada por cookie es inmune al barrido/cota aunque otras sesiones del mapa
    hayan expirado).
  - **Verificación**: `cargo test -p mcp-server oauth_session` → 5 passed; `cargo test -p
    mcp-server oauth_route` → 8 passed; `cargo test -p mcp-server` (suite completa) → 54 passed,
    0 fallos; `cargo check --workspace` limpio, sin warnings nuevos. Sanity check en vivo: binario
    `mcp-gateway` arrancado solo (sin `agent`, con `CONTROL_PLANE_BASE_URL` apuntando a un puerto
    cerrado — no lo necesita `GET /login`), bucle de 1005 peticiones `GET /instA/login` sin cookie
    vía `curl`: exactamente 1000 peticiones devolvieron `200` (contando una petición manual previa
    de comprobación) y, a partir de la 1001ª, todas devolvieron `503` con el mensaje esperado —
    confirma que la cota se aplica exactamente en el valor configurado y detiene el crecimiento.
    Ver hash del commit en el historial de la rama.
- 2026-10-25: T05 cerrado (estados vacíos con diseño propio). Nuevo componente compartido
  `EmptyState` (`frontend/src/components/EmptyState.tsx`): icono (reutiliza `Icon.tsx`, sin
  librería nueva) + título + descripción opcional + CTA opcional, y una variante `compact`
  (icono + una línea, sin título/descripción/CTA) para widgets de dashboard pequeños. Reclama
  `.empty`/`.empty-icon` de `styles.css` (existían sin uso desde antes) y extiende `.widget-empty`
  con `gap` para el layout icono+texto.
  - **Tratamiento completo** (icono+título+descripción, CTA solo con handler real reutilizado):
    `BankImportsPage` (CTA → `openUploadDrawer`), `TicketsPage` filtrado-a-cero (CTA →
    `clearFilters`), `CatalogsPage` genéricos (CTA → `openNew`), `TicketDetailPage` líneas (CTA →
    `addLine`, solo si `editing`), `BankStatementReviewPage` (sin CTA), `BanksPage` bancos y
    cuentas (CTA → `openNew` de cada tab), `SettingsPage` miembros/gastos periódicos/prompts MCP
    (CTA → `openNew` de cada tab) y backups (sin CTA, son automáticas). Ningún handler nuevo
    inventado — se verificó que cada CTA reutiliza un callback ya existente en la página.
  - **Tratamiento ligero** (variante `compact`, sin título/descripción/CTA): `ReportLayout` y
    `RecurringExpensesView` (estado vacío real, mensaje existente conservado) y los 4 informes de
    precio con prompts de "selecciona un filtro" (`EstablishmentPriceComparisonReport`,
    `PriceEvolutionReport` — ambos con 2 estados vacíos cada uno, filtro y "sin compras
    normalizables" —, `PersonalIpcReport`, `SpendDecompositionReport`). `PendingTicketsWidget`
    migrado de `.widget-empty` plano a `<EmptyState variant="compact">`.
  - **Toque solo de icono** (sin adoptar el componente, se mantiene el bloque existente):
    `TopProductsWidget`, `TemporalEvolutionWidget`, `CategoryBreakdownWidget`, `MemberSplitWidget`
    (icono + texto "Sin datos..." ya existente, ahora en fila) y `EvolutionChart` (icono
    `trendingUp` sobre el texto "Sin datos", es un `<div>` normal, encajó limpio).
  - **Omitido deliberadamente**: `DonutChart` — su estado vacío es un `<text>` dentro del propio
    `<svg>` (centro de la dona); meter un `<Icon>` ahí exigiría un `<foreignObject>` o redibujar el
    icono como `<path>` suelto — no vale la pena forzarlo por una etiqueta "Sin datos" en el centro
    de un donut vacío.
  - Verificación: `npx tsc -b` limpio. `npm run lint`: 36 warnings / 0 errores — mismo baseline que
    T01-T04, sin warnings nuevos. Navegador real (brave-devtools, `mcp-gateway` + `agent` reales en
    `:8090`/`:5173`, instancia `VEJZ-WBF8`, usuario `admin`/`admin123`): capturas en
    `BankImportsPage` (vacío real, CTA clicada → abre el drawer de subida correctamente),
    `TicketsPage` filtrado a cero resultados (CTA "Limpiar filtros" visible en la fila de tabla) y
    `SettingsPage` → Copias de seguridad (vacío real, sin CTA) a 1440px claro/oscuro y 375px claro
    — icono, texto y CTA legibles en ambos temas, sin overflow horizontal introducido. Dashboard
    verificado de paso: los 3 widgets con estado vacío real (pendientes, categorías, evolución)
    muestran su icono correctamente. Sin errores de consola. Los 2 procesos (`mcp-gateway`,
    `agent`) y `frontend` (`vite`) se pararon al terminar.
  - **T05: implementado y verificado** (commit `975d18d`).
- 2026-10-25: T06 cerrado (jerarquía tipográfica Fraunces/Manrope real fuera del patrón ya
  correcto de `KpiWidget`/Dashboard de T02). Mapeo previo de solo-lectura encontró 3 huecos:
  páginas sin título visible, un layout compartido de informes sin ningún Fraunces, y cifras
  tipo-KPI fuera del Dashboard usando `.card-title` + `style={{fontSize}}` plano en Manrope.
  - **Chokepoint `PageHeader`**: ya renderizaba `<h1 className="page-title">` (Fraunces 22px)
    pero solo si se le pasaba `title` — `BanksPage`, `CatalogsPage`, `SettingsPage` y
    `BankImportsPage` no lo pasaban, así que su único "título" visible era el breadcrumb
    (Manrope 13px). Se añadió el prop (`"Bancos"`, `"Catálogos"`, `"Ajustes"`,
    `"Importaciones de extractos"`) sin tocar `PageHeader.tsx`. `BankImportsPage` tenía además
    un `<h2 style={{fontSize:18}}>` duplicado justo debajo — eliminado (y el contenedor flex que
    lo acompañaba pasó de `justify-content: space-between` a `flex-end`, porque el botón
    "Nueva importación" quedó como único hijo).
  - **`ReportLayout.tsx`** (compartido por 9 informes): solo tenía `<span className=
    "breadcrumb-current">{title}</span>`, ningún Fraunces en toda la cabecera. Se añadió un
    `<h1 className="page-title">` junto al breadcrumb, replicando la misma estructura
    (`<div style={{flex:1}}>` envolviendo breadcrumb+título) que ya usa `PageHeader.tsx`, para
    que ambas cabeceras se vean como el mismo sistema.
  - **5 informes con `<h2>` sin ninguna clase** (el peor caso encontrado — tipografía de navegador
    por defecto): `PersonalIpcReport`, `PriceEvolutionReport`, `RecurringExpensesView`,
    `SpendDecompositionReport`, `EstablishmentPriceComparisonReport` — todos ganan
    `className="page-title"` (reutiliza la regla Fraunces 22px existente, sin crear CSS nuevo).
  - **Cifras tipo-KPI fuera del Dashboard**: nuevas clases `.stat-value` (Fraunces, tabular-nums,
    24px/600, junto a `.kpi-value`/`.kpi-hero-value` en `styles.css`) y `.stat-value--lg` (32px,
    para el índice IPC de `PersonalIpcReport`) sustituyen `.card-title` + `style={{fontSize:
    22|24|32}}` en `InformeProveedorReport` (gasto total/nº compras/importe medio),
    `IngresosGastosAhorroReport` (ingresos/gastos/ahorro neto/% ahorro), `PriceEvolutionReport`
    (min/avg/max/último precio), `SpendDecompositionReport` (gasto periodo 1/2, efecto precio/
    cantidad/hábitos) y `PersonalIpcReport` (índice IPC). Los overrides de color semántico
    (verde/rojo en ahorro neto, efecto precio, índice IPC) se conservaron intactos, solo se quitó
    el `fontSize` inline.
  - **Fuera de alcance, no tocado**: `KpiWidget.tsx`/Dashboard (T02), `LandingPage.tsx` (T04),
    `.widget-title` de los 5 widgets del dashboard (small-caps Manrope deliberado), `.td-numeric`/
    `.cell-strong` de las tablas de informes (ya tienen tabular-nums, prioridad menor) y los
    importes de línea de `MemberSplitWidget`/`CategoryBreakdownWidget`/`TopProductsWidget`.
  - Verificación: `npx tsc -b` limpio. `npm run lint`: 36 warnings / 0 errores — mismo baseline
    que T01-T05, sin warnings nuevos. Navegador real (brave-devtools, `mcp-gateway` + `agent`
    reales en `:8090`/`:5173`, instancia `VEJZ-WBF8`, usuario `admin`/`admin123`): `Ajustes`
    confirmado en Fraunces y visiblemente más grande que las pestañas/card-title circundantes
    (1440px y 375px, claro y oscuro, sin overflow nuevo); `Aportación vs Gasto` (vía
    `ReportLayout`) muestra el nuevo `<h1 className="page-title">` junto al breadcrumb; `IPC
    Personal` (antes `<h2>` sin clase) renderiza con el mismo estilo que `Ajustes`; `Bancos` e
    `Importaciones de extractos` confirmados sin duplicado de título. `.stat-value` verificado con
    `getComputedStyle` (Fraunces, 24px, weight 600, `tabular-nums`) — la instancia de prueba no
    tenía compras normalizables para los informes de precio (`Leche entera`/`Gasolina` sin
    histórico) ni `providerId` para `InformeProveedor` (filtro obligatorio, error 400 esperado sin
    selección), así que las cifras reales de esas pantallas no se vieron rellenas con datos, pero
    el CSS que las gobierna quedó verificado directamente. Sin errores de consola nuevos. Los 3
    procesos (`mcp-gateway`, `agent`, `frontend`/`vite`) se pararon al terminar.
  - **T06: implementado y verificado** (commit `5816913`).
- 2026-10-25: T07 cerrado (consolidación del sistema de diseño compartido landing↔app). Partía de
  un veredicto de auditoría independiente ya hecho: "un solo sistema de diseño con dos superficies"
  (paleta, sombras, familias tipográficas y modo oscuro ya compartidos de verdad), con costuras
  concretas en `frontend/src/styles.css` — corregidas exactamente las señaladas, nada más.
  - **Hex sueltos en `.landing-v2` que duplicaban tokens ya existentes** — reemplazados por
    `var()`: los 7 literales `#fff` del fichero (`.l-brand-mark svg` stroke, `.l-btn-accent`
    color+hover, `.l-download-card` color, `.l-platform-btn` color+hover+svg stroke) pasan a
    `var(--accent-ink)` (confirmado `#ffffff` en `:root`). `.l-code-block .l-cm` (`#8a7f70`) pasa
    a `var(--ink-on-dark-3)` (semánticamente "ink sobre superficie oscura", mejor ajuste que
    `--neutral`, mismo valor hex). `.l-code-block .l-fl` (`#e89776`) pasa a `var(--accent-soft)`.
    **Desviación razonada del brief**: el brief solo citaba explícitamente `~1873, 1885-1886,
    2071-2072` para `--accent-ink`, pero el mismo hex `#fff` aparecía también en
    `.l-download-card` (línea de color del panel) y en la base no-hover de `.l-platform-btn`
    (línea 2068, no listada) — se incluyeron los 7, no solo los 5 citados, porque dejar 2 `#fff`
    sueltos habría contradicho el objetivo explícito de la sección ("no bare hex floating in the
    landing CSS").
  - **2 paneles "siempre oscuros" (`.l-download-card`, `.l-code-block`) sin token propio** — 4
    tokens constantes nuevos en `:root` (fuera del bloque `[data-theme="dark"]`, no reactivos):
    `--mockup-bg: #1a1613` y `--mockup-ink: #f0ece3` (fondo/texto propios de `.l-code-block`,
    distintos de los del download-card), `--mockup-gradient-start: #221c17` y
    `--mockup-gradient-end: #0f0d0b` (los dos stops del gradiente de `.l-download-card`; su color
    de texto, `#fff`, ya quedó cubierto por `--accent-ink` arriba — no se duplicó un segundo token
    con el mismo valor). Verificado en navegador real (brave-devtools, `:5173`, landing sin
    instancia): `getComputedStyle` idéntico antes/después en ambos paneles (gradiente
    `rgb(34,28,23)→rgb(15,13,11)`, fondo code-block `rgb(26,22,19)`, texto `rgb(240,236,227)`,
    `.l-cm`/`.l-fl` en los hex originales) y, forzando `data-theme="dark"` vía script (el body sí
    cambia a `rgb(26,23,21)`), ambos paneles se mantienen bit a bit idénticos — confirma que son
    constantes, no reactivas al tema.
  - **Botón `.l-btn`/`.l-btn-accent` (landing) vs. `.btn`/`.btn-primary` (app)**: `height: 38px`
    (literal) pasa a `var(--input-h-cta)`, token nuevo (`38px`) en vez de forzarlo a los `36px` de
    `--input-h` del botón de la app — decisión: 2px de diferencia es poco pero no cero, y esta
    tarea pedía explícitamente minimizar riesgo visual, así que se prefirió un token nombrado que
    preserva el pixel exacto actual en vez de asumir que la diferencia es imperceptible sin poder
    verificarlo con un diff de pixel real. `.l-btn-accent` color `#fff` → `var(--accent-ink)`
    (mismo fix que la sección de hex). Comentario nuevo añadido directamente encima de `.l-btn`
    documentando que el pill (`border-radius:100px`)/bold (700) es una variante de marketing
    deliberada del botón compartido, no una divergencia a unificar — `.btn` no se tocó.
  - **Radios bespoke de la landing fuera de la escala `--r-sm/md/lg/xl`**: nuevo token
    `--r-2xl: 20px` (cluster "tarjeta grande") aplicado a `.l-flow-box` (20px, match exacto),
    `.l-ia-card` (22px, diff 2px), `.l-beta-card` (22px, diff 2px), `.l-install-tabs` (22px, diff
    2px), `.l-table-card` (22px, diff 2px) y `.l-roadmap-card` (18px, diff 2px) — 6 reglas
    snapeadas, todas con diferencia ≤2px frente al valor nuevo. **Snap omitido deliberadamente**:
    `.l-bento-group` (24px, diff 4px, el extremo del margen "imperceptible ±4px" del brief) — es
    la tarjeta de mayor protagonismo visual de la landing ("Qué es", recién verificada por el
    Critic de T04 en la misma sesión del gauntlet) y se juzgó que el riesgo de regresión visual en
    el componente más escrutado de la página no compensaba el beneficio de consolidar un valor en
    el límite del umbral; comentario en el CSS documentando el porqué. Nuevo token
    `--r-3xl: 32px` (tier "panel hero") aplicado solo a `.l-download-card`. Los literales pequeños
    de chip/decoración (14/11/5/3px) no se tocaron, fuera de alcance explícito.
  - **Tipografía — dos escalas display nombradas, no unificadas** (decisión explícita del brief:
    cero cambio de tamaño renderizado, solo tokenizar lo ya existente, para no arriesgar
    regresión sobre una landing recién aprobada por el Critic y un `--text-stat-*` de T06 recién
    construido). 8 tokens nuevos en `:root`, cada valor copiado exacto del literal verificado con
    grep de la regla real (no de memoria/estimación): rama marketing —
    `--text-display-xl: 72px` (`.l-hero h1`), `--text-display-lg: 44px` (`.l-section-title`),
    `--text-display-md: 29px` (`.l-section-title--sub`) —; rama producto —
    `--text-stat-xl: 42px` (`.kpi-hero-value`), `--text-stat-lg: 32px` (`.stat-value--lg`),
    `--text-stat-md: 24px` (`.stat-value`), `--text-title: 22px` (`.page-title`),
    `--text-stat-sm: 18px` (`.kpi--sm .kpi-value` — la KPI "secundaria" real, no la regla base de
    `.kpi-value` a 28px, que es un tamaño distinto sin tocar). Cada rama lleva un comentario en
    `:root` explicando por qué son dos escalas intencionales, no una sola derivada. Verificado con
    `getComputedStyle` en navegador real: los 8 valores resueltos coinciden exactamente con los
    literales originales (72/44/29/42/32/24/22/18px), cero cambio visual.
  - **Diferido explícitamente, no tocado**: adopción de la escala de spacing `--s-1..--s-16`
    (hoy sin uso real en el CSS) a la app/landing — alcance de sistema completo, alto riesgo de
    regresión en ambas superficies, desproporcionado para esta tarea; queda fuera, no es parte de
    T07. Mecanismo de dark mode — ya unificado y correcto, confirmado por la auditoría, sin fix
    necesario. El hueco de UX "la landing no tiene toggle de tema" queda anotado como candidato
    futuro no bloqueante (no se implementa aquí).
  - Verificación: `npx tsc -b` limpio (cambio puramente CSS, sin impacto esperado, confirmado).
    `npm run lint`: 36 warnings / 0 errores — mismo baseline que T01-T06, sin warnings nuevos (no
    se tocó ningún `.tsx`). Navegador real (brave-devtools, stack Rust real `mcp-gateway:8090` +
    `agent` instancia `VEJZ-WBF8` + `frontend:5173`): landing en claro/oscuro (hero, CTA pill,
    download-card, code-block) y app (`Ajustes` vía `.page-title`, Dashboard vía
    `.kpi-hero-value`/`.kpi--sm .kpi-value`) verificados con capturas y `getComputedStyle` — todos
    los valores tokenizados resuelven exactamente a los literales originales; los 2 paneles
    siempre-oscuros confirmados no-reactivos al alternar `data-theme`. Los 3 procesos
    (`mcp-gateway`, `agent`, `frontend`) se pararon al terminar.
  - **T07: implementado y verificado** (commit único `styles.css` + este documento, ver historial
    de la rama).
- 2026-10-25: T08 cerrado (WCAG 2.2 AA). Punto de partida: una auditoría en vivo (Lighthouse +
  DOM/contraste/foco manual sobre la app real) ya ejecutada antes de esta tarea, con hallazgos
  confirmados y ratios de contraste ya calculados con la fórmula WCAG real sobre los hex de
  `styles.css`. Se actuó directamente sobre esos hallazgos (sin re-auditar desde cero) y se
  verificó cada uno con navegador real (brave-devtools, stack Rust `mcp-gateway:8090` + `agent`
  instancia `VEJZ-WBF8` + `frontend:5173`, login `admin`/`admin123`).
  - **1. Focus Visible (2.4.7/2.4.11) — resuelto**: una única regla `:focus-visible` nueva en
    `styles.css`, reutilizada en `.nav-item`, `.nav-child`, `.btn` (cubre también los botones de
    icono de la topbar, que ya son `.btn.btn-ghost.btn-icon` — no hay clase propia) y `.tab`:
    `outline: 2px solid var(--accent); outline-offset: 2px;`. Reutiliza `--accent` tal cual (sin
    token nuevo) porque ya cumple ≥3:1 contra los dos extremos pedidos: claro (blanco/`--bg-elev`
    4.08:1, `--bg` claro `#faf7f2` 3.82:1) y oscuro (sidebar oscuro `#14110f` 4.61:1, tarjeta
    oscura `--bg-elev` 3.96:1) — mismo valor sirve en los dos temas. Verificado en vivo con
    `getComputedStyle` tras foco real por teclado (`Tab`, no `.focus()` programático — Chromium no
    activa `:focus-visible` de forma fiable con foco programático, confirmado durante la
    verificación): en el sidebar (`.nav-item`, claro 3.50:1 / oscuro 4.61:1 reales, medidos) y en
    un botón de tarjeta (`.btn-secondary` del drawer "Nuevo miembro", claro 4.08:1 / oscuro
    3.96:1). Captura de pantalla confirma el anillo claramente visible en el sidebar oscuro.
    **Hallazgo no bloqueante documentado, no arreglado**: los estados hover/active del propio
    `.nav-item` (`--bg-sidebar-hover`/`--bg-sidebar-active`, p.ej. tabular a un ítem de sidebar ya
    activo) bajan el contraste del mismo anillo a ~2.4-3.0:1 en algunos casos — fuera de los dos
    extremos que pedía explícitamente esta tarea («lightest»/«darkest»), y satisfacerlo junto con
    `--bg-sunken` resultó matemáticamente imposible con un único color plano (demostrado: las dos
    restricciones de luminancia se contradicen). Se dejó así en vez de forzar una solución de dos
    anillos (halo) que la propia tarea no pedía.
  - **2. Contrast Minimum (1.4.3) — resuelto, con before/after real**:
    - `.btn-primary` (texto blanco sobre `--accent`): **antes 4.08:1, después 4.93:1** (ambos
      temas, `--accent` no varía por tema). Token nuevo `--accent-strong: #b05734` (mismo matiz
      terracota, más oscuro hasta pasar 4.5:1 contra blanco Y contra `--bg` claro con margen de
      seguridad) aplicado solo al `background` de `.btn-primary` (y su `:hover` vía
      `color-mix`); `--accent` intacto en el resto de usos (bordes, enlaces, `.l-btn-accent`,
      decorativos — solo necesitan 3:1 o ya pasaban).
    - Tab activo de Settings (`.tab[data-active]`): **antes 3.81:1 claro / ~4.37:1 oscuro
      (ninguno pasaba 4.5:1 — el oscuro no estaba en el hallazgo original pero se detectó al
      verificar los dos temas), después 4.61:1 claro / 7.75:1 oscuro**. `--accent-strong`
      funciona para el claro, pero para el oscuro (texto directamente sobre `--bg` oscuro
      `#1a1715`) un único valor no puede pasar 4.5:1 en los dos extremos a la vez (demostrado por
      cálculo: la luminancia mínima que pide el fondo oscuro es mayor que la máxima que permite el
      fondo claro) — se reutilizó `--accent-soft` (token ya existente, mismo rol que ya cumple en
      `.nav-child[data-active]` sobre el sidebar siempre oscuro) vía
      `[data-theme="dark"] .tab[data-active="true"]`, sin token nuevo.
    - Sidebar `.nav-child`/`.sidebar-user-role` (`--ink-on-dark-3`): **antes 3.64:1 (sidebar claro
      `#2d2a26`) / 4.79:1 (sidebar oscuro `#14110f`), después 4.61:1 / 6.07:1** — un único valor
      aclarado (`#9b9184`, antes `#8a7f70`) en `:root` (constante, no redefinido en
      `[data-theme="dark"]`, igual que antes) cubre los dos temas porque el sidebar es siempre
      oscuro en ambos. Efecto colateral verificado y positivo: el mismo token lo usa
      `.l-code-block .l-cm` en la landing (mockup "siempre oscuro" de T07) — contraste mejora de
      4.58:1 a 5.80:1, sin romper el carácter "comentario atenuado" (el texto principal del mockup
      sigue a 15.25:1).
    - `MemberSplitWidget.tsx:89,109` (`var(--ink-4)` en las etiquetas "Gasto"/"Aport."): **antes
      2.64:1 claro / 2.67:1 oscuro, después 4.90:1 claro / 4.82:1 oscuro** — cambiado a
      `var(--ink-3)` (ya pasaba 4.5:1 en los dos temas sin necesidad de `--ink-2`, que habría sido
      un salto visual mucho mayor).
    - `<th>` de tablas (`--ink-3` sobre `--bg-sunken` claro): **4.21:1, no arreglado,
      deliberadamente**, tal como permitía explícitamente el encargo — no existe un token
      intermedio entre `--ink-3` (4.21:1) e `--ink-2` (8.47:1, salto visual demasiado grande para
      cerrar un hueco de 0.3:1); confirmado independientemente por Lighthouse/axe en vivo
      (`color-contrast`, exactamente 4.21:1, único fallo de accesibilidad restante en toda
      `SettingsPage` — Lighthouse accesibilidad 96/100 en esa página, los otros 4 puntos son solo
      este hallazgo).
  - **3. Reflow (1.4.10) — resuelto, con hallazgo adicional real durante el arreglo**: el layout
    real de `TicketDetailPage.tsx` NO usaba las clases `.ticket-detail-body`/`-left`/`-right` de
    `styles.css` (código muerto, de una versión anterior, con valores que ya no coincidían —
    420px/flex en vez de los 380px/grid reales) sino un `style={{display:'grid',
    gridTemplateColumns:'380px 1fr'}}` inline. Se repararon esas clases muertas con los valores
    reales (cero cambio visual en desktop, verificado: 380px de ancho de columna, `position:
    sticky` intactos a 1440px) y se aplicaron vía `className` en el TSX, sustituyendo el inline
    style; se añadió `@media (max-width:900px)` que colapsa la grid a una columna y quita el
    `sticky` de la columna izquierda. **Primera vuelta de verificación reveló un segundo problema
    real**: aun con la grid colapsada a 1 columna, `scrollWidth` seguía en 837px a 320px — los
    hijos de la grid (`.ticket-detail-left`/`-right`) no se encogían por debajo del ancho
    intrínseco de su contenido (mismo patrón `min-width:auto` de grid ya documentado en T03 para
    `.widget`), con la tabla de líneas forzando 809px de ancho mínimo. Arreglado añadiendo
    `min-width: 0` a ambas clases. **Resultado final verificado real: `scrollWidth === clientWidth
    === 320` a 320px (antes 837/320), captura de pantalla confirma apilado limpio sin overflow**;
    a 1440px cero regresión (`scrollWidth === clientWidth` también, columna izquierda a 380px
    exactos). La tabla de líneas del ticket (`TicketDetailPage.tsx` ~L920) ganó `.table-wrap` en
    vez de su `overflowX:auto` inline ad-hoc, mismo patrón que el resto del repo desde T03.
  - **4. Name/Role/Value (4.1.2) — resuelto**:
    - `Combobox.tsx`: patrón ARIA 1.2 combobox completo — `role="combobox"` + `aria-expanded` +
      `aria-controls` + `aria-autocomplete="list"` + `aria-activedescendant` en el input;
      `role="listbox"` + `id` a juego en el dropdown; `role="option"` + `aria-selected` +
      `id` en cada opción (incluida "Crear nuevo artículo"); `onKeyDown` nuevo con
      ArrowDown/ArrowUp (índice resaltado circular, `useState` + `useId` de React 19),
      Enter (selecciona resaltado o crea si es la última opción) y Escape (cierra sin
      seleccionar). Comportamiento existente (búsqueda con debounce implícito de 2 caracteres,
      crear artículo nuevo) intacto — cambio aditivo, no reescritura. Verificado en vivo con
      snapshot de accesibilidad (`combobox`/`listbox`/`option` aparecen correctamente) y con
      teclado real: `ArrowDown` resalta y envuelve circularmente (0→1→0 con 2 opciones
      confirmado), `Enter` selecciona y cierra, `Escape` cierra sin seleccionar.
    - `TicketDetailPage.tsx` líneas "Texto leído"/"Artículo específico": `aria-label` añadido
      directamente en cada `<input>`, valores literales como pedía el encargo. Verificado:
      snapshot de accesibilidad muestra `textbox "Texto leído"` / `textbox "Artículo
      específico"` en vez de inputs sin nombre accesible.
    - `SettingsPage.tsx` tabs: `role="tablist"` en el contenedor, `role="tab"` +
      `aria-selected={activo}` en cada botón, sin tocar el `data-active` que gobierna el CSS.
      Verificado: snapshot de accesibilidad muestra `tab "Miembros y unidad familiar" selectable
      selected` en vez de botones planos.
  - **5. Info and Relationships (1.3.1) — resuelto, con 2 hallazgos adicionales reales
    encontrados por Lighthouse durante la verificación**:
    - `Layout.tsx`: `<div className="main">` → `<main className="main">` (cambio de etiqueta
      puro, mismo `className`, cero CSS tocado). Verificado: snapshot de accesibilidad de la app
      muestra el landmark `main` tras iniciar sesión.
    - Saltos de nivel de encabezado reales verificados por grep/lectura directa del marcado (no
      se asumió ningún número de línea): 4 widgets del Dashboard (`CategoryBreakdownWidget`,
      `TopProductsWidget`, `TemporalEvolutionWidget`, `MemberSplitWidget`) de `<h3
      className="widget-title">` a `<h2>` (están justo bajo el `<h1 className="page-title">` de
      la página, sin nada entre medias). `PendingTicketsWidget.tsx` usa `<span
      className="widget-title">`, no un encabezado — no es un salto de nivel (no hay encabezado
      que saltar), fuera del hallazgo original tal como estaba formulado; no se tocó, documentado
      aquí como candidato a una tarea futura de verdadera semántica de encabezado si se prioriza.
      10 `<h3 className="card-title">` de `SettingsPage.tsx` (los 7 tabs, incluido
      `ServiceProviderCard` reutilizado con `{title}`) a `<h2>`, mismo razonamiento (bajo el `<h1
      className="page-title">` de `PageHeader`, sin nada entre medias).
    - `LandingPage.tsx`: de los `<h4>` del fichero, 9 sí saltaban nivel real (sentados
      directamente bajo un `<h2 className="l-section-title...">` sin `<h3>` de por medio) y se
      subieron a `<h3>`: los 4 pasos de `.l-steps` bajo "No des de alta cada movimiento a mano"
      (L512-540) y bajo "Configuración inicial" (L862-890), y la tarjeta de roadmap
      `.l-roadmap-card` bajo "Qué no está implementado todavía" (L1058). Los 3 `<h4>` del hero
      (`.l-flow-box`, "Tu ordenador"/"Este portal"/"Tu familia", L201-231) se dejaron
      inicialmente intactos porque no cumplían el criterio literal del encargo (sentados bajo el
      `<h1>`, no bajo un `<h2>`) — **Lighthouse en vivo los marcó como fallo real de
      `heading-order`** durante la verificación (axe: salto h1→h4). Corregidos a `<h2>` (no a
      `<h3>`: nada hay entre el `<h1>` y estos tres, así que h2 es el nivel correcto; los
      `<h3>` de "Pilares" que siguen justo después quedan como un descenso válido h2→h3, sin
      saltos). **Segundo hallazgo real de Lighthouse**: la landing entera no tenía ningún
      landmark `<main>` (a diferencia de la app, ya resuelta vía `Layout.tsx`) — añadido
      envolviendo desde el `<header className="l-hero">` hasta justo antes del `<footer
      className="l-footer">`. Verificado: Lighthouse accesibilidad landing **95/100 → 100/100**
      tras ambos arreglos (antes: `heading-order` + `landmark-one-main` como únicos 2 fallos de
      accesibilidad de la página).
  - **Verificación completa**: `npx tsc -b` limpio. `npm run build` (tsc+vite) limpio. `npm run
    lint`: 36 warnings / 0 errores — mismo baseline que T01-T07, sin warnings nuevos (los props
    ARIA añadidos no generaron ninguna advertencia nueva de lint). Lighthouse accesibilidad en
    vivo: **Dashboard 100/100**, **Settings 96/100** (único fallo: el `<th>` de 4.21:1
    deliberadamente no arreglado, documentado arriba), **Landing 100/100** (tras los 2 arreglos
    adicionales). Navegador real completo (brave-devtools, stack Rust `mcp-gateway:8090` +
    `agent` instancia `VEJZ-WBF8` + `frontend:5173`): todos los ratios de contraste reportados
    arriba medidos con `getComputedStyle` + fórmula de luminancia relativa WCAG real (no
    estimados), en claro y oscuro, incluyendo el foco por teclado real (no `.focus()`
    programático, que no activa `:focus-visible` de forma fiable en Chromium); reflow a 320px
    confirmado con `scrollWidth`/`clientWidth` antes y después y captura de pantalla; snapshots
    de accesibilidad confirmando combobox/listbox/option, tabs ARIA y el landmark `main`. Los 3
    procesos (`mcp-gateway`, `agent`, `frontend`) se pararon al terminar.
  - **T08: implementado y verificado** (commit ver hash en el historial de la rama).
- 2026-10-25: T09 cerrado (Rendimiento / Core Web Vitals). **Auditoría real previa (ya
  documentada en el encargo de esta tarea)**: contra el build de producción real (no el
  servidor de dev) en landing/Dashboard/TicketDetail, LCP/CLS/INP pasaban con margen amplio
  — ningún fallo duro de CWV. Se detectaron 2 hallazgos reales, no bloqueantes pero merecía la
  pena arreglarlos, y exactamente esos 2 son los que se arreglaron aquí (nada más):
  - **Hallazgo 1 — sin `Cache-Control` en los assets estáticos servidos por `mcp-gateway`**:
    `static_route.rs` servía `dist/` vía `tower_http::ServeDir` sin ninguna cabecera de caché
    (confirmado antes del fix con `curl -D -` real contra `/assets/*.js`/`.css`: sin
    `Cache-Control`). Lighthouse marcaba ~1.1MB de bytes perdidos en visitas repetidas. Fix:
    `serve_static` ahora decide por el *path* de la petición (no por si `ServeDir` encontró un
    fichero real o cayó al fallback SPA, para que `index.html` y el fallback SPA de una ruta
    desconocida reciban exactamente el mismo trato corto): si empieza por `/assets/` (prefijo
    real de los ficheros con hash de contenido de Vite, confirmado en `index.html`), inserta
    `Cache-Control: public, max-age=31536000, immutable`; en cualquier otro caso no toca la
    cabecera (sin caché larga — `index.html` no tiene nombre con hash y debe revalidarse
    siempre tras cada deploy). Verificado en vivo (stack Rust real, `mcp-gateway:8090` +
    `agent` instancia `ZSZH-2EXE`, vía `curl -D -` y `list_network_requests`/cabeceras reales
    de brave-devtools): `/assets/index-DwUSelZz.js` y `/assets/index-C0r9gfZP.css` →
    `cache-control: public, max-age=31536000, immutable`; `/ZSZH-2EXE/login` (fallback SPA, 200)
    → **sin** `Cache-Control` en absoluto, confirmando que no se cachea de más.
  - **Hallazgo 2 — sin code-splitting por ruta, 1MB en un solo bundle para toda visita**:
    `App.tsx` importaba estáticamente ~17 páginas/informes de la app autenticada
    (Dashboard, Settings, Reports, bancos, ...) en el nivel superior del fichero, así que un
    visitante anónimo de la landing descargaba toda la app para nada. Confirmado antes del fix
    con `npm run build`: bundle principal `index-*.js` de **1.017.797 bytes (~993,9 KiB) raw /
    ~288,62 kB gzip**, con warning de Vite sobre el tamaño del chunk. Fix: cada página/informe
    de la app autenticada pasó a `React.lazy(() => import(...))`, con `<Suspense>` envolviendo
    el árbol `<Routes>` y fallback reutilizando el patrón visual ya existente `.report-loading`
    (usado por `ReportLayout` y los 5 informes hermanos — ningún estilo nuevo inventado).
    `LandingPage` se dejó **deliberadamente como import estático** (no lazy): es el punto de
    entrada público sin login y no debe quedar detrás de su propio `Suspense` sin nada que
    mostrar. Verificado con `npm run build` tras el fix: **32 chunks** en
    `mcp-gateway/public/assets/` (antes, muchos menos — solo `secureChannel` ya estaba
    separado), bundle principal reducido a **310.028 bytes (~310,0 kB) raw / ~93,19 kB gzip**
    (-69,5% raw, -67,7% gzip), con `LoginPage-*.js`, `DashboardPage-*.js`,
    `SettingsPage-*.js`, los 5 informes, etc. como chunks propios. Verificado en navegador real
    (brave-devtools, mismo stack): landing (`/`) solo pide el chunk principal +
    `jsx-runtime` + CSS; navegar a `/{instanceId}/dashboard` sin sesión carga el mismo chunk
    principal y entonces pide `LoginPage-BL5vRqBd.js` al redirigir `ProtectedRoute`; tras login
    real (admin/admin123) pide `DashboardPage-B3kA9bwJ.js` + sus dependencias (`Avatar`,
    `EmptyState`, `PeriodSelector`, `StatusBadge`, `colors`) y renderiza el Dashboard completo.
    Sin errores de consola en ningún paso, sin flash de contenido vacío más allá del
    `.report-loading` breve esperado.
  - **Explícitamente fuera de alcance de T09 (ya documentado como aceptable en el encargo, no
    tocado)**: el CLS de 0,02 por cambio de fuente en la landing (muy por debajo del umbral
    0,1, cosmético, no merece el riesgo de tocarlo) y las peticiones duplicadas de datos de
    referencia (`/api/providers`, `/api/members`, etc.) al montar `TicketDetailPage` (2-3
    veces — no es una violación de CWV, async no bloqueante; es un tema de capa de caché para
    una tarea futura, no para esta).
  - **Verificación completa**: `cargo check`/`cargo check --workspace` en `mcp-gateway` limpio.
    `npx tsc -b` limpio. `npm run lint`: 36 warnings / 0 errores — mismo baseline que
    T01-T08, sin warnings nuevos. `npm run build`: bundle principal 310,0 kB raw / 93,19 kB
    gzip (antes 993,9 kB / 288,62 kB), 32 chunks en `dist/assets/`. Navegador real completo
    (brave-devtools, stack Rust `mcp-gateway:8090` + `agent` instancia `ZSZH-2EXE`,
    sirviendo el build de producción real desde disco, sin servidor de dev): cabeceras de
    caché confirmadas por path, navegación landing→login→Dashboard confirmada con los chunks
    correctos y cero errores de consola. Los 2 procesos (`mcp-gateway`, `agent`) se pararon
    limpiamente al terminar. **T09: implementado y verificado** (commit ver hash en el
    historial de la rama).
- 2026-10-25: T10 cerrado (Gauntlet de integración). Critic de contexto fresco dio
  **PASS WITH MINOR NOTES** en el recorrido end-to-end (landing→login→Dashboard→edición/
  guardado de ticket→Settings→informes→responsive). 2 hallazgos bloqueantes corregidos:
  (1) "Invalid Date" en "Recibido por Telegram" — las 4 copias locales de
  `formatDate`/`formatTime` (`TicketDetailPage`, `TicketsPage`, `BankStatementReviewPage`,
  `PendingTicketsWidget`) no distinguían el formato espaciado de `CURRENT_TIMESTAMP` de
  SQLite (`"YYYY-MM-DD HH:MM:SS"`) de una fecha genuina sin hora, y le añadían
  `'T00:00:00'` de nuevo → `Invalid Date`; arreglado con una función de normalización
  idéntica en los 4 archivos (sin consolidar en utilidad compartida, fuera de alcance);
  (2) 8 filas `.selectable` en 4 archivos (`TicketsPage`, `BanksPage`×2, `SettingsPage`×3,
  `CatalogsPage`) eran accesibles solo con ratón — arregladas con `role="button"` +
  `tabIndex={0}` + `onKeyDown` (reutilizando el mismo handler ya cableado a `onClick`) +
  una entrada añadida a la regla `:focus-visible` compartida de T08 en `styles.css`
  (comprobado en vivo que `tr.selectable` no estaba cubierta). 2 hallazgos menores
  diferidos y documentados (filtros de Tickets expandidos por defecto en mobile, landing
  sin modo oscuro). `npx tsc -b` limpio, `npm run lint` en baseline (36/0), `npm run
  build` sin errores. Verificado en navegador real (brave-devtools, stack Rust
  `mcp-gateway:8090` + `agent` instancia `VEJZ-WBF8` + `frontend:5173`): fecha real
  renderizada en `/tickets/1`, navegación por teclado (Tab+Enter) funcionando en
  `TicketsPage` y spot-check en `SettingsPage` → Miembros, anillo de foco visible en
  ambas. **T10: implementado y verificado.**
- 2026-10-25: T11 (pase de corrección frontend) cerrado. Un Critic de contexto fresco hizo el
  recorrido final de producto (tras que T01-T10 se dieran todos por cerrados) y dio veredicto
  **READY WITH MINOR GAPS → inclinándose a NOT READY**, con 3 hallazgos reales con evidencia en
  vivo. Los 3 se diagnosticaron por completo en el propio hallazgo del Critic (sin
  re-auditar) y se corrigieron:
  - **Hallazgo 1 (alto) — el botón Back del navegador saltaba la guardia de cambios sin
    guardar, pérdida silenciosa de datos.** `confirmPendingChanges()` (de T01) protegía
    prev/next, el breadcrumb y borrar, pero no había ningún listener `popstate` ni
    `beforeunload` en `TicketDetailPage.tsx` — pulsar Back nativo navegaba a `/tickets` al
    instante sin confirmación, con la edición perdida. La app usa `<BrowserRouter>` (v7.15,
    confirmado en `App.tsx`), no un data router, así que `useBlocker`/`unstable_usePrompt` no
    están disponibles — se implementó el patrón manual estándar para `BrowserRouter`: un
    `useEffect` (activo solo mientras `editing` es `true`) añade un listener `popstate` que
    hace `history.pushState` inmediato (neutraliza la navegación atrás ya ocurrida) y
    muestra el mismo `window.confirm` que ya usa `confirmPendingChanges()`; si el usuario
    confirma, `navigate(-1)`; si cancela, no hace nada más (el `pushState` ya dejó al usuario
    donde estaba, con la edición intacta). Un segundo `useEffect` añade `beforeunload`
    (`e.preventDefault(); e.returnValue = ''`) para cubrir cierre de pestaña/recarga/URL
    tecleada (diálogo nativo del navegador, sin control sobre su texto). Ambos listeners se
    añaden y quitan en el `useEffect`, sin quedar nunca activos cuando no hay nada que
    proteger.
    - **Verificado en navegador real** (brave-devtools, `navigate_page` con `type: "back"` y
      `type: "reload"`, reproduciendo exactamente el repro del Critic, stack Rust real
      `mcp-gateway:8090` + `agent` instancia `890N-KMD4` + `frontend:5173`): editando un
      ticket con un cambio sin guardar, `back` con el diálogo puesto a `dismiss` → la
      navegación se bloquea (timeout esperado), la URL permanece en `/tickets/:id` y el
      campo editado sigue con su valor; el mismo `back` con el diálogo a `accept` → navega
      correctamente a `/tickets`. Mismo patrón confirmado con `reload` (dismiss bloquea,
      accept recarga). Con `editing=false` (tras "Cancelar"), un `reload` con `dismiss` no
      muestra ningún diálogo — confirma que los listeners se desactivan cuando no hay nada
      que proteger (sin fuga de listeners globales).
  - **Hallazgo 2 (alto) — un chunk de ruta fallido (offline o hash obsoleto tras un deploy)
    dejaba toda la app en blanco, sin recuperación.** El code-splitting de T09 (`React.lazy`
    + un único `<Suspense>` en `App.tsx`) no tenía ningún `ErrorBoundary` — un fallo de
    `import()` dinámico (offline, o chunk-hash rotado tras un deploy con una pestaña vieja
    abierta) desmontaba sidebar+topbar+todo. Se añadió una clase `RouteErrorBoundary`
    (`componentDidCatch`/`getDerivedStateFromError` exigen clase, no función) envolviendo el
    `<Suspense>` en `App.tsx`, deliberadamente mínima: un mensaje centrado ("No se pudo
    cargar esta página.") + botón "Recargar" (`window.location.reload()`, la recuperación
    más simple y fiable para un chunk obsoleto/offline, ya que relee `index.html` con
    referencias de chunk frescas). No se intentó distinguir offline/chunk-obsoleto/otro error
    de render — un único boundary con recarga basta para el alcance de este hallazgo.
    - **Verificado en navegador real** (brave-devtools, `emulate` con `networkConditions:
      "Offline"`, reproduciendo el repro exacto del Critic): con la app cargada, offline, y
      navegando a una ruta sin chunk aún descargado en esta sesión (`Catálogos`) — **repro
      real logrado sin forzarlo artificialmente** (no estaba cacheado): antes hubiera dejado
      la página en blanco; con el fix, se renderiza el fallback con el mensaje y el botón.
      Volviendo a conectividad (`networkConditions: "Fast 4G"`) y pulsando "Recargar" → la
      app se recupera limpiamente, navega a `/catalogs` con su contenido real.
  - **Hallazgo 3 (medio) — la reescritura ARIA de T08 en `Combobox.tsx` rompía el orden de
    tabulación y dejaba el desplegable abierto tras salir con Tab.** Las opciones eran
    `<button>` reales en la secuencia de tabulación (Tab desde el input entraba en cada
    opción en vez de saltar al siguiente campo real), violando el patrón "foco virtual" de
    ARIA 1.2 combobox. `Escape` solo estaba en el `onKeyDown` del input, así que una vez el
    foco real había derivado a una opción (por el bug anterior), `Escape` no hacía nada y el
    desplegable podía quedar visiblemente abierto sobre la fila siguiente.
    - **Fix de foco virtual**: las opciones (y el botón "crear nuevo") ganan `tabIndex={-1}`
      (excluidas de la secuencia de tabulación) y `onMouseDown={(e) => e.preventDefault()}`
      (el click sigue funcionando — `onClick` no se ve afectado — pero ya no roba el foco
      del input, que ya tenía `aria-activedescendant` apuntando a la opción activa desde
      T08). El resaltado visual pasa de depender del foco real a un atributo `data-active`
      (mismo patrón `[data-active="true"]` que ya usa el resto de la app — `.tab`,
      `.segmented button`, `.nav-item`) con la misma regla de fondo que ya tenía `:hover`.
    - **Hallazgo propio durante la verificación en vivo, no parte del reporte original del
      Critic, diagnosticado y corregido en el mismo pase**: cerrar el desplegable
      simplemente en `onBlur` (incluso diferido a un macrotask para evitar la carrera con el
      click en una opción) rompía la propia navegación nativa por Tab del navegador — Tab
      desde el input terminaba en `<body>` (con el cierre diferido) o en el propio
      contenedor `role="listbox"` (sin ningún cierre), nunca en el siguiente campo real
      (el botón "Normalizar"), reproducido de forma determinista con brave-devtools
      (`press_key`) y aislado con una réplica mínima del DOM que descartó la estructura/CSS
      como causa. Fix: `Tab`/`Shift+Tab` se maneja explícitamente en `handleKeyDown` con
      `flushSync` (de `react-dom`) para cerrar el desplegable de forma síncrona *antes* de
      que el navegador ejecute la acción por defecto de `Tab` (no se hace `preventDefault`,
      así que el navegador sigue decidiendo el foco, pero ya contra el DOM actualizado).
      `onBlur` se conserva como respaldo defensivo diferido para cualquier otra vía de
      pérdida de foco (ya cubierta en la práctica por el listener de click-fuera existente y
      por el `onMouseDown` de las opciones).
    - **Verificado en navegador real** (brave-devtools, combinación de `click`/`fill`/
      `press_key` reales y `evaluate_script` para inspección): `Tab` tras `ArrowDown` dentro
      del combobox de una línea de ticket aterriza en el botón "Normalizar" (confirmado
      `focusable focused` en el snapshot de accesibilidad) con el desplegable cerrado
      (sin `aria-expanded`, sin `listbox` en el árbol). `Escape` cierra el desplegable
      manteniendo el foco en el input. Click de ratón en una opción (`Leche entera`) sigue
      seleccionando correctamente (valor actualizado, categoría auto-rellenada, foco
      permanece en el input por el `preventDefault` del `mousedown`).
  - **Confirmado explícitamente como NO roto, sin tocar** (del veredicto del Critic):
    navegación por teclado en filas seleccionables de T10 (re-testeado en filas 2/3),
    `receivedDate` nulo/ausente (no puede ocurrir, columna `NOT NULL DEFAULT
    CURRENT_TIMESTAMP` + guardas existentes), CTAs de `EmptyState` (funcionales), consistencia
    visual T05/T06/T08, validación de split server-side (hueco menor no bloqueante y fuera
    de alcance: qty×price de línea no se re-valida server-side, pero la UI nunca permite
    editar `lineTotal` directamente, así que el riesgo es bajo — no se tocó, según
    instrucción explícita).
  - **Verificación completa**: `npx tsc -b` limpio en los 3 pases de edición. `npm run lint`:
    36 warnings / 0 errores en los 3 pases — mismo baseline que T01-T10, sin warnings
    nuevos en ningún archivo tocado (`TicketDetailPage.tsx`, `App.tsx`, `Combobox.tsx`,
    `styles.css`). `npm run build`: éxito en los 2 builds ejecutados, sin errores (el build
    escribe en `mcp-gateway/public/` por la configuración de Vite; esos ficheros quedaron
    modificados en el árbol de trabajo pero **no se añadieron al commit**, fuera del
    allowed-edit-surface — re-sincronizar `mcp-gateway/public/` no es tarea de este pase).
    Verificación en navegador real completa para los 3 hallazgos (ver detalle en cada uno,
    stack Rust real `mcp-gateway:8090` + `agent` instancia `890N-KMD4` + `frontend:5173`,
    login `admin`/`admin123`, instancia y ticket de prueba creados específicamente para
    esta verificación — no se reutilizó ninguna instancia de sesiones anteriores). Los 3
    procesos arrancados para esta verificación se pararon limpiamente al terminar
    (confirmado con `ps aux`, sin procesos residuales propios; el `mcp-server` preexistente
    de otro proceso en el puerto `18099`, de un agente concurrente trabajando en un hallazgo
    distinto del backend Rust, se dejó intacto). **T11 (frontend): implementado y
    verificado** (ver hash del commit en el historial de la rama).
