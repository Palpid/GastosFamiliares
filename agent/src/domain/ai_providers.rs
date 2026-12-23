//! Catálogo de proveedores de IA (visión/texto) y prueba de conexión
//! (`specs/030-agent-ai-vision-text-services`) — puerto conjunto de
//! `specs/013-settings-and-ai-provider-catalog` FR-002/FR-003/FR-004/FR-005 (catálogo +
//! test-connection, deferido explícitamente de `specs/022-agent-settings`) y
//! `specs/015-ai-vision-and-text-services` (existencia de un adaptador HTTP único compatible con
//! el protocolo de chat estándar + adaptadores CLI).
//!
//! FR-002 de `specs/013`: el catálogo es configuración **estática** de la aplicación, no de base
//! de datos — aquí, constantes Rust en vez de `appsettings.json`, mismos datos
//! (`src/GastosFamiliares.WebApi/appsettings.json` `VisionProviders`/`TextProviders`). La base de
//! datos solo guarda cuál está activo y su clave de API — eso ya lo cubre `domain::settings`
//! genérico (`specs/022`), sin código nuevo.
//!
//! El adaptador de análisis real (llamar al proveedor activo para OCR de un ticket o para
//! interpretar el formato de un extracto) es responsabilidad de quien lo consume — para visión,
//! `domain::vision_processing` (`specs/031-agent-ticket-capture-vision` para HTTP,
//! `specs/036-agent-cli-analysis-providers` para CLI, ambos ya portados); la interpretación de
//! extractos por IA (`specs/007-bank-statement-import`) sigue sin consumidor. Este módulo solo
//! cubre catálogo + prueba de conexión (FR-004 de `specs/013`: nunca deja escapar una excepción,
//! siempre responde 200 con `success`/`error`) — más `run_cli` (specs/036), el helper de
//! subproceso compartido que ambos análisis reales de visión reutilizan.

use serde::Serialize;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::process::Command;

const TEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub model: &'static str,
    pub base_url: &'static str,
    pub kind: &'static str,
    pub command: &'static str,
}

/// Mismos datos que `VisionProviders` en `appsettings.json` (FR-002 de `specs/013`).
pub const VISION_PROVIDERS: &[CatalogEntry] = &[
    CatalogEntry {
        id: "groq",
        name: "Groq (Llama 4 Scout)",
        model: "meta-llama/llama-4-scout-17b-16e-instruct",
        base_url: "https://api.groq.com/openai/v1",
        kind: "Http",
        command: "",
    },
    CatalogEntry {
        id: "glm4v",
        name: "GLM-4V (ZhipuAI)",
        model: "glm-4v",
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        kind: "Http",
        command: "",
    },
    CatalogEntry {
        id: "claude-code-cli",
        name: "Claude Code CLI (suscripción propia, coste cero)",
        model: "",
        base_url: "",
        kind: "Cli",
        command: "claude",
    },
    // specs/036-agent-cli-analysis-providers (US2, FR-005): sin precedente en la versión .NET —
    // proveedor nuevo, análogo en catálogo a "claude-code-cli" (data-model.md).
    CatalogEntry {
        id: "codex-cli",
        name: "Codex CLI (suscripción propia, coste cero)",
        model: "",
        base_url: "",
        kind: "Cli",
        command: "codex",
    },
];

/// Mismos datos que `TextProviders` en `appsettings.json`.
pub const TEXT_PROVIDERS: &[CatalogEntry] = &[
    CatalogEntry {
        id: "groq",
        name: "Groq (Llama 3.3 70B)",
        model: "llama-3.3-70b-versatile",
        base_url: "https://api.groq.com/openai/v1",
        kind: "Http",
        command: "",
    },
    CatalogEntry {
        id: "claude-code-cli",
        name: "Claude Code CLI (suscripción propia, coste cero)",
        model: "",
        base_url: "",
        kind: "Cli",
        command: "claude",
    },
];

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCatalogEntry {
    pub id: String,
    pub name: String,
    pub model: String,
    pub base_url: String,
    pub kind: String,
    pub command: String,
}

impl From<&CatalogEntry> for ServiceCatalogEntry {
    fn from(e: &CatalogEntry) -> Self {
        ServiceCatalogEntry {
            id: e.id.to_string(),
            name: e.name.to_string(),
            model: e.model.to_string(),
            base_url: e.base_url.to_string(),
            kind: e.kind.to_string(),
            command: e.command.to_string(),
        }
    }
}

pub fn list_vision_providers() -> Vec<ServiceCatalogEntry> {
    VISION_PROVIDERS
        .iter()
        .map(ServiceCatalogEntry::from)
        .collect()
}

