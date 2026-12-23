# UAT consolidada — Gastos Familiares v0.3.0

Primer documento de UAT (User Acceptance Testing) consolidado del proyecto — antes de esto solo
existía un `quickstart.md` por cada spec (`specs/017-036`), sin ningún sitio único donde pasar
lista a todo de una sentada. Este documento junta los pasos de validación manual de las 20 specs
del agente remoto (`017` a `036`) en un solo checklist, en el orden en que tiene sentido probarlas
(de lo más básico — conectar el agente — a lo más específico).

## Cómo usar esto

- Cada bloque es la validación manual de una spec — marca `[x]` según vayas confirmando el
  resultado esperado contra el sistema real (producción, `https://gastosfamiliares.example.com`,
  o un entorno local si prefieres no tocar producción para algún paso destructivo).
- No es una suite automática — no sustituye a `cargo test`/`dotnet test` (que deben seguir en
  verde, ver nota de regresión más abajo), es la comprobación de que el comportamiento observable
  es el que las specs prometen, con datos y clics reales.
- Los pasos marcados **(destructivo)** modifican datos reales — mejor contra una instancia de
  prueba, o aceptando que hay que deshacer el cambio a mano después.
- **Fuera de alcance de este documento**: `specs/001-016` — son la documentación retrospectiva
  (AS-IS) de la aplicación `.NET` original, no capacidades nuevas que validar; su comportamiento
  ya está cubierto por `dotnet test` y por ser la base de la que `017-036` son el puerto a Rust.
- **Nota de obsolescencia**: `specs/033-agent-release-distribution/quickstart.md` todavía menciona
  `<worker>.workers.dev`/`wrangler deploy` (modo Cloudflare) — retirado del todo en `specs/034`
  (T021). Los pasos de esta UAT ya están adaptados al mecanismo real actual: `git tag` → GitHub
  Actions (`agent-build` → `release` → `control-plane-deploy`) → VPS propio
  (`gastosfamiliares.example.com`). Confirmado funcionando de extremo a extremo sin
  intervención manual con el propio tag `v0.3.0` que introdujo estas dos últimas specs.

### Regresión del backend `.NET` (repetida en casi todas las specs — una sola vez aquí)

- [ ] `dotnet test` sigue en verde tras toda la ronda de validación — ninguna de las specs
  `017-036` toca `src/GastosFamiliares.*`/`tests/GastosFamiliares.*`.

---

## 1. Núcleo: conexión, sesión y autenticación (specs/017, 029)

**Prerrequisito para todo lo demás**: agente compilado y corriendo, apuntando a
`wss://gastosfamiliares.example.com/agent-connect` (o a un control plane local con `docker
compose up` en `worker/`, para no tocar producción).

- [ ] El agente, al arrancar, genera (primer arranque) o recupera (arranques siguientes) su
  identidad criptográfica y muestra su `InstanceId` por consola/log.
- [ ] El agente completa el handshake de autenticación y queda conectado — sin ningún error de
  cuota de terceros (motivo original de `specs/034`).
- [ ] `GET /admin/agents` (con el `ADMIN_SECRET` del control plane) incluye el `InstanceId` del
  agente, con `platform`/`version` correctos.
- [ ] Abrir `https://gastosfamiliares.example.com/<InstanceId>/login`, iniciar sesión con un
  usuario válido → el navegador y el agente completan el intercambio de claves ECDH antes de
  enviar las credenciales; login correcto → acceso al dashboard.
- [ ] `GET /api/auth/me` con la sesión activa → `{ id, name, username, role }` del miembro
  correcto (no solo un eco del token).
- [ ] `GET /api/auth/me` sin token/con token inválido → `401`.
- [ ] **Aislamiento entre instancias**: con dos agentes conectados (dos `InstanceId` distintos),
  confirmar que la sesión de uno no da acceso en absoluto a los datos del otro.
- [ ] **Reconexión**: cortar la red del agente (o reiniciar el control plane) unos segundos y
  restaurarla → el agente reaparece en `GET /admin/agents` en 30s o menos, sin intervención
  manual.
- [ ] **Cifrado de extremo a extremo**: con las herramientas de red del navegador, confirmar que
  el cuerpo de las peticiones de negocio (incluido el login) nunca viaja en claro — solo bytes
  cifrados en el `payload` de la envolvente RPC.

---

## 2. Ciclo de vida de tickets (spec/018)

- [ ] Crear un gasto manual (`POST /api/tickets`, fecha + miembro + importe + ≥1 línea) → `200`,
  `processingStatus: "Completed"`, `validationStatus: "Pending"`, `entryMethod: "Manual"`.
- [ ] Guardar una revisión completa (`PUT /api/tickets/{id}/review`) con líneas/repartos que sumen
  el 100%/total → `200`, y `GET` posterior devuelve exactamente esas líneas y repartos.
- [ ] Repetir con repartos que NO sumen el 100% → `400`.
- [ ] Cambiar de estado (`PATCH /api/tickets/{id}/status`) a `"Valid"` → `200`; intentar volver a
  `"Pending"` → `400` explícito.
