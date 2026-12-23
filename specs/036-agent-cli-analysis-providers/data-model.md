# Data Model: Análisis real de tickets vía proveedores CLI (visión)

Sin entidades de datos nuevas ni migraciones de esquema — esta spec solo extiende estructuras Rust
internas ya existentes en `agent/src/domain/`.

## `CatalogEntry` (existente, `ai_providers.rs`) — una entrada nueva, sin cambio de forma

Se añade a `VISION_PROVIDERS`:

```rust
CatalogEntry {
    id: "codex-cli",
    name: "Codex CLI (suscripción propia, coste cero)",
    model: "",
    base_url: "",
    kind: "Cli",
    command: "codex",
}
```

Mismo shape que la entrada `"claude-code-cli"` ya existente — ningún campo nuevo en el struct.

## `VisionConfig` (existente, `vision_processing.rs`) — dos campos nuevos

```rust
pub struct VisionConfig {
    pub api_key: String,      // ya existente
    pub model: String,        // ya existente
    pub base_url: String,     // ya existente
    pub provider_name: String,// ya existente
    pub kind: String,         // NUEVO — "Http" | "Cli", de CatalogEntry.kind
    pub command: String,      // NUEVO — comando a invocar si kind == "Cli"
}
```

Poblado por `resolve_config` desde el `CatalogEntry` correspondiente (`kind`/`command` vacíos por
defecto si el proveedor activo no está en catálogo — un proveedor `"custom"` no puede ser `"Cli"`,
mismo comportamiento implícito ya vigente en `test_connection`).

## `FiscalExtractionResult` / `FiscalLineExtraction` (existentes) — sin cambios

El resultado de `analyze_image_cli` (nuevo) MUST deserializar exactamente al mismo tipo que ya
produce `analyze_image` (HTTP) — es el contrato central de la spec (FR-002). Sin campos nuevos.

## Nueva función interna: `analyze_image_cli`

No es una entidad de datos, pero fija su firma aquí por ser el punto de extensión central:

```rust
/// Analiza un ticket invocando un proveedor CLI de visión (Claude Code, Codex) como subproceso
/// no interactivo. Mismo contrato de error que `analyze_image`: cualquier fallo (proceso no
/// encontrado, timeout, salida inválida) vuelve como `Err(String)`, nunca hace panic.
pub async fn analyze_image_cli(
    provider_id: &str,      // "claude-code-cli" | "codex-cli" — decide los argumentos exactos
    command: &str,          // "claude" | "codex"
    image_path: &str,       // header.image_path, ya en disco
    catalog_json: Option<&str>,
) -> Result<FiscalExtractionResult, String>
```