pub fn list_text_providers() -> Vec<ServiceCatalogEntry> {
    TEXT_PROVIDERS
        .iter()
        .map(ServiceCatalogEntry::from)
        .collect()
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionRequest {
    /// "vision" o "text".
    pub service: String,
    /// ID del catálogo (p. ej. "groq") o cualquier otro valor para un proveedor "custom".
    pub provider: String,
    pub api_key: Option<String>,
    pub model: Option<String>,
    pub base_url: Option<String>,
}

#[derive(Debug, Serialize, PartialEq, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionResponse {
    pub success: bool,
    pub error: Option<String>,
    pub latency_ms: u64,
}

/// Error de validación (400) — a diferencia de `TestConnectionResponse`, que solo cubre fallos de
/// conectividad reales (FR-004: nunca deja escapar una excepción de *transporte*, pero una
/// petición mal formada sí se rechaza, igual que `ProvidersController.TestConnection` en .NET).
#[derive(Debug, PartialEq)]
pub struct ValidationError(pub String);

fn resolve_catalog(service: &str) -> &'static [CatalogEntry] {
    if service.eq_ignore_ascii_case("vision") {
        VISION_PROVIDERS
    } else {
        TEXT_PROVIDERS
    }
}

fn truncate(value: &str, max_len: usize) -> String {
    if value.len() <= max_len {
        value.to_string()
    } else {
        format!("{}...", &value[..max_len])
    }
}

/// FR-003/FR-004/FR-005 de `specs/013`. Nunca devuelve `Err` salvo por una petición mal formada
/// (validación, no conectividad) — cualquier fallo de red/proceso se traduce a
/// `TestConnectionResponse { success: false, .. }`.
pub async fn test_connection(
    request: TestConnectionRequest,
) -> Result<TestConnectionResponse, ValidationError> {
    if request.service.trim().is_empty() || request.provider.trim().is_empty() {
        return Err(ValidationError(
            "Service and Provider are required.".to_string(),
        ));
    }

    let catalog = resolve_catalog(&request.service);
    let entry = catalog
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(&request.provider));

    if let Some(entry) = entry {
        if entry.kind.eq_ignore_ascii_case("Cli") {
            return Ok(test_cli_connection(entry.command).await);
        }
    }

    let api_key = match &request.api_key {
        Some(k) if !k.trim().is_empty() => k.clone(),
        _ => {
            return Err(ValidationError(
                "Service, Provider, and ApiKey are required.".to_string(),
            ))
        }
    };

    let (base_url, model) = match entry {
        Some(entry) => (
            request
                .base_url
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| entry.base_url.to_string()),
            request
                .model
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| entry.model.to_string()),
        ),
        // Proveedor "custom" — la propia petición debe aportar ambos (FR-005).
        None => (
            request.base_url.unwrap_or_default(),
            request.model.unwrap_or_default(),
        ),
    };

    if base_url.trim().is_empty() || model.trim().is_empty() {
        return Err(ValidationError(
            "Model and BaseUrl are required for custom providers.".to_string(),
        ));
    }

    Ok(test_http_connection(&base_url, &model, &api_key).await)
}

async fn test_http_connection(
    base_url: &str,
    model: &str,
    api_key: &str,
) -> TestConnectionResponse {
    let client = match reqwest::Client::builder().timeout(TEST_TIMEOUT).build() {
        Ok(c) => c,
        Err(e) => {
            return TestConnectionResponse {
                success: false,
                error: Some(format!("Unexpected error: {e}")),
                latency_ms: 0,
            }
        }
    };

    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let payload = serde_json::json!({
        "model": model,
        "messages": [{ "role": "user", "content": "Hi" }],
        "max_tokens": 1,
    });

    let started = Instant::now();
    let result = client
        .post(&url)
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await;
    let latency_ms = started.elapsed().as_millis() as u64;

    match result {
        Ok(response) if response.status().is_success() => TestConnectionResponse {
            success: true,
            error: None,
            latency_ms,
        },
        Ok(response) => {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            TestConnectionResponse {
                success: false,
                error: Some(format!(
                    "HTTP {}: {}",
                    status.as_u16(),
                    truncate(&body, 500)
                )),
                latency_ms,
            }
        }
        Err(e) if e.is_timeout() => TestConnectionResponse {
            success: false,
            error: Some("Request timed out after 10 seconds.".to_string()),
            latency_ms,
        },
        Err(e) => TestConnectionResponse {
            success: false,
            error: Some(format!("Network error: {e}")),
            latency_ms,
        },
    }
}

/// Salida cruda de una invocación de subproceso CLI ya terminada (ni timeout ni fallo de arranque
/// — esos son `CliRunError`).
pub(crate) struct CliOutput {
    pub stdout: String,
    pub stderr: String,
    pub status_success: bool,
    pub exit_code: i32,
}

