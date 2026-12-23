# Data Model: Informes oficiales y filtros comunes

Sin migraciones nuevas — todo se apoya en columnas/tablas ya existentes (`tickets`,
`ticket_lines`, `expense_splits`, `contribution_splits`, `categories`, `generic_articles`,
`providers`, `locations`, `bank_accounts`).

## `ReportFilter` (Rust, ampliado)

```rust
pub struct ReportFilter {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub group_by: Option<String>,          // ya existente
    pub generic_article_id: Option<i64>,   // renombrado de article_id (más explícito)
    pub movement_type: Option<String>,     // "Gasto" | "Ingreso"
    pub payer_member_id: Option<i64>,      // expense_splits.member_id
    pub income_recipient_member_id: Option<i64>,  // contribution_splits.member_id
    pub expense_beneficiary_member_id: Option<i64>, // ticket_line_attributions.member_id (specs/040) o expense_splits si sin atribución de línea
    pub category_id: Option<i64>,          // resuelve subárbol, ver research.md Decisión 2
    pub product_text: Option<String>,      // ticket_lines.original_text LIKE
    pub provider_id: Option<i64>,
    pub location_id: Option<i64>,
    pub establishment_type: Option<String>, // providers.type
    pub account_id: Option<i64>,           // tickets.payment_account_id
    pub origin: Option<String>,            // tickets.entry_method
    pub validation_status: Option<String>, // tickets.validation_status
    pub reconciliation_status: Option<String>, // "Reconciled" (bank_reconciliations) | "Unreconciled"
}
```

`article_id`/`generic_article_id` se mantiene compatible: el nombre de campo cambia pero el
JSON sigue aceptando el valor existente donde ya se usaba (`ConsumoArticulo`).

*(Sin campo de "estado de posible duplicado" — ver research.md Decisión 3: no hay ningún dato de
ticket que ese filtro pudiera acotar.)*

## Nuevos tipos de informe (`reports.rs::get_report`, mismo despacho genérico)

- `"IngresosGastosAhorro"` (US2): ingresos, gastos, ahorro neto, % ahorro, comparación periodo
  anterior + interanual.
- `"EvolucionCategoria"` (US3): evolución temporal de gasto de una categoría (extiende
  `evolucion_temporal` con `category_id`).
- `"ComparacionPrecioArticulo"` (US3): precio medio de un artículo genérico por
  proveedor/establecimiento.
- `"InformeProveedor"` (US3): gasto total, nº compras, importe medio, desglose por
  categoría/artículo de un proveedor.

## Propuesta de gasto recurrente (US4, solo lectura, calculada bajo demanda)

```rust
pub struct RecurringExpenseProposal {
    pub group_key: String,           // provider_id o generic_article, lo que agrupó
    pub label: String,               // nombre a mostrar (proveedor o artículo)
    pub occurrences: Vec<RecurringOccurrence>,
    pub periodicity_days: i64,       // ~7/30/365 detectado
    pub variable_amount: bool,
    pub status: RecurringStatus,     // Active | PriceChanged | MissingExpected
}

pub struct RecurringOccurrence {
    pub ticket_id: i64,
    pub date: String,
    pub amount: f64,
}
```

No se persiste en ninguna tabla — ver research.md Decisión 5.
