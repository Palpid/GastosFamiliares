//! Copias de seguridad (`specs/028-agent-backups`): snapshot consistente vía `VACUUM INTO`
//! (research.md R1), listado/disparo/restauración/ajustes/estado por RPC, retención automática
//! (FR-005) y una tarea en segundo plano diaria (FR-006, mismo patrón que
//! `domain::periodic_expenses::run_hourly_loop`, `specs/023` R1). La RECEPCIÓN de backups vía
//! Telegram vive en `crate::telegram` (`specs/032-agent-telegram-bot`); la SUBIDA automática tras
//! crear una copia vive aquí mismo (`resolve_telegram_upload_target`/`upload_backup_to_telegram`,
//! `specs/035-agent-telegram-backup-upload`) — FR-008 (validación de formato del identificador de
//! canal) ya estaba portado desde antes de esa spec.

use crate::domain::tickets::DomainError;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const DB_FILE_NAME: &str = "gastos-agent.sqlite";
const DEFAULT_RETENTION_DAYS: i64 = 30;
const DEFAULT_DIRECTORY: &str = "./backups/";
const DEFAULT_CRON: &str = "0 0 3 * * ?";

/// RFC3339 (`2026-08-25T14:01:47Z`), no el `Display` por defecto de `time`
/// (`2026-08-25 14:01:47.123456789 +00:00:00`) — bug real encontrado en la UAT combinada de
/// specs/029-032: el frontend hace `new Date(...)` sobre estas fechas (mismo campo que .NET
/// serializa en ISO 8601 por defecto) y ese formato le daba "Invalid Date".
fn format_date(dt: time::OffsetDateTime) -> String {
    dt.format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| dt.to_string())
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub filename: String,
    pub date: String,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettings {
    pub enabled: bool,
    pub cron_expression: String,
    pub directory: String,
    pub retention_days: i64,
    pub telegram_channel_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBackupSettingsRequest {
    pub enabled: bool,
    pub cron_expression: String,
    pub directory: String,
    pub retention_days: i64,
    pub telegram_channel_id: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub last_backup_date: Option<String>,
    pub last_success: Option<bool>,
    pub last_error: Option<String>,
}

fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, DomainError> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
    .map_err(DomainError::from)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), DomainError> {
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, CURRENT_TIMESTAMP) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

pub fn get_settings(conn: &Connection) -> Result<BackupSettings, DomainError> {
    let enabled = get_setting(conn, "Backup:Enabled")?
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let cron_expression =
        get_setting(conn, "Backup:CronExpression")?.unwrap_or_else(|| DEFAULT_CRON.to_string());
    let directory =
        get_setting(conn, "Backup:Directory")?.unwrap_or_else(|| DEFAULT_DIRECTORY.to_string());
    let retention_days = get_setting(conn, "Backup:RetentionDays")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_RETENTION_DAYS);
    let telegram_channel_id =
        get_setting(conn, "Backup:TelegramChannelId")?.filter(|s| !s.is_empty());

    Ok(BackupSettings {
        enabled,
        cron_expression,
        directory,
        retention_days,
        telegram_channel_id,
    })
}

/// FR-008: valida que `telegramChannelId`, si se aporta, sea un entero — mismo mensaje de error
/// que `BackupsController.UpdateSettings` en .NET.
pub fn update_settings(
    conn: &Connection,
    request: UpdateBackupSettingsRequest,
) -> Result<BackupSettings, DomainError> {
    if let Some(id) = &request.telegram_channel_id {
        if !id.is_empty() && id.parse::<i64>().is_err() {
            return Err(DomainError::Validation(format!(
                "El ID de canal de Telegram «{id}» no es válido — debe ser un número entero (ej: -1001234567890)."
            )));
        }
    }

    set_setting(
        conn,
        "Backup:Enabled",
        if request.enabled { "true" } else { "false" },
    )?;
    set_setting(conn, "Backup:CronExpression", &request.cron_expression)?;
    set_setting(conn, "Backup:Directory", &request.directory)?;
    set_setting(
        conn,
        "Backup:RetentionDays",
        &request.retention_days.to_string(),
    )?;
    set_setting(
        conn,
        "Backup:TelegramChannelId",
        request.telegram_channel_id.as_deref().unwrap_or(""),
    )?;

    get_settings(conn)
}