/// specs/036: generalización de lo que antes era el spawn inline de `test_cli_connection` — ahora
/// compartido con el análisis real vía CLI (`vision_processing::analyze_image_cli`), mismo patrón
/// que `CliProcessRunner` en .NET (research.md, Decisión 1).
pub(crate) enum CliRunError {
    NotFound(String),
    TimedOut,
}

/// `stdin_data`, si se da, se escribe al proceso y se cierra (EOF) — necesario para Codex CLI
/// (research.md, Decisión 3 actualizada tras validación en vivo): el prompt viaja por stdin en
/// vez de por `argv` para no depender del parseo de argumentos de `cmd.exe` (ver más abajo).
pub(crate) async fn run_cli(
    command: &str,
    args: &[&str],
    timeout: Duration,
    stdin_data: Option<&str>,
) -> Result<CliOutput, CliRunError> {
    match run_cli_once(command, args, timeout, stdin_data).await {
        Err(CliRunError::NotFound(_)) if cfg!(windows) => {
            // Hallazgo real de la validación en vivo de specs/036: un CLI instalado vía npm en
            // Windows (Codex) se resuelve como `<command>.cmd`, no `<command>.exe` — `CreateProcess`
            // (lo que usa `Command::new` directamente) no puede ejecutar un `.cmd` sin un
            // intérprete; solo `cmd.exe` sabe hacerlo. Reintento vía `cmd /C` únicamente cuando el
            // spawn directo falla por "no encontrado" (nunca por timeout ni por un exit code real).
            let mut wrapped_args = vec!["/C", command];
            wrapped_args.extend_from_slice(args);
            run_cli_once("cmd", &wrapped_args, timeout, stdin_data).await
        }
        other => other,
    }
}

async fn run_cli_once(
    command: &str,
    args: &[&str],
    timeout: Duration,
    stdin_data: Option<&str>,
) -> Result<CliOutput, CliRunError> {
    let mut cmd = Command::new(command);
    cmd.args(args)
        .stdin(if stdin_data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => {
            return Err(CliRunError::NotFound(format!(
                "CLI '{command}' not found or not executable — is it installed and in PATH?"
            )))
        }
    };

    if let Some(data) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            use tokio::io::AsyncWriteExt;
            // Best-effort: si la escritura falla (proceso ya cerrado stdin, p. ej.), el propio
            // proceso terminará con un error que sí se captura más abajo — no hace falta abortar
            // aquí.
            let _ = stdin.write_all(data.as_bytes()).await;
            // `stdin` se suelta (drop) al salir de este bloque, cerrando el descriptor — señal de
            // EOF para el proceso hijo.
        }
    }

    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(output)) => Ok(CliOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            status_success: output.status.success(),
            exit_code: output.status.code().unwrap_or(-1),
        }),
        Ok(Err(_)) => Err(CliRunError::NotFound(format!(
            "CLI '{command}' not found or not executable — is it installed and in PATH?"
        ))),
        Err(_) => Err(CliRunError::TimedOut),
    }
}

