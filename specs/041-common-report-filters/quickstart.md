# Quickstart: Informes oficiales y filtros comunes

## Escenario 1 — Filtro común en cualquier informe (US1)

1. Abrir cualquier pantalla de informe existente → verificar que la barra de filtros (periodo,
   tipo de movimiento, pagador, receptor de ingreso, beneficiario del gasto, categoría, artículo
   genérico, establecimiento, cuenta, origen, estado de validación) es visible sin abrir ningún
   menú.
2. Aplicar un filtro de miembro + rango de fechas → verificar que el resultado se acota y el
   filtro activo sigue visible.
3. Pulsar "Restablecer" → verificar que todos los filtros vuelven a su valor por defecto (periodo
   = mes actual).
4. Navegar a otro informe compatible → verificar que los filtros aplicables se mantienen; los que
   no aplican (p. ej. artículo genérico en el informe de proveedores) se descartan sin error.
5. Aplicar una combinación sin datos → verificar el mensaje explícito de "sin datos", no una
   tabla vacía.
6. Pulsar sobre un total agregado → verificar que se accede al detalle de movimientos.

## Escenario 2 — Ingresos/gastos/ahorro (US2)

1. Con ingresos y gastos de al menos 2 meses consecutivos, y una transferencia interna ya marcada
   (`specs/039`), consultar `POST /api/reports` con `reportType: "IngresosGastosAhorro"`.
2. Verificar ingresos, gastos, ahorro neto, % ahorro, comparación con el mes anterior.
3. Verificar que la transferencia interna no aparece en ningún total.
4. Sin datos del mismo mes del año anterior → verificar que la comparación interanual se indica
   como no disponible, no como 0%/infinito.

## Escenario 3 — Categorías/artículos/proveedores (US3)

1. Con compras del mismo artículo genérico en 2 establecimientos, consultar
   `ComparacionPrecioArticulo` → verificar el precio medio por establecimiento.
2. Consultar `InformeProveedor` de un proveedor con varias compras → verificar gasto total, nº
   compras, importe medio, desglose por categoría/artículo.

## Escenario 4 — Recurrentes (US4)

1. Sembrar un gasto del mismo importe y proveedor, mismo día del mes, 3 meses consecutivos.
2. Consultar `GET /api/recurring-expenses` → verificar que aparece como propuesta, marcada como
   tal (no como clasificación confirmada).
3. Añadir una 4ª aparición con un importe distinto → verificar `status: "PriceChanged"`.
4. Dejar pasar el periodo esperado sin nueva aparición → verificar `status: "MissingExpected"`.
5. Confirmar que ningún ticket cambió de categoría/estado como efecto de esta consulta.

## Validación de regresión

- `cargo test` en `agent/` limpio; los 5 informes de `specs/026` siguen funcionando igual.
- `npm run build`/`lint` en `frontend/` limpios.
