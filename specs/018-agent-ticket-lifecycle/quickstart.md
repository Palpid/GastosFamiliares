# Quickstart: validar el ciclo de vida completo de tickets a través del agente remoto

Prerrequisitos: mismo entorno que `specs/017-remote-local-agent/quickstart.md` (agente compilado,
`wrangler dev` corriendo, un miembro con contraseña conocido en la base local del agente).

## 1. Arrancar el entorno

```powershell
cd worker; npm run dev    # wrangler dev, deja corriendo en otra terminal
cd agent; cargo run       # agente compilado y conectado
```

Login remoto (igual que `specs/017` quickstart paso 1) para obtener un `SessionToken` válido antes
de cada paso siguiente.

## 2. Crear un gasto manual (US2)

Desde el portal remoto (o un script que reproduzca `secureChannel.ts`), invocar
`POST /api/tickets` con un `CreateManualExpenseRequest` (fecha, miembro, importe, al menos una
línea). **Esperado**: `200` con `TicketDetailResponse`, `processingStatus: "Completed"`,
`validationStatus: "Pending"`, `entryMethod: "Manual"`, sin `imagePath`.

## 3. Guardar una revisión completa (US1)

Sobre el ticket creado en el paso 2, invocar `PUT /api/tickets/{id}/review` con líneas y repartos
que sumen 100%/`total`. **Esperado**: `200`, y `GET /api/tickets/{id}` devuelve exactamente esas
líneas y repartos (ni más ni menos — SC-002). Repetir con repartos que NO sumen 100% y verificar
`400`.

## 4. Cambiar de estado (US3)

`PATCH /api/tickets/{id}/status` con `{ "status": "Valid" }` → `200`. Repetir con
`{ "status": "Pending" }` → `400` explícito (FR-002).

## 5. Borrar en cascada (US4)

`DELETE /api/tickets/{id}` sobre el ticket del paso 3 → cuerpo vacío. Verificar directamente en el
fichero SQLite del agente (`sqlite3 <ruta> "SELECT COUNT(*) FROM ticket_lines WHERE ticket_id = {id}"`)
que no quedan líneas ni repartos huérfanos.

## 6. Navegación y normalización (US5)

`GET /api/tickets/ids` con al menos 3 tickets → verificar que la lista permite calcular
anterior/siguiente respecto a cualquiera de ellos (cliente hace la aritmética de índice, igual que
el frontend ya existente). `POST /api/tickets/normalize` con un `specificText` nuevo y un
`genericArticleName` válido → `200` con `found: true` y la equivalencia creada; repetir la misma
llamada → misma respuesta, sin duplicar la equivalencia (`UNIQUE` en `article_equivalences`).

## 7. No regresión del canal self-hosted (FR-010, SC-004)

```powershell
dotnet test
```

Debe seguir pasando sin modificación — esta feature no toca `src/GastosFamiliares.*`.

## 8. Aislamiento cross-instance (SC-005)

Repetir los pasos 2–5 con dos agentes conectados simultáneamente (dos `InstanceId` distintos, dos
bases SQLite separadas) y confirmar que un `SessionToken` de una instancia nunca puede leer ni
modificar tickets de la otra — mismo procedimiento que `specs/017-remote-local-agent/quickstart.md`
paso 5, repetido contra estas 8 operaciones nuevas en vez de solo el listado de lectura.
