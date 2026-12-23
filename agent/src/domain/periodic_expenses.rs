//! Gastos periódicos (`specs/023-agent-periodic-expenses`): CRUD + generación automática de
//! tickets en segundo plano. Mismo modelo de negocio que `PeriodicExpenseUseCases`/
//! `PeriodicExpenseGeneratorService` del backend .NET.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use time::{Date, Duration, Month};

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SplitDto {
    pub member_id: i64,
    pub percentage: f64,
    pub amount: f64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PeriodicExpenseResponse {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub amount: f64,
    pub periodicity: String,
    pub next_date: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub is_active: bool,
    pub expense_splits: Vec<SplitDto>,
    pub contribution_splits: Vec<SplitDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodicExpenseRequest {
    pub name: String,
    pub description: Option<String>,
    pub amount: f64,
    pub periodicity: String,
    pub next_date: String,
    pub category_id: Option<i64>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub expense_splits: Vec<SplitDto>,
    #[serde(default)]
    pub contribution_splits: Vec<SplitDto>,
}

fn default_true() -> bool {
    true
}

fn get_header(conn: &Connection, id: i64) -> Result<Option<(String, Option<i64>)>, DomainError> {
    conn.query_row(
        "SELECT name, category_id FROM periodic_expenses WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .map_err(DomainError::from)
}

fn load_splits(
    conn: &Connection,
    table: &str,
    periodic_expense_id: i64,
) -> Result<Vec<SplitDto>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT member_id, percentage, amount FROM {table} WHERE periodic_expense_id = ?1 ORDER BY id"
    ))?;
    let rows = stmt.query_map([periodic_expense_id], |row| {
        Ok(SplitDto {
            member_id: row.get(0)?,
            percentage: row.get(1)?,
            amount: row.get(2)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(DomainError::from)
}

fn insert_splits(
    conn: &Connection,
    table: &str,
    periodic_expense_id: i64,
    splits: &[SplitDto],
) -> Result<(), DomainError> {
    for s in splits {
        conn.execute(
            &format!("INSERT INTO {table} (periodic_expense_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)"),
            rusqlite::params![periodic_expense_id, s.member_id, s.percentage, s.amount],
        )?;
    }
    Ok(())
}

/// (id, name, description, amount, periodicity, next_date, category_id, is_active) — fila cruda
/// antes de resolver el nombre de categoría y cargar los repartos.
type PeriodicExpenseRow = (
    i64,
    String,
    Option<String>,
    f64,
    String,
    String,
    Option<i64>,
    i64,
);

fn map_response_row(row: &Row) -> rusqlite::Result<PeriodicExpenseRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
    ))
}

const PE_COLUMNS: &str =
    "id, name, description, amount, periodicity, next_date, category_id, is_active";

fn to_response(
    conn: &Connection,
    row: PeriodicExpenseRow,
) -> Result<PeriodicExpenseResponse, DomainError> {
    let (id, name, description, amount, periodicity, next_date, category_id, is_active) = row;
    let category_name = match category_id {
        Some(cid) => conn
            .query_row("SELECT name FROM categories WHERE id = ?1", [cid], |r| {
                r.get(0)
            })
            .optional()?,
        None => None,
    };
    Ok(PeriodicExpenseResponse {
        id,
        name,
        description,
        amount,
        periodicity,
        next_date,
        category_id,
        category_name,
        is_active: is_active != 0,
        expense_splits: load_splits(conn, "periodic_expense_expense_splits", id)?,
        contribution_splits: load_splits(conn, "periodic_expense_contribution_splits", id)?,
    })
}

pub fn list(conn: &Connection) -> Result<Vec<PeriodicExpenseResponse>, DomainError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {PE_COLUMNS} FROM periodic_expenses ORDER BY name"
    ))?;
    let rows: Vec<_> = stmt
        .query_map([], map_response_row)?
        .collect::<Result<_, _>>()?;
    rows.into_iter().map(|row| to_response(conn, row)).collect()
}