- [ ] **(destructivo)** Borrar un ticket (`DELETE /api/tickets/{id}`) → sin líneas ni repartos
  huérfanos después (verificable en el `.sqlite` del agente).
- [ ] `GET /api/tickets/ids` con ≥3 tickets → permite calcular anterior/siguiente.
- [ ] `POST /api/tickets/normalize` con un texto nuevo + artículo genérico válido → `200`,
  `found: true`, equivalencia creada; repetir la misma llamada → misma respuesta, sin duplicar.
- [ ] **Aislamiento cross-instance**: repetir los pasos destructivos con dos agentes — un
  `SessionToken` de uno nunca lee/modifica tickets del otro.

---

## 3. Captura y análisis por IA de tickets (specs/030, 031, 036)

- [ ] `GET /api/providers/vision` y `GET /api/providers/text` → catálogo estático completo (Groq,
  GLM-4V, Claude Code CLI, Codex CLI — este último nuevo en v0.3.0 — según servicio).
- [ ] `POST /api/providers/test-connection` con un proveedor HTTP sin `apiKey` → `400`; con un
  proveedor `"custom"` sin `baseUrl`/`model` → `400`; nunca un `500` con ningún dato.
- [ ] Con "Groq" activo y una API key real: procesar una foto de ticket real → el ticket termina
  en `Completed` con comercio/fecha/líneas/importes extraídos; cada línea tiene siempre
  `genericArticleCode`/`vatRate`/`unit`/`taxBase` rellenos (real o su default documentado: 21% IVA,
  "U." como unidad, "UNKNOWN" + revisión si no hay match de catálogo).
- [ ] Con "Claude Code CLI" activo (comando `claude` instalado y autenticado en la máquina del
  agente): procesar el mismo tipo de ticket → mismo resultado, misma forma, calidad comparable a
  Groq. **(Nuevo en v0.3.0 — antes solo hacía `test-connection`, no análisis real.)**
- [ ] Con "Codex CLI" activo (comando `codex` instalado y autenticado): mismo resultado.
  **(Nuevo en v0.3.0, sin precedente .NET.)**
- [ ] Forzar un fallo de proveedor CLI (renombrar el comando temporalmente) → el ticket termina en
  `Failed` con `errorMessage` claro, nunca se queda `Processing` indefinidamente, nunca un panic
  del agente. Restaurar el comando después.
- [ ] Confirmar que el catálogo de **Texto** sigue sin análisis real conectado (solo
  `test-connection`) — la interpretación de extractos bancarios por IA sigue sin existir, a
  propósito (ver sección 5).

---

## 4. Miembros, proveedores y catálogo (specs/019, 020, 021)

- [ ] Crear un miembro sin `username`/`password` → `200`, sin credenciales.
- [ ] Crear un miembro con `username`+`password` → login con esas credenciales → `200`.
- [ ] `PUT /api/members/{id}/password` sobre un miembro sin `username` → `409`.
- [ ] Cambiar la contraseña de un miembro con credenciales → login con la nueva → `200`, con la
  antigua → `401`.
- [ ] **(destructivo)** `DELETE /api/members/{id}` → login posterior con sus credenciales → `401`.
- [ ] Crear un proveedor con tipo `"Supermercado"`, y otro con `"supermercado"` (distinta
  capitalización) → el catálogo de tipos solo tiene 1 entrada (case-insensitive).
- [ ] Crear una ubicación vinculada a un proveedor → intentar borrar el proveedor con la ubicación
  aún vinculada → `409` con el conteo; borrar la ubicación primero → ahora sí se puede.
- [ ] Crear un artículo genérico sin `origin` → `origin: "Manual"`; crear otro con el mismo
  `name` → `409`.
- [ ] Crear/listar/borrar una equivalencia manual de artículo → aparece/desaparece del listado
  filtrado correctamente.
- [ ] `GET` sobre ids inexistentes de cualquiera de estos recursos → `404`.

---

## 5. Configuración, gastos periódicos y extractos bancarios (specs/022, 023, 024)

- [ ] `GET /api/settings` → `200` (lista, puede estar vacía); `PUT` con clave nueva → aparece en
  `GET` posterior; `PUT` con la misma clave y otro valor → upsert (se actualiza, no duplica).
- [ ] Crear un gasto periódico mensual con `nextDate` de hoy y un reparto → `200`; editarlo
  (importe, repartos) → cambios persisten; **(destructivo)** borrarlo → `404` después.
- [ ] Crear un banco + una cuenta con 2 miembros → `200` ambos.
- [ ] Subir un CSV de 3 movimientos (cabecera + 1 ingreso + 2 gastos, en Base64) → `200`, lote
  `Parsed`, `recordCount: 3`; `GET .../review` → 3 registros, ninguno duplicado.
- [ ] `POST .../confirm` con los 3 confirmados → `200`, `ticketsCreated: 3` — el ingreso se
  reparte 100% a quien subió el extracto (si sigue siendo miembro), los gastos se reparten a
  partes iguales entre los miembros de la cuenta.
- [ ] Volver a subir el mismo CSV (mismo hash) → los 3 movimientos del nuevo lote se marcan como
  duplicados de los ya importados.
