# Quickstart: validar proveedores y ubicaciones a través del agente remoto

1. Crear un proveedor con tipo `"Supermercado"` → `200`, catálogo de tipos tiene 1 entrada.
2. Crear otro proveedor con tipo `"supermercado"` (distinta capitalización) → `200`, catálogo
   sigue con 1 sola entrada de tipo.
3. Crear una ubicación para el proveedor del paso 1 → `200`, vinculada correctamente.
4. Intentar borrar el proveedor del paso 1 (tiene una ubicación) → `409` con el conteo.
5. Borrar la ubicación del paso 3, luego borrar el proveedor → `200`.
6. `GET /api/providers/{id}` y `GET /api/locations/{id}` sobre ids inexistentes → `404`.
7. `dotnet test` sigue en verde (no regresión).
