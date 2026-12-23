# Quickstart: validar ajustes generales a través del agente remoto

1. `GET /api/settings` → `200`, lista (puede estar vacía).
2. `PUT /api/settings` con una clave nueva → `200`, `GET` posterior la incluye.
3. `PUT /api/settings` con la misma clave y otro valor → el valor se actualiza (upsert).
4. `dotnet test` sigue en verde.
