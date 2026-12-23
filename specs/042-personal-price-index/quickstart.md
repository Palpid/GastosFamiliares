# Quickstart: Evolución de precios e IPC personal

## Escenario 1 — Evolución de precio de un artículo (US1)

1. Sembrar 3 compras del mismo `generic_article_id` en fechas distintas con cantidades distintas
   (p. ej. 1kg, 2kg, 1.5kg de "Arroz" a precios de línea distintos).
2. Consultar `GET /api/price-index/evolution?genericArticleId=<id>` → verificar que cada punto
   muestra precio por Kg (no el importe de línea), y que min/media/máx/último son coherentes.
3. Sembrar una línea sin `unit` reconocido (o `quantity` inválida) del mismo artículo → verificar
   que se excluye del cálculo y `excludedLinesCount` la cuenta.

## Escenario 2 — Gasto vs precio (US2)

1. Sembrar el mismo artículo en 2 periodos: mismo precio unitario, el doble de cantidad en el
   periodo 2.
2. Consultar `GET /api/price-index/spend-decomposition?genericArticleId=<id>&period1From=...` →
   verificar `priceEffect ≈ 0` y `quantityEffect ≈ Δgasto` completo.
3. Repetir con precio distinto, misma cantidad → verificar el efecto inverso.
4. Consultar a nivel de `categoryId` con un artículo nuevo que solo aparece en el periodo 2 →
   verificar que su gasto completo cae en `habitsEffect`, no en `priceEffect`.

## Escenario 3 — IPC personal (US3)

1. `PUT /api/price-index/settings` con un periodo base de un mes con varias compras de 2-3
   artículos distintos.
2. `GET /api/price-index/ipc?toDate=<mes-siguiente>` → verificar `indexValue`, `baseFromDate`/
   `baseToDate` explícitos, y la lista de `contributors` ordenada por contribución.
3. Dejar de comprar un artículo de la cesta base y empezar a comprar otro de la misma categoría en
   su lugar → verificar que aparece como `substitution` en su contribuyente, con
   `fromArticleId`/`toArticleId`/`effectiveDate`, y que el índice no da un salto artificial de
   nivel de precio en el periodo del cambio.
4. Consultar sin haber configurado el periodo base → verificar error explícito, no un índice
   calculado con un periodo por defecto silencioso.

## Escenario 4 — Comparación entre establecimientos (US4)

1. Sembrar el mismo artículo comprado en 2 proveedores/ubicaciones distintas con presentaciones de
   distinto tamaño (p. ej. una botella de 1L y un pack de 6×330ml del mismo tipo de bebida).
2. Consultar `GET /api/price-index/establishment-comparison?genericArticleId=<id>` → verificar que
   el precio mostrado ya está normalizado por litro en ambos casos, comparable de verdad.

## Validación de regresión

- `cargo test` en `agent/` y `mcp-gateway/` limpio; `reports.rs::comparacion_precio_articulo`
  (specs/041) sigue funcionando igual, sin tocar (research.md Decisión 5).
- `npm run build`/`lint` en `frontend/` limpios.