- [ ] `GET /api/bankaccounts/{id}/balance` → `currentBalance` coherente con el saldo inicial + la
  suma con signo de los movimientos importados.
- [ ] Confirmar que sigue sin existir interpretación por IA del formato de extracto (siempre el
  mismo CSV fijo de 3-4 columnas) — no prometido todavía, ver landing pública sección 14.

---

## 6. Dashboard e informes (specs/025, 026)

- [ ] Con al menos un ticket validado + reparto ya creado, consultar el resumen del dashboard para
  un rango que lo cubra → `totalSpent`/`memberSplits` reflejan los datos reales.
- [ ] Consultar un rango sin ningún dato → todo en cero/listas vacías, sin error.
- [ ] `AportacionVsGasto` sin fechas → rango por defecto (día 1 del mes actual a hoy).
- [ ] `TopProductos` con datos ya sembrados → `chartData`/`tableData` coherentes; exportar a CSV →
  fichero con BOM + cabecera + filas.
- [ ] Exportar un informe sin datos en el rango → CSV válido, solo el BOM (sin error ni CSV roto).

---

## 7. Datos semilla, copias de seguridad y bot de Telegram (specs/027, 028, 032, 035)

- [ ] Arrancar el agente sobre una base de datos vacía → log confirma admin sembrado + catálogo
  base (categorías/proveedores/locales/artículos/equivalencias); reiniciar (misma base) → nada
  duplicado.
- [ ] `GET /api/backups/settings` sin configurar nunca → `retentionDays: 30`, programación diaria
  a las 3:00.
- [ ] `PUT /api/backups/settings` con `telegramChannelId` no numérico → `400`.
- [ ] `POST /api/backups/trigger` → `200`, fichero `backup_<timestamp>.sqlite` real en el
  directorio de backups, tamaño > 0.
- [ ] **(destructivo)** Crear un miembro, disparar otra copia, borrar el miembro,
  `POST /api/backups/{filename}/restore` con la copia anterior → el miembro vuelve a estar
  presente.
- [ ] Intento de recorrido de rutas en el nombre de fichero de restauración → `400`.
- [ ] Con el bot de Telegram configurado: enviar una foto de ticket desde un `telegram_id`
  registrado → el ticket se crea y se procesa en segundo plano; desde uno NO registrado → rechazo
  explícito, nada se crea.
- [ ] Botones de acción del bot (`validate`/`reject`/`review`/`createprovider`) sobre un ticket
  recién capturado → cada uno hace lo esperado; un callback malformado o de un ticket inexistente
  → respuesta específica, nunca un fallo silencioso del bot.
- [ ] Enviar al bot un documento que NO sea `backup_*.zip` → se rechaza con el mensaje de ayuda
  correspondiente.
- [ ] **Nuevo en v0.3.0 — subida automática a Telegram** (`specs/035`): con
  `Backup:TelegramChannelId`/`Telegram:BotToken` configurados y el bot con permiso de escritura en
  el canal, disparar una copia → el fichero aparece como documento en el canal en menos de 1
  minuto.
- [ ] Con el bot SIN permiso de escritura en el canal (o el canal mal configurado): la copia local
  se crea igual, sin ningún cambio en la respuesta de "copia creada" — solo una entrada de log de
  aviso. **Esta validación de red real queda pendiente en esta ronda** — no había credenciales de
  un bot/canal de Telegram real disponibles al implementar la spec; repetir aquí con las tuyas.
- [ ] Sin canal configurado: cero intentos de red hacia Telegram al crear una copia.

---

## 8. Publicación y despliegue (specs/033, 034)

- [ ] `git tag vX.Y.Z && git push origin vX.Y.Z` → se dispara `agent-build` (matriz de
  plataformas) y, sin esperar al job de macOS Intel (best-effort, no bloqueante), `release`
  publica el artifact y dispara `control-plane-deploy` **por sí solo**, sin intervención manual —
  confirmado real con `v0.3.0` en esta misma sesión.
- [ ] `docker compose ps` en el VPS → ambos servicios (`control-plane`, túnel de Cloudflare
  externo) arriba; `docker compose logs control-plane` muestra actividad reciente con detalle
  suficiente para diagnosticar.
- [ ] `https://gastosfamiliares.example.com/` (sin `InstanceId`) → landing pública, no un
  login — con las 4 (bueno, 3 hoy: sin macOS Intel) plataformas de descarga y la versión correcta.
- [ ] `https://gastosfamiliares.example.com/version.json` → versión y rutas de descarga
  coinciden con el último tag publicado.
- [ ] `https://gastosfamiliares.example.com/<InstanceId>/login` de una instancia real → login
  y dashboard funcionan exactamente igual que siempre, sin que la migración se note.
- [ ] `docker kill` del contenedor del control plane en el VPS → vuelve a `Up` solo, en segundos,
  sin intervención manual (`restart: unless-stopped`).
- [ ] Forzar un fallo real en `build` (p. ej. un test roto en una rama de prueba, tagueada) → el
  job `release` no llega a ejecutarse (`skipped`, no `failed`); la versión servida en producción
  sigue siendo la última buena, sin cambios.
