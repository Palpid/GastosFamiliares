# Contrato: subida de backup a Telegram

## RPC / rutas — sin cambios

- `POST /api/backups/trigger` (manual) y la copia automática diaria — misma forma de respuesta que
  hoy (`BackupInfo` + `message`), la subida a Telegram no aparece en la respuesta ni la condiciona
  (FR-004: el resultado de crear la copia no depende del resultado de subirla).
- Sin ruta nueva, sin campo nuevo en ningún DTO existente.

## Contrato observable

- **Con canal y token configurados, subida con éxito**: el documento aparece en el canal de
  Telegram configurado, con el mismo nombre de fichero que en disco. La respuesta de
  crear/disparar la copia sigue siendo exactamente la de hoy.
- **Con canal y token configurados, subida fallida** (canal inválido, bot sin permiso, red): la
  copia de seguridad local existe igual que si no hubiera Telegram configurado en absoluto; solo
  cambia una entrada de log (`tracing::warn!`), invisible para el usuario del backoffice salvo que
  consulte los logs del agente.
- **Sin canal o sin token configurado**: cero llamadas de red adicionales — comportamiento
  idéntico a antes de esta spec.

## Qué NO cambia

- El formato del fichero de backup (`backup_<timestamp>.sqlite`, sin comprimir — ver "Nota de
  formato" en `spec.md`).
- El esquema de `AppSettings`/`domain::settings` — reutiliza dos claves ya existentes.
- El flujo de recepción/restauración de backups por Telegram (`specs/032`) — sin cambios, incluida
  su inconsistencia preexistente de aceptar solo `.zip`.