pub fn get_status(conn: &Connection) -> Result<BackupStatus, DomainError> {
    Ok(BackupStatus {
        last_backup_date: get_setting(conn, "Backup:LastDate")?,
        last_success: get_setting(conn, "Backup:LastSuccess")?.map(|v| v == "true"),
        last_error: get_setting(conn, "Backup:LastError")?,
    })
}

/// `pub(crate)` — reutilizado por `domain::telegram` (`specs/032-agent-telegram-bot` FR-009) para
/// guardar un fichero de backup recibido por Telegram en el mismo directorio que usan las copias
/// automáticas/manuales.
pub(crate) fn resolve_backup_dir(
    conn: &Connection,
    data_dir: &Path,
) -> Result<PathBuf, DomainError> {
    let configured =
        get_setting(conn, "Backup:Directory")?.unwrap_or_else(|| DEFAULT_DIRECTORY.to_string());
    let path = Path::new(&configured);
    Ok(if path.is_absolute() {
        path.to_path_buf()
    } else {
        data_dir.join(path)
    })
}

fn timestamp_now() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}",
        now.year(),
        now.month() as u8,
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// FR-001: snapshot consistente sin bloquear la conexión en uso (research.md R1) — `VACUUM INTO`
/// es la misma primitiva que usa `VacuumDatabaseAsync` en .NET. FR-005: aplica retención tras
/// crear la copia.
///
/// specs/035-agent-telegram-backup-upload: a propósito, esta función se queda SÍNCRONA y NO hace
/// la subida a Telegram ella misma (research.md, Decisión 2 revisada tras un fallo real de
/// compilación): `rusqlite::Connection` es `Send` pero no `Sync`, y un parámetro `&Connection` en
/// una `async fn` contamina como `!Send` el estado inicial de su propio generador — sin importar
/// si se usa o no después de un `.await` interno — lo que rompe `tokio::spawn` en cuanto esa
/// función se llama (con `.await`) desde dentro de `run_daily_loop`. El patrón correcto (ya
/// establecido en este proyecto): cada llamador, tras un `create_backup` con éxito, resuelve el
/// destino de subida con `resolve_telegram_upload_target` (síncrona, usa `&Connection` sin cruzar
/// ningún `await`) y entonces llama a `upload_backup_to_telegram` (async, sin `&Connection` en su
/// firma) — ver `run_daily_loop` y `rpc::dispatch::handle_backup_route` para los dos sitios donde
/// se hace esto.
pub fn create_backup(conn: &Connection, data_dir: &Path) -> Result<BackupInfo, DomainError> {
    let backup_dir = resolve_backup_dir(conn, data_dir)?;
    std::fs::create_dir_all(&backup_dir).map_err(|e| {
        DomainError::Internal(format!("No se puede crear el directorio de backups: {e}"))
    })?;

    // Dos disparos dentro del mismo segundo (marca de tiempo de segundo de resolución) colisionarían
    // en el nombre de fichero y `VACUUM INTO` fallaría con "output file already exists" (bug real
    // encontrado en validación en vivo, quickstart.md paso 5) — desambigua añadiendo un sufijo si
    // hace falta.
    let base_name = timestamp_now();
    let mut filename = format!("backup_{base_name}.sqlite");
    let mut path = backup_dir.join(&filename);
    let mut suffix = 1;
    while path.exists() {
        filename = format!("backup_{base_name}_{suffix}.sqlite");
        path = backup_dir.join(&filename);
        suffix += 1;
    }

    let result = conn
        .execute("VACUUM INTO ?1", [path.to_string_lossy().to_string()])
        .map_err(DomainError::from);

    match result {
        Ok(_) => {
            let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            set_setting(
                conn,
                "Backup:LastDate",
                &format_date(time::OffsetDateTime::now_utc()),
            )?;
            set_setting(conn, "Backup:LastSuccess", "true")?;
            set_setting(conn, "Backup:LastError", "")?;
            apply_retention(conn, &backup_dir)?;
            Ok(BackupInfo {
                filename,
                date: format_date(time::OffsetDateTime::now_utc()),
                size_bytes,
            })
        }
        Err(e) => {
            let msg = format!("{e:?}");
            let _ = set_setting(conn, "Backup:LastSuccess", "false");
            let _ = set_setting(conn, "Backup:LastError", &msg);
            Err(DomainError::Internal(msg))
        }
    }
}