pub fn get(conn: &Connection, id: i64) -> Result<PeriodicExpenseResponse, DomainError> {
    let row = conn
        .query_row(
            &format!("SELECT {PE_COLUMNS} FROM periodic_expenses WHERE id = ?1"),
            [id],
            map_response_row,
        )
        .optional()?;
    let Some(row) = row else {
        return Err(DomainError::NotFound);
    };
    to_response(conn, row)
}

/// Igual que `Enum.Parse<Periodicity>` del backend .NET: rechaza en la frontera de la API
/// cualquier valor no reconocido, para que nunca llegue a BD un valor que luego rompa la
/// generación (FR-003 de `specs/023`).
fn validate_periodicity(periodicity: &str) -> Result<(), DomainError> {
    match periodicity {
        "Weekly" | "Monthly" | "Quarterly" | "Yearly" => Ok(()),
        other => Err(DomainError::Validation(format!(
            "Periodicidad desconocida: {other}"
        ))),
    }
}

pub fn create(
    conn: &Connection,
    request: PeriodicExpenseRequest,
) -> Result<PeriodicExpenseResponse, DomainError> {
    validate_periodicity(&request.periodicity)?;
    conn.execute(
        "INSERT INTO periodic_expenses (name, description, amount, periodicity, next_date, category_id, is_active) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![request.name, request.description, request.amount, request.periodicity, request.next_date, request.category_id, request.is_active as i64],
    )?;
    let id = conn.last_insert_rowid();
    insert_splits(
        conn,
        "periodic_expense_expense_splits",
        id,
        &request.expense_splits,
    )?;
    insert_splits(
        conn,
        "periodic_expense_contribution_splits",
        id,
        &request.contribution_splits,
    )?;
    get(conn, id)
}

pub fn update(
    conn: &Connection,
    id: i64,
    request: PeriodicExpenseRequest,
) -> Result<PeriodicExpenseResponse, DomainError> {
    if get_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    validate_periodicity(&request.periodicity)?;
    conn.execute(
        "UPDATE periodic_expenses SET name = ?1, description = ?2, amount = ?3, periodicity = ?4, \
         next_date = ?5, category_id = ?6, is_active = ?7 WHERE id = ?8",
        rusqlite::params![
            request.name,
            request.description,
            request.amount,
            request.periodicity,
            request.next_date,
            request.category_id,
            request.is_active as i64,
            id
        ],
    )?;
    conn.execute(
        "DELETE FROM periodic_expense_expense_splits WHERE periodic_expense_id = ?1",
        [id],
    )?;
    conn.execute(
        "DELETE FROM periodic_expense_contribution_splits WHERE periodic_expense_id = ?1",
        [id],
    )?;
    insert_splits(
        conn,
        "periodic_expense_expense_splits",
        id,
        &request.expense_splits,
    )?;
    insert_splits(
        conn,
        "periodic_expense_contribution_splits",
        id,
        &request.contribution_splits,
    )?;
    get(conn, id)
}

pub fn delete(conn: &Connection, id: i64) -> Result<(), DomainError> {
    if get_header(conn, id)?.is_none() {
        return Err(DomainError::NotFound);
    }
    conn.execute(
        "DELETE FROM periodic_expense_expense_splits WHERE periodic_expense_id = ?1",
        [id],
    )?;
    conn.execute(
        "DELETE FROM periodic_expense_contribution_splits WHERE periodic_expense_id = ?1",
        [id],
    )?;
    conn.execute("DELETE FROM periodic_expenses WHERE id = ?1", [id])?;
    Ok(())
}

// --- Generación automática (US2) ------------------------------------------------------------

fn parse_iso_date(s: &str) -> Result<Date, DomainError> {
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 {
        return Err(DomainError::Internal(format!(
            "Fecha con formato inválido: {s}"
        )));
    }
    let year: i32 = parts[0]
        .parse()
        .map_err(|_| DomainError::Internal(format!("Fecha con formato inválido: {s}")))?;
    let month_num: u8 = parts[1]
        .parse()
        .map_err(|_| DomainError::Internal(format!("Fecha con formato inválido: {s}")))?;
    let day: u8 = parts[2]
        .parse()
        .map_err(|_| DomainError::Internal(format!("Fecha con formato inválido: {s}")))?;
    let month = Month::try_from(month_num).map_err(|e| DomainError::Internal(e.to_string()))?;
    Date::from_calendar_date(year, month, day).map_err(|e| DomainError::Internal(e.to_string()))
}

