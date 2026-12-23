# Data Model: Prompts MCP estándar

## Migración nueva (aditiva)

```sql
CREATE TABLE IF NOT EXISTS mcp_prompts (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    name             TEXT NOT NULL UNIQUE,
    description      TEXT,
    content          TEXT NOT NULL,
    arguments        TEXT NOT NULL DEFAULT '[]', -- JSON: [{"name","description","required"}]
    is_public        INTEGER NOT NULL DEFAULT 0,
    is_factory       INTEGER NOT NULL DEFAULT 0,
    factory_content  TEXT,                       -- solo si is_factory=1 (FR-010a)
    created_at       TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at       TEXT NOT NULL DEFAULT (datetime('now'))
);
```

Ver research.md Decisión 3 — tabla nueva porque no hay ningún dato de negocio existente que
reutilizar (a diferencia de specs/038-042).

## `PromptArgument` (JSON embebido en `arguments`)

```rust
pub struct PromptArgumentDef {
    pub name: String,
    pub description: Option<String>,
    pub required: bool,
}
```

## `McpPrompt` (Rust, `domain::mcp_prompts`)

```rust
pub struct McpPrompt {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub content: String,
    pub arguments: Vec<PromptArgumentDef>,
    pub is_public: bool,
    pub is_factory: bool,
    pub has_factory_original: bool, // true si factory_content existe y difiere de content
}
```

`has_factory_original` es lo que decide si el backoffice ofrece el botón "Restaurar" (Edge Case:
un prompt no de fábrica nunca lo ofrece; uno de fábrica sin editar tampoco, porque no hay nada que
restaurar).

## Petición de creación/edición (`CreatePromptInput`/`UpdatePromptInput`)

```rust
pub struct PromptInput {
    pub name: String,
    pub description: Option<String>,
    pub content: String,
    pub arguments: Vec<PromptArgumentDef>,
}
```

Validación (FR-007): `name` único entre los prompts activos — un `INSERT`/`UPDATE` que choque con
otro nombre existente devuelve un error de validación explícito, no un `INSERT OR REPLACE` ni un
sufijo automático.

## Resolución de un prompt para MCP (`ResolvedPrompt`)

```rust
pub struct ResolvedPrompt {
    pub name: String,
    pub description: Option<String>,
    pub content: String, // ya con los {{argumento}} sustituidos (research.md Decisión 4)
}
```

Devuelto por `GET /api/mcp-prompts/public/{name}` — solo si `is_public = true`; un prompt privado
o inexistente responde con el mismo "no encontrado" (FR-002/Edge Cases: nunca hay forma de
distinguir "existe pero es privado" de "no existe" desde fuera).