/// specs/035-agent-telegram-backup-upload (FR-002/003): parte SÍNCRONA — resuelve a qué canal (si
/// alguno) y con qué token subir la copia, sin mantener `&Connection` vivo a través de ningún
/// `.await` (ver nota en `create_backup`). Devuelve `None` en cualquier caso en que la subida deba
/// omitirse, ya registrado en el log.
pub(crate) fn resolve_telegram_upload_target(
    conn: &Connection,
    filename: &str,
) -> Option<(i64, String)> {
    let channel_id_value = match get_setting(conn, "Backup:TelegramChannelId") {
        Ok(Some(v)) if !v.trim().is_empty() => v,
        Ok(_) => {
            tracing::debug!(
                filename,
                "Backup: sin Backup:TelegramChannelId configurado, se omite la subida"
            );
            return None;
        }
        Err(e) => {
            tracing::warn!(filename, error = ?e, "Backup: no se pudo leer Backup:TelegramChannelId");
            return None;
        }
    };

    let channel_id: i64 = match channel_id_value.trim().parse() {
        Ok(id) => id,
        Err(_) => {
            tracing::warn!(
                filename,
                channel_id_value,
                "Backup: Backup:TelegramChannelId no es numérico, se omite la subida"
            );
            return None;
        }
    };

    let bot_token = match crate::domain::settings::get_one(conn, "Telegram:BotToken") {
        Ok(Some(t)) if !t.trim().is_empty() => t,
        Ok(_) => {
            tracing::debug!(
                filename,
                "Backup: sin Telegram:BotToken configurado, se omite la subida"
            );
            return None;
        }
        Err(e) => {
            tracing::warn!(filename, error = ?e, "Backup: no se pudo leer Telegram:BotToken");
            return None;
        }
    };

    Some((channel_id, bot_token))
}

/// specs/035-agent-telegram-backup-upload (FR-001/004): parte ASÍNCRONA — sin ningún parámetro
/// `&Connection` a propósito (solo tipos `Send`: `i64`/`String`/`PathBuf`), para que el future
/// entero de `create_backup` sea `Send` y pueda llamarse desde dentro de un `tokio::spawn`
/// (`run_daily_loop`, disparado desde `main.rs`). Best-effort puro — nunca propaga un error al
/// llamador: `create_backup` ya devolvió éxito antes de llegar aquí, el fichero ya existe en disco
/// pase lo que pase con esta subida.
pub(crate) async fn upload_backup_to_telegram(
    channel_id: i64,
    bot_token: String,
    filename: String,
    path: PathBuf,
) {
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!(
                filename,
                error = %e,
                "Backup: no se pudo releer el fichero para subirlo a Telegram"
            );
            return;
        }
    };

    let api = crate::telegram::api::TelegramApi::new(&bot_token);
    match api.send_document(channel_id, &filename, bytes).await {
        Ok(()) => tracing::info!(filename, channel_id, "Backup subido a Telegram"),
        Err(e) => {
            tracing::warn!(filename, channel_id, error = %e, "Backup: fallo al subir a Telegram")
        }
    }
}

pub fn list_backups(conn: &Connection, data_dir: &Path) -> Result<Vec<BackupInfo>, DomainError> {
    let backup_dir = resolve_backup_dir(conn, data_dir)?;
    if !backup_dir.exists() {
        return Ok(Vec::new());
    }

    let mut backups: Vec<BackupInfo> = std::fs::read_dir(&backup_dir)
        .map_err(|e| DomainError::Internal(e.to_string()))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("sqlite"))
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            let modified = metadata.modified().ok()?;
            let date: time::OffsetDateTime = modified.into();
            Some(BackupInfo {
                filename: entry.file_name().to_string_lossy().to_string(),
                date: format_date(date),
                size_bytes: metadata.len(),
            })
        })
        .collect();

    backups.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(backups)
}