fn format_iso_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        date.month() as u8,
        date.day()
    )
}

fn add_months(date: Date, months: i32) -> Result<Date, DomainError> {
    let total = date.month() as i32 - 1 + months;
    let year = date.year() + total.div_euclid(12);
    let month_index = total.rem_euclid(12);
    let month = Month::try_from((month_index + 1) as u8)
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    let max_day = month.length(year);
    let day = date.day().min(max_day);
    Date::from_calendar_date(year, month, day).map_err(|e| DomainError::Internal(e.to_string()))
}

/// Avanza `nextDate` según la periodicidad (FR-003, research.md R2).
pub fn advance_next_date(current: &str, periodicity: &str) -> Result<String, DomainError> {
    let date = parse_iso_date(current)?;
    let advanced = match periodicity {
        "Weekly" => date + Duration::days(7),
        "Monthly" => add_months(date, 1)?,
        "Quarterly" => add_months(date, 3)?,
        "Yearly" => add_months(date, 12)?,
        other => {
            return Err(DomainError::Validation(format!(
                "Periodicidad desconocida: {other}"
            )))
        }
    };
    Ok(format_iso_date(advanced))
}

/// Miembro registrador fijo de los tickets generados automáticamente (FR-004) — el mismo `id=1`
/// que siembra `storage::seed_admin_if_empty` (`specs/017-remote-local-agent` T008).
const REGISTERED_BY_MEMBER_ID: i64 = 1;

/// Tarea en segundo plano (FR-001, research.md R1): abre su propia conexión SQLite al mismo
/// fichero (WAL, seguro entre conexiones) y ejecuta un ciclo de generación cada hora — la
/// primera ejecución es inmediata al arrancar, igual que `PeriodicExpenseGeneratorService` en
/// .NET (genera y luego espera, no al revés). Nunca termina: un fallo al abrir la conexión o al
/// generar se registra y se reintenta en el siguiente tick, igual que el bucle de reconexión de
/// `main.rs`.
pub async fn run_hourly_loop(db_path: std::path::PathBuf) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
    loop {
        interval.tick().await;
        match crate::storage::open(&db_path) {
            Ok(conn) => {
                let today = format_iso_date(time::OffsetDateTime::now_utc().date());
                match generate_due_expenses(&conn, &today, REGISTERED_BY_MEMBER_ID) {
                    Ok(summary) => tracing::info!(
                        generated = summary.generated,
                        failed = summary.failed,
                        "Ciclo de generación de gastos periódicos completado"
                    ),
                    Err(e) => {
                        tracing::error!(error = ?e, "Ciclo de generación de gastos periódicos falló")
                    }
                }
            }
            Err(e) => {
                tracing::error!(error = %e, "No se pudo abrir la conexión SQLite para el ciclo de generación")
            }
        }
    }
}

pub struct GenerationSummary {
    pub generated: usize,
    pub failed: usize,
}

