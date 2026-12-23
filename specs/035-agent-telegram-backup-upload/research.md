# Research: Subida automática de la copia de seguridad diaria a Telegram

## Decisión 1 — `sendDocument` vía `multipart/form-data`, no vía el helper JSON genérico

**Decisión**: Añadir `TelegramApi::send_document(chat_id, filename, bytes)` como método propio,
construyendo la petición directamente con `reqwest::multipart::Form`/`Part` en vez de reutilizar
el helper privado `call<T>` (que serializa el cuerpo como JSON, `.json(body)`).

**Rationale**: La Bot API de Telegram exige `multipart/form-data` para `sendDocument` (sube un
fichero binario) — el resto de llamadas ya implementadas (`getUpdates`, `sendMessage`, etc.) son
JSON puro. Activar la feature `multipart` de `reqwest` (ya presente como dependencia, sin
`Cargo.toml` nuevo) es la única forma soportada de construir ese tipo de petición sin escribir a
mano el encoding `multipart`.

**Alternatives considered**: Escribir el multipart a mano (boundary, headers) sobre el cliente
`reqwest` ya en modo JSON — rechazado, reinventa lo que la propia feature de `reqwest` ya resuelve
de forma probada.

## Decisión 2 — `create_backup` se QUEDA síncrona (revisada tras un fallo real de compilación)

**Decisión original (rechazada en la implementación)**: `create_backup` pasaba a `async fn`, con
la subida a Telegram como último paso interno (`.await` sobre una función que recibía
`&Connection`).

**Por qué se rechazó, con evidencia real**: al implementarlo, `cargo check` falló en
`main.rs:86` (`tokio::spawn(domain::backups::run_daily_loop(...))`) con *"future returned by
`run_daily_loop` is not `Send`"* — causa: `rusqlite::Connection` es `Send` pero no `Sync`, y
CUALQUIER parámetro `&Connection` en una `async fn` queda capturado en el estado inicial del
generador de esa función (el estado "antes del primer `poll`" necesita todos los parámetros para
poder arrancar la ejecución) — así que ese estado es `!Send` con independencia total de si `conn`
se usa o no después de un `.await` interno. En cuanto esa función se llama con `.await` desde
dentro de algo que acaba en `tokio::spawn` (aquí, `run_daily_loop`), el `!Send` se propaga hacia
arriba y rompe la compilación. Esto coincide exactamente con una lección ya registrada de este
mismo proyecto (memoria de sesión: *"rusqlite::Connection is Send but not Sync — pass by value,
not &Connection, across an .await inside anything spawned"*), de la ronda de specs/029-032.

**Decisión final**: `create_backup` se queda `pub fn` (síncrona), exactamente como antes de esta
spec. La subida a Telegram se separa en dos funciones: `resolve_telegram_upload_target(conn,
filename) -> Option<(i64, String)>` (síncrona, usa `&Connection` pero SIN cruzar ningún `.await`
— termina antes de que exista cualquier future) y `upload_backup_to_telegram(channel_id,
bot_token, filename, path)` (async, sin `&Connection` en su firma en absoluto — solo tipos
`Send`). Cada llamador (`run_daily_loop`, `rpc::dispatch::handle_backup_route`) hace la secuencia
él mismo: `create_backup(&conn, ...)` → `resolve_telegram_upload_target(&conn, ...)` →
`upload_backup_to_telegram(...).await`. Se acepta la pequeña duplicación de esta secuencia de 3
llamadas en los 2 sitios como el precio correcto de la restricción de `Send`, en vez de intentar
esconderla dentro de una única función que la reintroduciría.

**Alternatives considered**: Mantener la subida dentro de `create_backup` pasando `Connection` por
VALOR en vez de por referencia (consumiendo la conexión) — rechazado: ambos llamadores necesitan
seguir usando su conexión después de crear el backup (p. ej. para las siguientes iteraciones del
bucle diario, o para el resto de lógica de `handle_backup_route`), así que no pueden cederla.
`tokio::spawn` fire-and-forget para la subida desde código síncrono — rechazado: pierde el control
de errores directo que exige el best-effort de FR-004 (loguear con contexto claro), y complica el
testing sin ganar nada frente a la solución con dos funciones separadas.

## Decisión 3 — Formato real del fichero: `.sqlite`, no `.zip` (ver también "Nota de formato" en spec.md)

**Decisión**: Subir tal cual el fichero que `create_backup` ya produce hoy
(`backup_<timestamp>.sqlite`), sin comprimir ni renombrar.

**Rationale**: El baseline .NET comprime en `.zip` (`BackupService.cs:45`, incluye imágenes de
tickets); el puerto Rust (`specs/028`) ya simplificó a un `.sqlite` sin comprimir — decisión ya
tomada en esa spec, no en esta. Cambiarlo ahora sería expandir el alcance de esta spec (que es
solo "conectar la subida", no "cambiar el formato del backup"). La inconsistencia resultante con
`is_valid_backup_filename` (que solo acepta `.zip` en el lado de RECEPCIÓN, `specs/032`) queda
documentada como límite conocido preexistente, no resuelta aquí.

**Alternatives considered**: Comprimir a `.zip` en esta misma spec para cerrar también esa
inconsistencia — rechazado por alcance (Principio VII): sería una feature distinta
("comprimir los backups"), con su propio impacto en `list_backups`/`restore_backup`/tests
existentes, fuera de lo que pide la petición original del usuario.