/// FR-010: rechaza un nombre de fichero con intento de recorrido de rutas — mismo criterio que
/// `Path.GetFileName(filename) != filename` en .NET.
fn sanitize_filename(filename: &str) -> Result<(), DomainError> {
    let sanitized = Path::new(filename).file_name().and_then(|f| f.to_str());
    if sanitized != Some(filename) || filename.contains("..") {
        return Err(DomainError::Validation(format!(
            "Nombre de fichero de backup inválido: {filename}"
        )));
    }
    Ok(())
}

/// Restaura una copia usando la API de backup de SQLite (`rusqlite::backup`), que copia
/// página a página de forma segura incluso con la conexión de destino en uso — a diferencia de
/// sustituir el fichero en disco directamente, que arriesgaría corrupción mientras el agente
/// mantiene una conexión abierta de por vida (a diferencia del backend .NET, que abre una
/// conexión nueva por petición).
pub fn restore_backup(
    conn: &Connection,
    data_dir: &Path,
    filename: &str,
) -> Result<(), DomainError> {
    sanitize_filename(filename)?;
    let backup_dir = resolve_backup_dir(conn, data_dir)?;
    let backup_path = backup_dir.join(filename);
    if !backup_path.exists() {
        return Err(DomainError::NotFound);
    }

    let source = Connection::open(&backup_path)?;
    let mut dest = Connection::open(data_dir.join(DB_FILE_NAME))?;
    let backup = rusqlite::backup::Backup::new(&source, &mut dest)?;
    backup.run_to_completion(5, std::time::Duration::from_millis(250), None)?;
    Ok(())
}

/// FR-005: borra copias más antiguas que `RetentionDays`; si el ajuste no es un entero positivo,
/// no borra nada (mismo comportamiento que `ApplyRetentionAsync` en .NET).
fn apply_retention(conn: &Connection, backup_dir: &Path) -> Result<(), DomainError> {
    let retention_days: i64 = get_setting(conn, "Backup:RetentionDays")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_RETENTION_DAYS);
    if retention_days <= 0 {
        return Ok(());
    }

    let cutoff = std::time::SystemTime::now()
        - std::time::Duration::from_secs(retention_days as u64 * 86400);
    if !backup_dir.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(backup_dir)
        .map_err(|e| DomainError::Internal(e.to_string()))?
        .flatten()
    {
        if entry.path().extension().and_then(|e| e.to_str()) != Some("sqlite") {
            continue;
        }
        if let Ok(metadata) = entry.metadata() {
            if let Ok(modified) = metadata.modified() {
                if modified < cutoff {
                    let _ = std::fs::remove_file(entry.path()); // best-effort, igual que .NET
                }
            }
        }
    }
    Ok(())
}

/// FR-006/research.md R3: tarea en segundo plano diaria, con conexión SQLite propia (mismo
/// patrón que `domain::periodic_expenses::run_hourly_loop`). Respeta `Backup:Enabled` — sin
/// ajuste explícito, no genera copias automáticas (igual que `BackupSettingsDto.Enabled` por
/// defecto `false` en .NET).
pub async fn run_daily_loop(data_dir: PathBuf) {
    loop {
        let wait = seconds_until_next_3am();
        tokio::time::sleep(std::time::Duration::from_secs(wait)).await;

        match Connection::open(data_dir.join(DB_FILE_NAME)) {
            Ok(conn) => match get_settings(&conn) {
                Ok(settings) if settings.enabled => match create_backup(&conn, &data_dir) {
                    Ok(info) => {
                        tracing::info!(filename = %info.filename, "Copia de seguridad automática creada");
                        // specs/035: resuelto de forma síncrona (sin cruzar ningún `.await` con
                        // `&Connection`, ver nota de `create_backup`) antes de la subida async.
                        let upload_target = resolve_telegram_upload_target(&conn, &info.filename);
                        let backup_dir = resolve_backup_dir(&conn, &data_dir).ok();
                        drop(conn); // ya no hace falta — nada tras esto usa la conexión
                        if let (Some((channel_id, bot_token)), Some(backup_dir)) =
                            (upload_target, backup_dir)
                        {
                            let path = backup_dir.join(&info.filename);
                            upload_backup_to_telegram(channel_id, bot_token, info.filename, path)
                                .await;
                        }
                    }
                    Err(e) => tracing::error!(error = ?e, "Copia de seguridad automática falló"),
                },
                Ok(_) => {
                    tracing::debug!("Copia de seguridad automática desactivada (Backup:Enabled)")
                }
                Err(e) => tracing::error!(error = ?e, "No se pudieron leer los ajustes de backup"),
            },
            Err(e) => {
                tracing::error!(error = %e, "No se pudo abrir la conexión SQLite para la copia automática")
            }
        }
    }
}