/// "Prueba" un proveedor de tipo CLI ejecutando `{command} --version` con timeout — no hay clave
/// de API que validar, solo si el ejecutable está instalado y en el PATH (no verifica que esté
/// autenticado, eso solo se descubre en el primer uso real).
async fn test_cli_connection(command: &str) -> TestConnectionResponse {
    if command.trim().is_empty() {
        return TestConnectionResponse {
            success: false,
            error: Some("No CLI command configured in the provider catalog.".to_string()),
            latency_ms: 0,
        };
    }

    let started = Instant::now();
    match run_cli(command, &["--version"], TEST_TIMEOUT, None).await {
        Ok(output) => {
            let latency_ms = started.elapsed().as_millis() as u64;
            if output.status_success {
                let stdout = output.stdout.trim().to_string();
                TestConnectionResponse {
                    success: true,
                    error: if stdout.is_empty() {
                        None
                    } else {
                        Some(truncate(&stdout, 200))
                    },
                    latency_ms,
                }
            } else {
                TestConnectionResponse {
                    success: false,
                    error: Some(format!(
                        "'{command} --version' exited with code {}: {}",
                        output.exit_code,
                        truncate(&output.stderr, 300)
                    )),
                    latency_ms,
                }
            }
        }
        Err(CliRunError::NotFound(msg)) => TestConnectionResponse {
            success: false,
            error: Some(msg),
            latency_ms: started.elapsed().as_millis() as u64,
        },
        Err(CliRunError::TimedOut) => TestConnectionResponse {
            success: false,
            error: Some(format!("'{command} --version' timed out after 10 seconds.")),
            latency_ms: started.elapsed().as_millis() as u64,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn catalogo_de_vision_incluye_los_4_proveedores_conocidos() {
        let list = list_vision_providers();
        assert_eq!(list.len(), 4);
        assert!(list.iter().any(|e| e.id == "groq" && e.kind == "Http"));
        assert!(list
            .iter()
            .any(|e| e.id == "claude-code-cli" && e.kind == "Cli"));
        assert!(list
            .iter()
            .any(|e| e.id == "codex-cli" && e.kind == "Cli" && e.command == "codex"));
    }

    #[test]
    fn catalogo_de_texto_incluye_los_2_proveedores_conocidos() {
        let list = list_text_providers();
        assert_eq!(list.len(), 2);
    }

    #[tokio::test]
    async fn test_connection_rechaza_service_o_provider_vacios() {
        let err = test_connection(TestConnectionRequest {
            service: "".to_string(),
            provider: "groq".to_string(),
            api_key: None,
            model: None,
            base_url: None,
        })
        .await
        .unwrap_err();
        assert_eq!(err.0, "Service and Provider are required.");
    }

    #[tokio::test]
    async fn test_connection_exige_api_key_para_proveedor_http_del_catalogo() {
        let err = test_connection(TestConnectionRequest {
            service: "vision".to_string(),
            provider: "groq".to_string(),
            api_key: None,
            model: None,
            base_url: None,
        })
        .await
        .unwrap_err();
        assert_eq!(err.0, "Service, Provider, and ApiKey are required.");
    }

    #[tokio::test]
    async fn test_connection_custom_exige_base_url_y_model() {
        let err = test_connection(TestConnectionRequest {
            service: "vision".to_string(),
            provider: "custom".to_string(),
            api_key: Some("sk-test".to_string()),
            model: None,
            base_url: None,
        })
        .await
        .unwrap_err();
        assert_eq!(
            err.0,
            "Model and BaseUrl are required for custom providers."
        );
    }

    #[tokio::test]
    async fn test_connection_cli_no_exige_api_key_y_nunca_propaga_error() {
        // "claude-code-cli" con comando inexistente en este entorno de test — el resultado es
        // success:false, nunca un Err de Rust (FR-004).
        let response = test_connection(TestConnectionRequest {
            service: "vision".to_string(),
            provider: "claude-code-cli".to_string(),
            api_key: None,
            model: None,
            base_url: None,
        })
        .await
        .unwrap();
        // No afirmamos success (podría estar instalado en el entorno de CI), solo que no ha hecho
        // panic/Err y ha medido latencia.
        assert!(response.error.is_some() || response.success);
    }

    /// Levanta un servidor HTTP mínimo en 127.0.0.1 que responde una única petición con el cuerpo
    /// y código dados — evita añadir una dependencia de mocking solo para este test.
    async fn spawn_one_shot_http_server(status_line: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await;
            let response = format!(
                "{status_line}\r\nContent-Length: {}\r\nContent-Type: application/json\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn test_connection_http_exito_fr003() {
        let base_url = spawn_one_shot_http_server(
            "HTTP/1.1 200 OK",
            r#"{"choices":[{"message":{"content":"Hi"}}]}"#,
        )
        .await;

        let response = test_connection(TestConnectionRequest {
            service: "vision".to_string(),
            provider: "custom".to_string(),
            api_key: Some("sk-test".to_string()),
            model: Some("test-model".to_string()),
            base_url: Some(base_url),
        })
        .await
        .unwrap();

        assert!(response.success, "{response:?}");
        assert!(response.error.is_none());
    }

    #[tokio::test]
    async fn test_connection_http_error_de_la_api_no_propaga_excepcion_fr004() {
        let base_url =
            spawn_one_shot_http_server("HTTP/1.1 401 Unauthorized", r#"{"error":"bad key"}"#).await;

        let response = test_connection(TestConnectionRequest {
            service: "vision".to_string(),
            provider: "custom".to_string(),
            api_key: Some("sk-bad".to_string()),
            model: Some("test-model".to_string()),
            base_url: Some(base_url),
        })
        .await
        .unwrap();

        assert!(!response.success);
        assert!(response.error.unwrap().starts_with("HTTP 401"));
    }

    #[tokio::test]
    async fn test_connection_http_puerto_cerrado_da_success_false_no_panico() {
        // Nadie escucha en este puerto — error de red, no de validación.
        let response = test_connection(TestConnectionRequest {
            service: "vision".to_string(),
            provider: "custom".to_string(),
            api_key: Some("sk-test".to_string()),
            model: Some("test-model".to_string()),
            base_url: Some("http://127.0.0.1:1".to_string()),
        })
        .await
        .unwrap();

        assert!(!response.success);
        assert!(response.error.is_some());
    }
}