/// Genera un ticket por cada gasto periódico vencido (FR-002/FR-003), copia sus repartos
/// predefinidos (FR-007), y avanza `nextDate` — solo si el ticket se creó con éxito (FR-006). Un
/// fallo en un gasto concreto no interrumpe el resto del lote (FR-005): se captura y se cuenta,
/// nunca se propaga.
pub fn generate_due_expenses(
    conn: &Connection,
    today: &str,
    registered_by_member_id: i64,
) -> Result<GenerationSummary, DomainError> {
    let due_ids: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM periodic_expenses WHERE is_active = 1 AND next_date <= ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([today], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let mut summary = GenerationSummary {
        generated: 0,
        failed: 0,
    };
    for id in due_ids {
        match generate_one(conn, id, registered_by_member_id) {
            Ok(()) => summary.generated += 1,
            Err(e) => {
                tracing::error!(periodic_expense_id = id, error = ?e, "Fallo al generar ticket desde gasto periódico");
                summary.failed += 1;
            }
        }
    }
    Ok(summary)
}

/// Crea el ticket de una ocurrencia de gasto periódico y avanza `next_date` — extraído de la
/// generación diaria original (`specs/023`) para ser reutilizado también por el vínculo manual a
/// un movimiento bancario (`specs/038-bank-reconciliation`, research.md R6). NO gestiona su
/// propia transacción — el llamador decide el `BEGIN`/`COMMIT`/`ROLLBACK` (la generación diaria y
/// el vínculo manual tienen alcances de transacción distintos: el segundo además inserta una fila
/// de conciliación en el mismo `COMMIT`).
///
/// `ticket_date`/`amount` vienen parametrizados en vez de tomarse siempre de
/// `expense.next_date`/`expense.amount`: la generación diaria los usa tal cual, pero el vínculo
/// manual usa la fecha/importe reales del movimiento bancario (FR-013 de `specs/038`).
fn generate_ticket_and_advance(
    conn: &Connection,
    periodic_expense_id: i64,
    ticket_date: &str,
    amount: f64,
    entry_method: &str,
    bank_statement_record_id: Option<i64>,
    registered_by_member_id: i64,
) -> Result<i64, DomainError> {
    let expense = get(conn, periodic_expense_id)?;

    conn.execute(
        "INSERT INTO tickets (description, ticket_date, total, received_date, \
         registered_by_member_id, processing_status, validation_status, tax_base, vat_total, \
         type, entry_method, bank_statement_record_id) \
         VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP, ?4, 'Completed', 'Pending', ?5, 0, 'Gasto', ?6, ?7)",
        rusqlite::params![
            format!("Generated from periodic expense: {}", expense.name),
            ticket_date,
            amount,
            registered_by_member_id,
            amount,
            entry_method,
            bank_statement_record_id,
        ],
    )?;
    let ticket_id = conn.last_insert_rowid();

    for split in &expense.expense_splits {
        conn.execute(
            "INSERT INTO expense_splits (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![ticket_id, split.member_id, split.percentage, split.amount],
        )?;
    }
    for split in &expense.contribution_splits {
        conn.execute(
            "INSERT INTO contribution_splits (ticket_id, member_id, percentage, amount) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![ticket_id, split.member_id, split.percentage, split.amount],
        )?;
    }

    let next_date = advance_next_date(&expense.next_date, &expense.periodicity)?;
    conn.execute(
        "UPDATE periodic_expenses SET next_date = ?1 WHERE id = ?2",
        rusqlite::params![next_date, periodic_expense_id],
    )?;

    Ok(ticket_id)
}

/// Genera la ocurrencia vencida de un gasto periódico con sus propios `next_date`/`amount`
/// (generación diaria, comportamiento sin cambios respecto a antes de `specs/038`).
fn generate_one(
    conn: &Connection,
    periodic_expense_id: i64,
    registered_by_member_id: i64,
) -> Result<(), DomainError> {
    let next_date: String = conn.query_row(
        "SELECT next_date FROM periodic_expenses WHERE id = ?1",
        [periodic_expense_id],
        |row| row.get(0),
    )?;
    let amount: f64 = conn.query_row(
        "SELECT amount FROM periodic_expenses WHERE id = ?1",
        [periodic_expense_id],
        |row| row.get(0),
    )?;

    conn.execute_batch("BEGIN")?;
    let result = generate_ticket_and_advance(
        conn,
        periodic_expense_id,
        &next_date,
        amount,
        "Manual",
        None,
        registered_by_member_id,
    );

    match result {
        Ok(_ticket_id) => conn.execute_batch("COMMIT").map_err(DomainError::from),
        Err(e) => {
            conn.execute_batch("ROLLBACK")?;
            Err(e)
        }
    }
}

/// Vínculo manual (`specs/038-bank-reconciliation` FR-013/FR-014, research.md R6/R7): genera el
/// ticket de la ocurrencia vigente usando la fecha/importe reales del movimiento bancario, y
/// avanza `next_date`. Rechaza con `Conflict` si `next_date` ya avanzó desde que se calculó la
/// operación (la generación diaria ya creó el ticket de esa ocurrencia mientras tanto, FR-014).
///
/// NO gestiona su propia transacción — `bank_reconciliation::link_periodic_expense` la envuelve
/// junto con la inserción de la fila de conciliación, para que todo el vínculo (ticket + avance
/// de `next_date` + conciliación) sea una única transacción (data-model.md).
pub(crate) fn generate_ticket_for_reconciliation(
    conn: &Connection,
    periodic_expense_id: i64,
    expected_next_date: &str,
    ticket_date: &str,
    amount: f64,
    bank_statement_record_id: i64,
    registered_by_member_id: i64,
) -> Result<i64, DomainError> {
    let current_next_date: Option<String> = conn
        .query_row(
            "SELECT next_date FROM periodic_expenses WHERE id = ?1",
            [periodic_expense_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(current_next_date) = current_next_date else {
        return Err(DomainError::NotFound);
    };
    if current_next_date != expected_next_date {
        return Err(DomainError::Conflict(
            "El gasto periódico ya no tiene esa ocurrencia pendiente de vincular — ya se generó \
             un ticket para ella por la generación automática diaria"
                .to_string(),
        ));
    }

    generate_ticket_and_advance(
        conn,
        periodic_expense_id,
        ticket_date,
        amount,
        "BankStatement",
        Some(bank_statement_record_id),
        registered_by_member_id,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute("INSERT INTO members (id, username) VALUES (1, 'admin')", [])
            .unwrap();
        conn
    }

    fn request(next_date: &str, periodicity: &str, is_active: bool) -> PeriodicExpenseRequest {
        PeriodicExpenseRequest {
            name: "Alquiler".into(),
            description: None,
            amount: 500.0,
            periodicity: periodicity.into(),
            next_date: next_date.into(),
            category_id: None,
            is_active,
            expense_splits: vec![SplitDto {
                member_id: 1,
                percentage: 100.0,
                amount: 500.0,
            }],
            contribution_splits: vec![],
        }
    }

    #[test]
    fn crea_y_consulta_gasto_periodico_con_repartos() {
        let conn = conn_with_schema();
        let created = create(&conn, request("2026-09-01", "Monthly", true)).unwrap();
        assert_eq!(created.expense_splits.len(), 1);
        assert_eq!(get(&conn, created.id).unwrap().name, "Alquiler");
    }

    #[test]
    fn get_inexistente_devuelve_not_found() {
        let conn = conn_with_schema();
        assert!(matches!(get(&conn, 999), Err(DomainError::NotFound)));
    }

    #[test]
    fn update_reemplaza_repartos() {
        let conn = conn_with_schema();
        let created = create(&conn, request("2026-09-01", "Monthly", true)).unwrap();
        let mut updated_request = request("2026-09-01", "Monthly", true);
        updated_request.expense_splits = vec![SplitDto {
            member_id: 2,
            percentage: 100.0,
            amount: 500.0,
        }];
        let updated = update(&conn, created.id, updated_request).unwrap();
        assert_eq!(updated.expense_splits.len(), 1);
        assert_eq!(updated.expense_splits[0].member_id, 2);
    }

    #[test]
    fn delete_borra_gasto_y_repartos() {
        let conn = conn_with_schema();
        let created = create(&conn, request("2026-09-01", "Monthly", true)).unwrap();
        delete(&conn, created.id).unwrap();
        assert!(matches!(get(&conn, created.id), Err(DomainError::NotFound)));
    }

    #[test]
    fn advance_next_date_semanal() {
        assert_eq!(
            advance_next_date("2026-08-25", "Weekly").unwrap(),
            "2026-09-01"
        );
    }

    #[test]
    fn advance_next_date_mensual_con_clamp_de_dia() {
        // 31 de enero + 1 mes -> 28 de febrero (2026 no es bisiesto)
        assert_eq!(
            advance_next_date("2026-01-31", "Monthly").unwrap(),
            "2026-02-28"
        );
    }

    #[test]
    fn advance_next_date_trimestral() {
        assert_eq!(
            advance_next_date("2026-01-15", "Quarterly").unwrap(),
            "2026-04-15"
        );
    }

    #[test]
    fn advance_next_date_anual() {
        assert_eq!(
            advance_next_date("2026-08-25", "Yearly").unwrap(),
            "2027-08-25"
        );
    }

    #[test]
    fn advance_next_date_periodicidad_desconocida_es_validation_error() {
        assert!(matches!(
            advance_next_date("2026-08-25", "Bogus"),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn generate_due_expenses_fr002_solo_genera_lo_vencido() {
        let conn = conn_with_schema();
        create(&conn, request("2026-08-25", "Monthly", true)).unwrap(); // vencido hoy
        create(&conn, request("2026-09-01", "Monthly", true)).unwrap(); // aún no vencido

        let summary = generate_due_expenses(&conn, "2026-08-25", 1).unwrap();
        assert_eq!(summary.generated, 1);
        assert_eq!(summary.failed, 0);

        let ticket_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tickets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ticket_count, 1);
    }

    #[test]
    fn generate_due_expenses_fr003_copia_repartos_y_avanza_next_date() {
        let conn = conn_with_schema();
        let created = create(&conn, request("2026-08-25", "Monthly", true)).unwrap();

        generate_due_expenses(&conn, "2026-08-25", 1).unwrap();

        let refreshed = get(&conn, created.id).unwrap();
        assert_eq!(refreshed.next_date, "2026-09-25");

        let split_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM expense_splits", [], |r| r.get(0))
            .unwrap();
        assert_eq!(split_count, 1);
    }

    #[test]
    fn generate_due_expenses_fr007_sin_repartos_genera_igual() {
        let conn = conn_with_schema();
        let mut req = request("2026-08-25", "Monthly", true);
        req.expense_splits = vec![];
        create(&conn, req).unwrap();

        let summary = generate_due_expenses(&conn, "2026-08-25", 1).unwrap();
        assert_eq!(summary.generated, 1);
    }

    #[test]
    fn generate_due_expenses_desactivado_no_genera_edge_case() {
        let conn = conn_with_schema();
        create(&conn, request("2026-08-25", "Monthly", false)).unwrap();

        let summary = generate_due_expenses(&conn, "2026-08-25", 1).unwrap();
        assert_eq!(summary.generated, 0);
    }

    /// `create`/`update` ya rechazan una periodicidad desconocida (`validate_periodicity`), así
    /// que este valor solo puede llegar a la fila vía un `INSERT` directo — simula datos ya
    /// existentes (p. ej. de una migración futura) para probar que la generación sigue siendo
    /// robusta frente a esto, no solo frente a errores en tiempo de creación.
    fn insert_periodic_expense_with_raw_periodicity(
        conn: &Connection,
        periodicity: &str,
        next_date: &str,
    ) -> i64 {
        conn.execute(
            "INSERT INTO periodic_expenses (name, amount, periodicity, next_date, is_active) \
             VALUES ('Con periodicidad inválida', 100.0, ?1, ?2, 1)",
            rusqlite::params![periodicity, next_date],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn create_rechaza_periodicidad_desconocida() {
        let conn = conn_with_schema();
        assert!(matches!(
            create(&conn, request("2026-08-25", "Bogus", true)),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn generate_due_expenses_fr005_fallo_de_uno_no_bloquea_el_resto() {
        let conn = conn_with_schema();
        insert_periodic_expense_with_raw_periodicity(&conn, "Bogus", "2026-08-25"); // fallará al avanzar next_date
        create(&conn, request("2026-08-25", "Monthly", true)).unwrap(); // este sí debe generarse

        let summary = generate_due_expenses(&conn, "2026-08-25", 1).unwrap();
        assert_eq!(summary.generated, 1);
        assert_eq!(summary.failed, 1);
    }

    #[test]
    fn generate_due_expenses_fr006_fallo_no_avanza_next_date() {
        let conn = conn_with_schema();
        let id = insert_periodic_expense_with_raw_periodicity(&conn, "Bogus", "2026-08-25");

        generate_due_expenses(&conn, "2026-08-25", 1).unwrap();

        let refreshed = get(&conn, id).unwrap();
        assert_eq!(refreshed.next_date, "2026-08-25"); // no avanzó
        let ticket_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tickets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ticket_count, 0); // el rollback deshizo el ticket también
    }
}
