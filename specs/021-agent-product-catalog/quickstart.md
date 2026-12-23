# Quickstart: validar el catálogo de productos a través del agente remoto

1. Crear un artículo genérico sin `origin` → `200`, `origin: "Manual"`.
2. Crear otro con el mismo `name` → `409` (FR-001).
3. Crear una categoría, editarla → cambios persisten.
4. Crear una equivalencia manual, listarla filtrada por `genericArticleId` → aparece.
5. Borrar la equivalencia → deja de aparecer en el listado.
6. `GET` sobre ids inexistentes de los 3 recursos → `404`.
7. `dotnet test` sigue en verde.