fn seconds_until_next_3am() -> u64 {
    let now = time::OffsetDateTime::now_utc();
    let today_3am = now
        .replace_hour(3)
        .unwrap()
        .replace_minute(0)
        .unwrap()
        .replace_second(0)
        .unwrap()
        .replace_nanosecond(0)
        .unwrap();
    let target = if now < today_3am {
        today_3am
    } else {
        today_3am + time::Duration::days(1)
    };
    (target - now).whole_seconds().max(1) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage;

    fn conn_with_schema() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn
    }

    #[test]
    fn get_settings_valores_por_defecto_fr006() {
        let conn = conn_with_schema();
        let settings = get_settings(&conn).unwrap();
        assert_eq!(settings.retention_days, 30);
        assert_eq!(settings.cron_expression, "0 0 3 * * ?");
        assert!(!settings.enabled);
    }

    #[test]
    fn update_settings_rechaza_telegram_channel_id_no_numerico_fr008() {
        let conn = conn_with_schema();
        let request = UpdateBackupSettingsRequest {
            enabled: true,
            cron_expression: "0 0 3 * * ?".into(),
            directory: "./backups/".into(),
            retention_days: 30,
            telegram_channel_id: Some("no-es-un-numero".into()),
        };
        assert!(matches!(
            update_settings(&conn, request),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn update_settings_acepta_telegram_channel_id_numerico_negativo() {
        let conn = conn_with_schema();
        let request = UpdateBackupSettingsRequest {
            enabled: true,
            cron_expression: "0 0 3 * * ?".into(),
            directory: "./backups/".into(),
            retention_days: 30,
            telegram_channel_id: Some("-1001234567890".into()),
        };
        let settings = update_settings(&conn, request).unwrap();
        assert_eq!(
            settings.telegram_channel_id.as_deref(),
            Some("-1001234567890")
        );
    }

    #[test]
    fn sanitize_filename_rechaza_recorrido_de_rutas_fr010() {
        assert!(sanitize_filename("../../etc/passwd").is_err());
        assert!(sanitize_filename("sub/dir/backup.sqlite").is_err());
        assert!(sanitize_filename("backup_20260825_030000.sqlite").is_ok());
    }

    #[test]
    fn create_list_y_restore_backup_de_extremo_a_extremo_fr001() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path();
        let db_path = data_dir.join(DB_FILE_NAME);
        let conn = Connection::open(&db_path).unwrap();
        storage::migrations::run_migrations(&conn).unwrap();
        conn.execute(
            "INSERT INTO members (id, username, name) VALUES (1, 'ana', 'Ana Original')",
            [],
        )
        .unwrap();

        let info = create_backup(&conn, data_dir).unwrap();
        assert!(info.size_bytes > 0);

        let list = list_backups(&conn, data_dir).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].filename, info.filename);

        // Modifica los datos en vivo tras la copia.
        conn.execute("UPDATE members SET name = 'Modificado' WHERE id = 1", [])
            .unwrap();
        drop(conn); // libera la conexión antes de restaurar sobre el mismo fichero

        restore_backup(&conn_with_schema(), data_dir, &info.filename).unwrap();

        let restored_conn = Connection::open(&db_path).unwrap();
        let name: String = restored_conn
            .query_row("SELECT name FROM members WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Ana Original"); // el snapshot no tenía la modificación posterior
    }

    // --- specs/035-agent-telegram-backup-upload: resolve_telegram_upload_target (sin red) -----

    #[test]
    fn resolve_telegram_upload_target_sin_canal_configurado_omite_fr002() {
        let conn = conn_with_schema();
        assert!(resolve_telegram_upload_target(&conn, "backup_x.sqlite").is_none());
    }

    #[test]
    fn resolve_telegram_upload_target_canal_no_numerico_omite_fr003() {
        let conn = conn_with_schema();
        set_setting(&conn, "Backup:TelegramChannelId", "no-es-un-numero").unwrap();
        set_setting(&conn, "Telegram:BotToken", "123:ABC").unwrap();
        assert!(resolve_telegram_upload_target(&conn, "backup_x.sqlite").is_none());
    }

    #[test]
    fn resolve_telegram_upload_target_sin_bot_token_omite() {
        let conn = conn_with_schema();
        set_setting(&conn, "Backup:TelegramChannelId", "-100123456789").unwrap();
        // Sin Telegram:BotToken configurado.
        assert!(resolve_telegram_upload_target(&conn, "backup_x.sqlite").is_none());
    }

    #[test]
    fn resolve_telegram_upload_target_canal_y_token_validos_devuelve_destino() {
        let conn = conn_with_schema();
        set_setting(&conn, "Backup:TelegramChannelId", "-100123456789").unwrap();
        set_setting(&conn, "Telegram:BotToken", "123:ABC").unwrap();
        let target = resolve_telegram_upload_target(&conn, "backup_x.sqlite");
        assert_eq!(target, Some((-100123456789, "123:ABC".to_string())));
    }

    /// create_backup en sí (FR-004) nunca falla ni deja de crear la copia local aunque no haya
    /// canal/token configurados — ya cubierto indirectamente por
    /// `create_list_y_restore_backup_de_extremo_a_extremo_fr001` (sin ninguno de los dos ajustes,
    /// termina en éxito igual). Este test lo deja explícito.
    #[test]
    fn create_backup_sin_telegram_configurado_sigue_creando_la_copia_fr004() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path();
        let conn = Connection::open(data_dir.join(DB_FILE_NAME)).unwrap();
        storage::migrations::run_migrations(&conn).unwrap();

        let info = create_backup(&conn, data_dir).unwrap();
        assert!(info.size_bytes > 0);
        assert!(resolve_telegram_upload_target(&conn, &info.filename).is_none());
    }

    #[test]
    fn restore_backup_fichero_inexistente_devuelve_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let conn = conn_with_schema();
        assert!(matches!(
            restore_backup(&conn, tmp.path(), "no-existe.sqlite"),
            Err(DomainError::NotFound)
        ));
    }

    #[test]
    fn restore_backup_recorrido_de_rutas_se_rechaza_fr010() {
        let tmp = tempfile::tempdir().unwrap();
        let conn = Connection::open_in_memory().unwrap();
        assert!(matches!(
            restore_backup(&conn, tmp.path(), "../../etc/passwd"),
            Err(DomainError::Validation(_))
        ));
    }

    #[test]
    fn apply_retention_borra_copias_mas_antiguas_que_retention_days_fr005() {
        let tmp = tempfile::tempdir().unwrap();
        let backup_dir = tmp.path().join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();
        let old_file = backup_dir.join("backup_old.sqlite");
        std::fs::write(&old_file, b"x").unwrap();
        // Retrocede la fecha de modificación 40 días.
        let old_time = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86400);
        old_file.metadata().unwrap(); // asegura que el fichero existe antes de tocar el tiempo
        filetime::set_file_mtime(&old_file, filetime::FileTime::from_system_time(old_time))
            .unwrap();

        let conn = Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        set_setting(&conn, "Backup:RetentionDays", "30").unwrap();

        apply_retention(&conn, &backup_dir).unwrap();

        assert!(!old_file.exists());
    }

    #[test]
    fn apply_retention_sin_ajuste_valido_no_borra_nada() {
        let tmp = tempfile::tempdir().unwrap();
        let backup_dir = tmp.path().join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();
        let file = backup_dir.join("backup_x.sqlite");
        std::fs::write(&file, b"x").unwrap();

        let conn = Connection::open_in_memory().unwrap();
        crate::storage::migrations::run_migrations(&conn).unwrap();
        set_setting(&conn, "Backup:RetentionDays", "0").unwrap();

        apply_retention(&conn, &backup_dir).unwrap();

        assert!(file.exists());
    }
}
