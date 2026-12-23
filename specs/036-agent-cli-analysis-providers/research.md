# Research: Análisis real de tickets vía proveedores CLI (visión)

## Decisión 1 — Reutilizar el patrón de subproceso ya existente, generalizado

**Decisión**: Extraer un helper compartido `run_cli(command, args, timeout) -> Result<CliOutput,
String>` en `agent/src/domain/ai_providers.rs` (o un módulo hermano `cli_process.rs`), basado en
`tokio::process::Command` + `tokio::time::timeout` — mismo patrón exacto ya probado en
`test_cli_connection` (líneas 291-347 de `ai_providers.rs`), generalizado para aceptar argumentos
arbitrarios en vez de fijar `--version`. `analyze_image_cli` (nuevo) y `test_cli_connection`
(existente) pasan a compartir este helper.

**Rationale**: Es exactamente el mismo problema que ya resolvió `CliProcessRunner.cs` en .NET (su
propio comentario dice explícitamente: *"Used by every CLI-based IVisionService adapter so the
process-handling logic isn't duplicated per CLI"*) — Rust ya tiene la mitad de esa solución
(`test_cli_connection`), solo hay que generalizarla en vez de duplicarla.

**Alternatives considered**: Escribir el spawn del proceso inline dentro de `analyze_image_cli`,
duplicando la lógica de `test_cli_connection` — rechazado por violar el Principio VII (cambio
mínimo, no duplicar lo que ya existe).

## Decisión 2 — Contrato de invocación de Claude Code CLI (puerto directo de .NET)

**Decisión**: Invocar `claude -p "<prompt>" --allowedTools Read --output-format json`, con el
mismo prompt que ya construye `build_system_prompt`/`BuildPrompt` — pidiendo a la CLI que lea el
fichero de imagen por su ruta en disco (`header.image_path`, ya persistido antes de esta llamada,
`VisionPrompts.BuildSystemPrompt` ya existe en `vision_processing.rs`/su equivalente .NET). La
salida (`stdout`) es un envoltorio JSON `{"type":"result","is_error":bool,"result":"...",...}` —
el JSON de `FiscalExtractionResult` real vive *dentro* del campo string `result`, posiblemente
envuelto en fences de markdown. Parseo en dos pasos: (1) extraer el envoltorio con un escaneo del
primer `{`/último `}` balanceado (tolerando fences ```json ... ```), (2) si `is_error` es `true`,
fallo; si no, repetir el mismo escaneo sobre el contenido de `result` para sacar el
`FiscalExtractionResult` real.

**Rationale**: Es el comportamiento ya validado en producción por `ClaudeCodeCliVisionAdapter.cs`
— puerto verbatim, no una reinvención. `--allowedTools Read` limita la CLI a solo poder leer
ficheros (no ejecutar comandos ni escribir), razonable para un proceso no interactivo disparado
por el agente.

**Alternatives considered**: Pasar la imagen como base64 en el propio prompt (evitaría depender
de que la CLI tenga acceso al fichero) — rechazado porque el baseline .NET ya usa la ruta en disco
con éxito y es más simple (sin inflar el prompt con datos binarios codificados); mantiene el mismo
comportamiento observado.

## Decisión 3 — Contrato de invocación de Codex CLI (VERIFICADO contra el ejecutable real, T007)

**Decisión**: `codex exec` (v0.146.0, verificado en esta máquina) es el modo no interactivo real,
y resulta MÁS simple que el de Claude Code CLI — no hace falta portar el envoltorio
`is_error`/`result` en absoluto:

- `-i, --image <FILE>` adjunta la imagen directamente (a diferencia de Claude, que la lee vía su
  herramienta `Read` a partir de una ruta mencionada en el prompt) — no hace falta mencionar la
  ruta en el prompt, se pasa como flag.
- `-o, --output-last-message <FILE>` escribe el mensaje final del agente, **limpio**, en un
  fichero — verificado con una invocación real (`codex exec -s read-only --skip-git-repo-check -o
  <file> '...responde con este JSON...'`): el fichero contenía exactamente
  `{"ok":true,"test":"codex-cli"}`, sin envoltorio, sin ruido de `stdout` (que sí lleva cabecera de
  sesión, avisos de conectores MCP no relacionados, "tokens used", etc. — por eso se lee el
  fichero de `-o`, nunca `stdout`).
- `-s read-only` limita el sandbox a solo lectura (equivalente en intención a `--allowedTools
  Read` de Claude) — el proceso no necesita escribir ni ejecutar nada más que analizar la imagen.
- `--skip-git-repo-check` evita que Codex se queje de que el directorio de trabajo del agente no
  es un repositorio git.

Invocación real: `codex exec -i <image_path> -s read-only --skip-git-repo-check -o <tmp_output>
"<prompt>"` — el prompt reutiliza el mismo `build_system_prompt` que HTTP/Claude, sin necesitar
mencionar la ruta de la imagen (va como flag `-i`). El parseo del contenido de `<tmp_output>`
reutiliza el mismo extractor de bloque JSON balanceado que Claude (T005) como red de seguridad por
si el modelo decide envolver la respuesta en fences pese a las instrucciones — pero sin el paso de
desenvolver `is_error`/`result`, que no existe en este camino.

**Rationale**: Diseño verificado con una invocación real, no adivinado — más simple que Claude
Code CLI en este caso concreto (Codex ya separa la respuesta "limpia" del ruido de diagnóstico por
diseño de su propia CLI, vía `-o`).

**Alternatives considered**: Usar `--json` (eventos JSONL a stdout) y extraer el evento final —
rechazado por más complejo sin necesidad, cuando `-o` ya da directamente el contenido limpio que
se busca. Copiar el envoltorio `is_error`/`result` de Claude sin verificar — habría sido
incorrecto: Codex no tiene ese envoltorio.

## Decisión 6 — `--add-dir` obligatorio para Claude Code CLI (bug real encontrado en validación en vivo)

**Decisión**: `analyze_image_cli_claude` MUST pasar `--add-dir <carpeta-padre-de-image_path>`
además de `--allowedTools Read`.

**Rationale**: Validación en vivo (T006) con una imagen fuera del directorio de trabajo del
proceso reprodujo un fallo real: la CLI respondió con éxito (`is_error: false`) pero rehusó leer
el fichero — *"No puedo leer o procesar imágenes ubicadas en rutas de archivo local que no me
hayas subido directamente..."* — el `Read` tool de Claude Code restringe su propio acceso a un
directorio de confianza (por defecto, el cwd del proceso) que no tiene por qué incluir la carpeta
de datos real del agente (p. ej. `%ProgramData%\GastosFamiliaresAgent\...`, casi nunca el cwd del
binario del agente). Repetido con `--add-dir <carpeta de la imagen>`: éxito, extracción correcta
verificada con datos reales (comercio, líneas, importes coincidentes con el ticket sintético).
Este fallo es silencioso desde el punto de vista de "proceso" — exit code 0, `is_error: false` —
por lo que ningún test que no invoque la CLI real (como los `Err` esperados con un comando
inexistente) lo habría detectado; solo la validación en vivo lo encontró.

**Alternatives considered**: Fijar el cwd del subproceso a la carpeta de datos del agente en vez
de usar `--add-dir` — rechazado: cambiaría el cwd de todo el proceso hijo sin necesidad, cuando
`--add-dir` ya resuelve exactamente este caso sin efectos secundarios.

## Decisión 7 — Codex CLI en Windows necesita `cmd /C` + prompt por stdin (bug real, T011)

**Decisión**: `run_cli` (helper compartido) reintenta automáticamente vía `cmd /C <command>
<args...>` cuando el spawn directo falla por "no encontrado", solo en Windows. Además, el prompt
de Codex viaja por **stdin** (`codex exec` ya soporta leerlo así cuando no se da como argumento
posicional), nunca como argumento de `argv`.

**Rationale**: Validación en vivo (T011) reprodujo un fallo real: `codex` en Windows se instala
vía npm como `codex.cmd` (shim de traducción, no un `.exe` nativo) — `Command::new("codex")` de
Rust invoca `CreateProcessW` directamente, que no puede ejecutar un `.cmd` sin un intérprete
(`cmd.exe`), y falla con "not found" pese a que `codex` sí está instalado y en el `PATH` (`which
codex` lo encuentra porque el shell sí resuelve extensiones vía `PATHEXT`). Confirmado el fix con
una invocación real tras el cambio: éxito, extracción correcta (incluso más completa que Claude en
la misma prueba — CIF, número de ticket y fecha detectados). El prompt se movió a stdin porque el
reintento vía `cmd /C` reparte los argumentos por el parseo de `cmd.exe`, notoriamente frágil con
texto largo/multilínea que contenga caracteres especiales de `cmd.exe` (`&`, `|`, `^`, `%`) — stdin
evita el problema de raíz, no solo lo mitiga.

**Alternatives considered**: Resolver la extensión `.cmd` explícitamente por plataforma (`if
cfg!(windows) { format!("{command}.cmd") }`) — rechazado: frágil (asume la extensión exacta,
rompe para un `.bat` o un `.exe` nativo como Claude) frente a un reintento genérico que solo actúa
cuando el spawn directo de verdad falla. Pasar el prompt de Claude también por stdin por
consistencia — no necesario: Claude es un `.exe` nativo, no pasa por `cmd.exe`, y su invocación
directa con el prompt como argumento ya está verificada funcionando (Decisión 6).

## Decisión 4 — Extender `VisionConfig` con `kind`/`command`, sin tocar su forma pública por RPC

**Decisión**: Añadir dos campos a `VisionConfig` (`kind: String`, `command: String`), poblados por
`resolve_config` desde `CatalogEntry` (ya trae ambos) — solo cuando el proveedor activo está en el
catálogo estático; un proveedor `"custom"` (fuera de catálogo) sigue sin poder ser `"Cli"` (ya es
así hoy: el modo CLI solo tiene sentido para entradas de catálogo con un `command` fijo, igual que
`test_connection` ya asume). `process_ticket` branch: `if config.kind == "Cli" { analyze_image_cli
(...) } else { analyze_image(...) }`.

**Rationale**: Cambio mínimo sobre una estructura ya existente y de uso interno (no serializada
directamente al RPC del navegador) — no rompe ningún contrato externo.

**Alternatives considered**: Crear un `enum VisionProvider { Http(...), Cli(...) }` en vez de
extender el struct plano — más "correcto" en abstracto, pero mayor cambio de superficie sobre
`resolve_config`/`process_ticket` sin beneficio real para dos variantes; rechazado por Principio
VII.

## Decisión 5 — Timeout de 3 minutos, igual que el baseline .NET

**Decisión**: `Duration::from_secs(180)` para la invocación real, frente a los 10s del
`test_cli_connection` existente (FR-004 de la spec exige que sea mayor).

**Rationale**: Valor ya validado en producción por `ClaudeCodeCliVisionAdapter.DefaultTimeout`
(`TimeSpan.FromMinutes(3)`) — sin motivo para inventar un valor distinto.

**Alternatives considered**: Un timeout configurable por ajuste — fuera de alcance de esta spec
(no lo pide ningún FR); se puede añadir después si la operación real demuestra necesitarlo.
