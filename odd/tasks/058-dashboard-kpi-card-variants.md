# Feature: Identidad visual por card en los KPIs del Dashboard

## Objetivo

Cerrar un gap real de 056: el usuario comparó el Dashboard real contra el prototipo y lo vio
"corriente" frente al prototipo. Verificado con `codegraph_explore` + `git show` del prototipo
(`feature/055-visual-redesign-gauntlet:"Docs/Gastos Familiares/styles.css"`): 056 solo portó el
color condicional al *texto* del valor (`var(--warn)`/`var(--danger)` en `.kpi-value`), pero el
prototipo tiñe el **fondo completo de la card** (`.kpi-accent`/`.kpi-warn`/`.kpi-danger`), le suma
elevación al hover (`translateY(-2px)` + sombra) en las interactivas, y una entrada animada
escalonada (`fadeIn` con `animation-delay` por índice). El real se quedó con un comentario propio
(specs/051, `frontend/src/styles.css:990-991`) que decía explícitamente "ningún color nuevo,
decorativo" — decisión que el usuario ahora quiere revertir para estas cards en favor del
tratamiento del prototipo.

## Alcance

1. **`frontend/src/styles.css`**: variantes `.kpi-accent`/`.kpi-warn`/`.kpi-duplicate` (tinte de
   fondo + borde con `color-mix`, mismo patrón que `.badge-warn`/`.badge-duplicate` ya existentes),
   `.kpi-interactive` con elevación al hover, y animación `fadeIn` (ya definida en el archivo) con
   `animation-delay` escalonado en `.kpi-hero` y en las cards de `.kpi-row`. Todos los tokens de
   color (`--accent-bg`, `--warn-bg`, `--duplicate`, `--duplicate-bg`) ya existían en ambos temas
   (claro/oscuro) — no hizo falta añadir ninguno.
2. **`frontend/src/widgets/KpiWidget.tsx`**: aplicar las clases nuevas —
   - `.kpi-hero` → siempre `kpi-accent` (métrica primaria, sin condición).
   - "Pendientes de revisión" → `kpi-warn kpi-interactive` solo si `pendingCount > 0`.
   - "Posibles duplicados" → `kpi-duplicate` solo si `duplicateCount > 0`, y el texto del valor
     pasa de `var(--danger)` a `var(--duplicate)` (el prototipo usa su propio token ámbar para
     duplicados, no el rojo de error — un posible duplicado es una señal a revisar, no un fallo).
   - "Tickets validados" sin variante, igual que en el prototipo (card neutra).

## Fuera de alcance

- Cualquier otro widget del Dashboard (ya verificados contra el prototipo en 056: evolución
  temporal, aportación vs gasto, donut de categorías).
- Revertir la jerarquía hero+secundarias de specs/051 — solo se cambia el color de fondo de las
  cards existentes, no el layout.

## Verificación aplicable

- `cd frontend && npx tsc -b && npx eslint src/widgets/KpiWidget.tsx` — sin errores.
- Dev server real (`npm run dev`, puerto 5173) + navegador contra instancia local (`HVXW-NE3X`)
  con datos reales, en modo claro y oscuro.

## Tareas

- [x] T01 — Builder: CSS + JSX según el diseño de arriba.

      **Verificación realizada:**
      - `npx tsc -b` → sin errores. `npx eslint src/widgets/KpiWidget.tsx` → 0 errores.
      - Verificado en vivo en `http://localhost:5173/HVXW-NE3X/dashboard` (reinicio del dev
        server tras un error de HMR preexistente no relacionado con este cambio — módulo
        `EvolutionChart` con caché stale, resuelto reiniciando Vite): en Noviembre 2026 (36
        pendientes, 0 duplicados) la card "Pendientes de revisión" se tiñe de ámbar con hover
        elevado, "Posibles duplicados" queda neutra; en Septiembre 2026 (0 pendientes, 380
        validados de 380) ambas cards condicionales vuelven a neutro y la card hero mantiene su
        tinte cálido permanente. Confirmado en modo oscuro y claro. Sin errores de consola nuevos
        (network: único 404 es `favicon.ico`, preexistente).
