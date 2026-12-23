# Quickstart: validar informes a través del agente remoto

1. Consultar `AportacionVsGasto` sin fechas → rango por defecto (día 1 del mes actual a hoy, FR-002).
2. Consultar `TopProductos` con datos ya sembrados → `chartData`/`tableData` coherentes.
3. Exportar `TopProductos` → CSV con BOM + cabecera + filas.
4. Exportar un tipo sin datos en el rango → CSV válido, solo el BOM (FR-004).
5. `dotnet test` sigue en verde.
