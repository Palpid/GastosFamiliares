# Feature Specification: Subida automática de la copia de seguridad diaria a Telegram

**Feature Branch**: `035-agent-telegram-backup-upload`

**Created**: 2026-08-27

**Status**: Draft

**Input**: User description: "Subida automática de la copia de seguridad diaria a Telegram en el
agente Rust — puerto de `BackupService.TryUploadToTelegramAsync` de la versión .NET
(`src/GastosFamiliares.Infrastructure/Services/BackupService.cs`). Tras crear la copia de
seguridad diaria (`domain::backups::run_daily_loop` en el agente), si el ajuste
`Backup:TelegramChannelId` tiene un valor numérico válido configurado, el agente sube el fichero
de backup recién creado a ese canal de Telegram usando el bot ya conectado
(`specs/032-agent-telegram-bot`). Es best-effort: un fallo al subir a Telegram (canal inválido,
bot desconectado, error de red) se registra en el log pero NUNCA hace fallar la propia copia de
seguridad, que ya existe en disco de todas formas. Sin canal configurado, se omite silenciosamente
(mismo comportamiento que hoy: log a nivel Debug). Esta capacidad estaba explícitamente excluida
de `specs/028-agent-backups` (FR-002/003/004/007 de `specs/008`, diferidas a
`specs/014-telegram-bot`) y de `specs/032-agent-telegram-bot` (que solo portó la RECEPCIÓN de
backups por Telegram, no la subida automática) — esta spec cierra ese hueco."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - La copia diaria llega también a Telegram sin intervención (Priority: P1)

Como responsable del proyecto, quiero que la copia de seguridad diaria que ya se genera en local
se suba también, sola, a mi canal de Telegram configurado, para tener una copia fuera de mi propio
ordenador sin tener que acordarme de hacerlo a mano.

