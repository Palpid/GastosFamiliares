# Quickstart: validar la subida de backups a Telegram

## Prerrequisitos

- Agente compilado y corriendo con `Telegram:BotToken` configurado (el mismo bot ya usado para
  captura de tickets/restauración, `specs/032`) y el bot añadido con permiso de escritura a un
  canal o chat de prueba.
- `Backup:TelegramChannelId` configurado (desde Ajustes → Copias de seguridad) al ID de ese canal.

## Validación 1 — Camino feliz (Historia 1, Acceptance Scenario 1)

1. Con ambos ajustes configurados, dispara una copia manual (`POST /api/backups/trigger` desde el
   backoffice) o espera a la copia automática diaria.
2. **Esperado**: en menos de 1 minuto, el fichero `backup_<timestamp>.sqlite` aparece como
   documento en el canal de Telegram configurado. La respuesta de "copia creada" en el backoffice
   es idéntica a la de siempre.

## Validación 2 — Fallo controlado, no afecta a la copia local (Acceptance Scenario 2)

1. Configura `Backup:TelegramChannelId` con un ID de un canal donde el bot NO tiene permiso (o
   revoca temporalmente el permiso del bot).
2. Dispara una copia manual.
3. **Esperado**: la copia se crea igual en disco (visible en la lista de backups del backoffice),
   la respuesta es la misma de siempre; en los logs del agente aparece una entrada de aviso sobre
   el fallo de subida. Restaura el permiso del bot después de esta prueba.

## Validación 3 — Sin canal configurado (Acceptance Scenario 3)

1. Deja `Backup:TelegramChannelId` vacío.
2. Dispara una copia manual.
3. **Esperado**: comportamiento idéntico a antes de esta spec — sin ningún intento de red hacia
   Telegram (confirmable revisando que no hay ninguna entrada de log nueva relacionada).

## Validación 4 — Canal no numérico (Acceptance Scenario 4)

1. Si el propio backoffice permite guardar un valor no numérico en `Backup:TelegramChannelId`
   (no debería, por `specs/028` FR-008 — si lo bloquea ahí, salta este paso), o edita la base de
   datos directamente a un valor no numérico para la prueba.
2. Dispara una copia manual.
3. **Esperado**: la copia se crea igual, con una entrada de log de advertencia sobre el canal
   inválido, sin ningún intento de subida.
