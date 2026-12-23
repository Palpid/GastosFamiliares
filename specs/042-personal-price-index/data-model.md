# Data Model: Evolución de precios e IPC personal

Sin migraciones nuevas — todo se apoya en columnas/tablas ya existentes (`ticket_lines`,
`generic_articles`, `categories`, `tickets`, `providers`, `locations`, `settings`). Ver
research.md Decisión 1 para por qué no hace falta una columna de "unidad canónica" nueva.

## Normalización de precio unitario (interna, no persistida)

Para cada `ticket_line` con `quantity > 0` y `unit` en el vocabulario reconocido
(`"U."|"Kg"|"g"|"L"|"ml"|"m"`, research.md Decisión 1):

```rust
struct NormalizedLine {
    ticket_id: i64,
    ticket_date: String,
    generic_article_id: i64,
    provider_id: Option<i64>,
    location_id: Option<i64>,
    unit_family: UnitFamily,       // Mass | Volume | Length | Count
    normalized_quantity: f64,      // convertida a la unidad canónica de su familia
    unit_price_normalized: f64,    // line_total / normalized_quantity
}

enum UnitFamily { Mass, Volume, Length, Count }
```

Una línea que no cumpla las condiciones anteriores no genera `NormalizedLine` — se cuenta aparte
como "sin comparación válida" (FR-003) y se reporta su número, nunca se omite en silencio total.

## `ArticlePriceEvolution` (US1)

```rust
pub struct PricePoint {
    pub ticket_id: i64,
    pub date: String,
    pub unit_price_normalized: f64,
    pub unit_family: String,       // "Kg" | "L" | "m" | "U." — la canónica, no la de captura
    pub provider_id: Option<i64>,
}

pub struct ArticlePriceEvolution {
    pub generic_article_id: i64,
    pub points: Vec<PricePoint>,
    pub min_price: Option<f64>,
    pub avg_price: Option<f64>,
    pub max_price: Option<f64>,
    pub last_price: Option<f64>,
    pub excluded_lines_count: i64, // FR-003: nº de líneas sin comparación válida en el rango
}
```

`min/avg/max/last` son `None` si `points` está vacío (ningún dato normalizable) — nunca un `0.0`
que se confundiría con un precio real.

## `SpendDecomposition` (US2)

```rust
pub struct ArticleSpendDecomposition {
    pub generic_article_id: i64,
    pub spend_period_1: f64,
    pub spend_period_2: f64,
    pub price_effect: f64,         // research.md Decisión 2
    pub quantity_effect: f64,
    pub habits_only: bool,         // true si el artículo solo tiene datos en un periodo
}

pub struct CategorySpendDecomposition {
    pub category_id: i64,
    pub spend_period_1: f64,
    pub spend_period_2: f64,
    pub price_effect: f64,         // suma de price_effect de los artículos con datos en ambos periodos
    pub quantity_effect: f64,
    pub habits_effect: f64,        // gasto de artículos presentes en un solo periodo
    pub articles: Vec<ArticleSpendDecomposition>,
}
```

## `PersonalPriceIndex` (US3)

```rust
pub struct PriceIndexSettings {
    pub base_from_date: Option<String>,  // settings: "PriceIndex:BaseFromDate"
    pub base_to_date: Option<String>,    // settings: "PriceIndex:BaseToDate"
}

pub struct BasketSubstitution {
    pub from_article_id: i64,
    pub to_article_id: i64,
    pub effective_date: String,          // t* de research.md Decisión 4
}

pub struct IndexContributor {
    pub generic_article_id: i64,
    pub label: String,
    pub base_weight: f64,                // p_i,0 * q_i,0 / denominador, en %
    pub contribution_to_change: f64,     // cuánto del cambio del índice explica este artículo
    pub substitution: Option<BasketSubstitution>,
}

pub struct PersonalPriceIndex {
    pub base_from_date: String,
    pub base_to_date: String,
    pub period_from: String,
    pub period_to: String,
    pub index_value: f64,                // 100 = igual que el periodo base
    pub contributors: Vec<IndexContributor>, // ordenados por |contribution_to_change| desc
}
```

Sin `PriceIndexSettings` configurado, el endpoint del índice devuelve un error explícito de
validación ("configura primero el periodo base") — nunca asume un periodo base por defecto en
silencio (FR-007a).

## `EstablishmentPriceComparison` (US4)

```rust
pub struct EstablishmentPrice {
    pub label: String,             // nombre de location si existe, si no el de provider (specs/041 Decisión 6)
    pub unit_price_normalized: f64,
    pub unit_family: String,
    pub occurrences: i64,
}

pub struct EstablishmentPriceComparison {
    pub generic_article_id: i64,
    pub establishments: Vec<EstablishmentPrice>,
    pub excluded_lines_count: i64,
}
```

research.md Decisión 5: convive con `reports.rs::comparacion_precio_articulo` (specs/041) sin
sustituirla; esta es la versión con normalización real de unidad.