**Why this priority**: Es el propósito completo de la landing pública ya publica esta capacidad
como funcionalidad real ("Copia de seguridad diaria automática... también puedes restaurar
enviándole al bot un fichero de copia") — hoy solo la mitad (recepción/restauración) es cierta;
sin la subida, la promesa de "copia fuera de tu ordenador" no se cumple.

**Independent Test**: Con `Backup:TelegramChannelId` configurado a un canal real donde el bot ya
tiene permiso de escritura, forzar (o esperar) la ejecución de la copia diaria y comprobar que el
fichero de backup (`backup_<timestamp>.sqlite` — ver nota de formato más abajo) aparece como
documento en ese canal, en minutos.

## Nota de formato, encontrada durante la investigación de esta spec

El baseline .NET comprime la copia en un `.zip` (`backup_{timestamp}.zip`, con la base de datos
más las imágenes de los tickets dentro); el agente Rust (`domain::backups::create_backup`,
`specs/028-agent-backups`) genera hoy un `.sqlite` sin comprimir (`VACUUM INTO`, sin imágenes) —
una simplificación ya decidida en esa spec, no algo que esta spec cambie. Esta spec sube **el
fichero que el agente ya produce hoy**, tal cual, sin comprimirlo ni cambiar su formato — no
replica el `.zip` de .NET. Como consecuencia, ya documentada como límite conocido y fuera de
alcance aquí: la validación de nombre del lado de recepción por Telegram
(`domain::telegram::is_valid_backup_filename`, `specs/032-agent-telegram-bot`) solo acepta
`backup_*.zip`, así que una copia subida automáticamente por esta spec no sería aceptada de vuelta
por el flujo de restauración vía Telegram tal cual — esa inconsistencia preexistente entre
recepción (`.zip`) y generación (`.sqlite`) no se resuelve en esta spec.

**Acceptance Scenarios**:

1. **Given** `Backup:TelegramChannelId` configurado con un ID numérico válido y el bot conectado,
   **When** se genera la copia de seguridad diaria, **Then** el fichero de backup recién creado se
   sube como documento a ese canal de Telegram.
2. **Given** la copia de seguridad ya se ha guardado en disco correctamente, **When** la subida a
   Telegram falla (canal inexistente, bot sin permiso, sin red), **Then** la copia de seguridad
   local sigue existiendo sin cambios y el proceso de backup se considera igualmente exitoso — el
   fallo de Telegram solo se registra en el log.
3. **Given** `Backup:TelegramChannelId` sin configurar (vacío o ausente), **When** se genera la
   copia de seguridad diaria, **Then** no se intenta ninguna subida a Telegram y no se genera
   ningún error visible — solo una entrada de log de nivel Debug.
4. **Given** `Backup:TelegramChannelId` configurado con un valor no numérico, **When** se genera la
   copia de seguridad diaria, **Then** la subida se omite con una entrada de log de advertencia
   (canal inválido), sin afectar a la copia local.

### Edge Cases

- ¿Qué pasa si el bot de Telegram no está conectado/autenticado en el momento de la copia diaria
  (p. ej. token inválido, sin red)? La subida falla igual que cualquier otro fallo de red — se
  registra, no bloquea la copia local.
- ¿Qué pasa si el fichero de backup supera el límite de tamaño de subida de la Bot API de Telegram
  (50 MB para bots)? Se trata como un fallo más de subida (best-effort, se registra) — no se
  trocea ni se comprime de forma especial; esta spec no introduce esa capacidad.
- ¿Qué pasa si se genera más de una copia de seguridad en el mismo periodo (p. ej. una manual
  además de la diaria automática)? Cada copia de seguridad recién creada intenta su propia subida,
  igual que hoy hace `TryUploadToTelegramAsync` en cada llamada a `CreateBackupAsync` — no solo la
  automática diaria.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Tras crear con éxito cualquier copia de seguridad (automática diaria o manual), el
  sistema MUST intentar subirla al canal de Telegram configurado en `Backup:TelegramChannelId`, si
  ese ajuste tiene un valor.
- **FR-002**: Sin `Backup:TelegramChannelId` configurado, el sistema MUST omitir la subida sin
  generar ningún error visible al usuario.
- **FR-003**: Un valor de `Backup:TelegramChannelId` que no sea un identificador numérico válido
  MUST tratarse como "canal inválido" — se omite la subida y se registra una advertencia, sin
  afectar a la copia de seguridad ya creada.
- **FR-004**: Un fallo de la subida a Telegram (canal inválido, bot desconectado, error de red,
  fichero rechazado) MUST registrarse pero NUNCA MUST hacer fallar ni deshacer la copia de
  seguridad local ya creada — la copia de seguridad se considera completa en cuanto existe en
  disco, independientemente del resultado de la subida.
- **FR-005**: La subida MUST reutilizar la conexión del bot de Telegram ya establecida
  (`specs/032-agent-telegram-bot`) — esta spec no introduce una segunda conexión ni credenciales
  nuevas.
- **FR-006**: El fichero subido a Telegram MUST ser el mismo fichero de copia de seguridad ya
  guardado en la carpeta de copias de seguridad local (hoy, `backup_<timestamp>.sqlite` —
  ver "Nota de formato"), sin transformarlo ni comprimirlo.

### Key Entities

Esta spec no introduce entidades de datos nuevas — reutiliza el fichero de backup ya generado por
`domain::backups` (`specs/028-agent-backups`) y la conexión de bot ya gestionada por
`crate::telegram` (`specs/032-agent-telegram-bot`). El único dato ya existente que esta spec
consume, sin cambiarlo, es el ajuste `Backup:TelegramChannelId`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Con un canal configurado y el bot conectado, el 100% de las copias de seguridad
  creadas con éxito aparecen también como documento en el canal de Telegram, en menos de 1 minuto
  desde que la copia local termina.
- **SC-002**: Un fallo de subida a Telegram nunca provoca la pérdida ni la ausencia de la copia de
  seguridad local — la tasa de copias locales completadas con éxito no cambia respecto a hoy
  (antes de esta spec), con o sin Telegram disponible.
- **SC-003**: Sin canal configurado, el comportamiento de la copia de seguridad diaria es
  idéntico al actual (sin esta spec) — cero intentos de red adicionales, cero mensajes de error
  visibles.

## Assumptions

- El bot de Telegram y su conexión ya existen y funcionan (`specs/032-agent-telegram-bot`) — esta
  spec solo añade una llamada de subida de documento sobre esa conexión ya establecida, no crea
  infraestructura de bot nueva.
- El límite de tamaño de subida de la Bot API de Telegram (50 MB por documento para bots) no se
  gestiona de forma especial en esta ronda — si una copia de seguridad supera ese límite, la
  subida falla como cualquier otro error de red (FR-004), sin trocear ni comprimir de forma
  distinta a como ya se comprime hoy.
- El identificador de canal (`Backup:TelegramChannelId`) ya se valida como numérico al guardarse
  desde Ajustes (`specs/028-agent-backups`, FR-008) — esta spec revalida igualmente en el momento
  de la subida (FR-003) por si el valor almacenado cambiara de forma inválida por otra vía.
