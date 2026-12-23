# Contrato: operaciones RPC del catálogo de productos

Todas exigen sesión válida.

| Operación | Payload | Respuesta 200 | Errores |
|---|---|---|---|
| `GET /api/categories` | — | `CategoryResponse[]` | — |
| `GET /api/categories/{id}` | — | `CategoryResponse` | `404` |
| `POST /api/categories` | `CreateCategoryRequest` | `CategoryResponse` | — |
| `PUT /api/categories/{id}` | `UpdateCategoryRequest` | `CategoryResponse` | `404` |
| `DELETE /api/categories/{id}` | — | vacío | `404` |
| `GET /api/genericarticles` | — | `GenericArticleResponse[]` | — |
| `GET /api/genericarticles/{id}` | — | `GenericArticleResponse` | `404` |
| `POST /api/genericarticles` | `CreateGenericArticleRequest` | `GenericArticleResponse` | `409` si el nombre ya existe (FR-001) |
| `PUT /api/genericarticles/{id}` | `UpdateGenericArticleRequest` | `GenericArticleResponse` | `404` |
| `DELETE /api/genericarticles/{id}` | — | vacío | `404` |
| `GET /api/articleequivalences` | `{ genericArticleId? }` en el body | `EquivalenceResponse[]` | — |
| `POST /api/articleequivalences` | `CreateEquivalenceRequest` | `EquivalenceResponse` | — |
| `DELETE /api/articleequivalences/{id}` | — | vacío | `404` |
