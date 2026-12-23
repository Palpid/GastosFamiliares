# UAT — Prompts MCP estándar (specs/043-mcp-standard-prompts, v0.6.0)

Checklist de validación manual, como usuario real, del módulo publicado en `v0.6.0`: catálogo de
prompts MCP gestionado desde Configuración y expuesto vía el primitivo estándar `prompts` del
protocolo MCP (`prompts/list`/`prompts/get`), separado de las 105 tools `gastos_*` ya existentes.

## Cómo usar esto

- Marca `[x]` según vayas confirmando el resultado esperado contra la instancia real
  (`https://gastosfamiliares.example.com/<InstanceId>`) o una instalación local.
- Los pasos marcados **(destructivo)** modifican datos reales del catálogo de prompts — mejor
  contra una instancia de prueba, o aceptando deshacer el cambio a mano después.
- Los bloques 1-3 se prueban desde el propio backoffice (navegador). Los bloques 4-6 necesitan un
  **cliente MCP real** conectado a la instancia (Claude Desktop/Code, u otro cliente compatible con
  el protocolo MCP) con el MCP activado para tu Member (specs/046) — sin eso no hay forma de
  observar `prompts/list`/`prompts/get` de verdad, ninguna de las páginas del backoffice lo simula.
- Si algo de este checklist falla, apunta: paso exacto, qué esperabas, qué pasó de verdad
  (mensaje de error literal si lo hay), y si es reproducible. Eso es lo que hace falta para
  arreglarlo — un "no funciona" sin esos tres datos no es accionable.

---

## 1. Configuración → pestaña "Prompts MCP" (backoffice)

**Prerrequisito**: sesión iniciada como un miembro con acceso a Configuración.

- [ ] Entrar a Configuración → aparece la pestaña **"Prompts MCP"** junto al resto (Miembros,
  Gastos periódicos, Telegram bot, Ajustes generales, Copias de seguridad).
- [ ] Al abrir la pestaña, la tabla carga sin error — columnas Nombre, Descripción, Origen
  (De fábrica/Personalizado), Visibilidad (Público/Privado).
- [ ] La tabla no está vacía en una instalación ya usada — al menos aparecen los 2 prompts de
  fábrica (ver bloque 3).

---

## 2. Gestión del catálogo (crear, editar, visibilidad, restaurar) — US2

### Crear

- [ ] Pulsar "Nuevo prompt" → se abre el panel con campos Nombre, Descripción, Contenido,
  Argumentos (vacío).
- [ ] Rellenar nombre único + contenido, sin argumentos → Guardar → `200`, aparece en la tabla como
  "Personalizado", visibilidad "Privado" por defecto.
- [ ] Crear un segundo prompt reutilizando el mismo nombre exacto del anterior → el sistema lo
  rechaza con un mensaje explícito (FR-007) — nunca lo crea duplicado ni lo sobrescribe en
  silencio.
- [ ] Crear un prompt con un argumento (nombre `mes`, sin marcarlo obligatorio) y contenido que
  referencia `{{mes}}` → se guarda tal cual, el `{{mes}}` queda literal en el texto (no se resuelve
  aquí, solo al invocarlo por MCP).

### Editar

- [ ] Abrir un prompt existente (de fábrica o personalizado) → los campos cargan con su contenido
  actual.
- [ ] Cambiar la descripción y el contenido → Guardar → los cambios persisten al reabrir el panel.
- [ ] Intentar renombrarlo al nombre de otro prompt ya existente → rechazado con el mismo mensaje
  de nombre duplicado; renombrarlo a su propio nombre actual (sin cambiarlo) → permitido, no se
  confunde consigo mismo.
- [ ] Añadir/quitar filas de argumentos con el botón `+`/`✕` → el formulario refleja el cambio
  antes de guardar.

### Visibilidad

- [ ] Pulsar el chip de visibilidad ("Público"/"Privado") de una fila directamente desde la tabla
  (sin abrir el panel) → cambia de estado al instante, sin recargar la página.
- [ ] Volver a pulsarlo → vuelve al estado anterior.

### Restaurar (solo prompts de fábrica editados)

- [ ] Abrir un prompt de **fábrica sin editar** → el botón "Restaurar a fábrica" NO aparece (nada
  que restaurar).
- [ ] Editar el contenido de un prompt de fábrica → reabrirlo → el botón "Restaurar a fábrica" SÍ
  aparece ahora.
- [ ] Pulsarlo (confirma el diálogo) → el contenido vuelve exactamente al original de fábrica, no
  al último guardado si hubo varias ediciones intermedias.
- [ ] Abrir un prompt **personalizado** (creado por ti, no de fábrica) → el botón "Restaurar a
  fábrica" NUNCA aparece, ni siquiera tras editarlo (Edge Case: no existe ningún original al que
  volver).

### **(destructivo)** Casos límite de datos

- [ ] Dejar el nombre vacío al guardar → rechazado, nunca se crea un prompt sin nombre.
- [ ] Contenido vacío → confirmar qué hace el sistema (¿lo permite, o lo rechaza?) — anotar el
  comportamiento real si no coincide con lo esperado.

---

## 3. Seed de fábrica — US3

**Prerrequisito**: una instalación **nueva** del agente (base de datos vacía) o revisar una ya
existente que nunca se haya tocado.

- [ ] En el primer arranque, sin ninguna acción manual, el catálogo ya trae 2 prompts: **"Cierre de
  mes"** y **"Evaluación de gastos del periodo"**.
- [ ] Ambos aparecen marcados como **"De fábrica"** y **"Público"** desde el arranque, sin que
  nadie los haya activado a mano.
- [ ] "Cierre de mes" declara un argumento opcional (`mes`) y su contenido guía a revisar tickets
  pendientes y consultar el informe de Ingresos/Gastos/Ahorro.
- [ ] "Evaluación de gastos del periodo" declara un argumento opcional (`periodo`) y su contenido
  guía a comparar gasto por categoría/artículo y detectar variaciones de precio.
- [ ] Reiniciar el agente (misma base de datos) → siguen siendo exactamente 2, nada duplicado.

---

## 4. Consumo desde un cliente MCP real — US1

**Prerrequisito**: MCP activado para tu Member (Configuración de miembros, specs/046), y un
cliente MCP real conectado a `https://gastosfamiliares.example.com/<InstanceId>/mcp` con tu
token de Keycloak.

- [ ] El cliente MCP ve que el servidor anuncia soporte de **prompts** además de tools (algunos
  clientes lo muestran en su UI como una lista de "prompts" o "plantillas" separada del catálogo de
  herramientas).
- [ ] Pedir la lista de prompts (`prompts/list`, o el equivalente en la UI del cliente) → aparecen
  al menos "Cierre de mes" y "Evaluación de gastos del periodo" (y cualquier otro que hayas marcado
  público en el bloque 2), cada uno con su descripción.
- [ ] Un prompt marcado **privado** en el backoffice → **no aparece** en esta lista.
- [ ] Invocar "Cierre de mes" desde el cliente → el LLM recibe el texto configurado, coherente,
  que lo guía a revisar tickets pendientes y consultar el informe correspondiente — nunca un texto
  vacío ni un error.
- [ ] Si el cliente permite pasar el argumento `mes` (p. ej. `"agosto"`) al invocarlo → el texto
  recibido sustituye `{{mes}}` por `agosto` literalmente, sin ninguna cifra ni dato adicional
  inventado por el sistema (FR-012 — el sistema nunca calcula datos del periodo por su cuenta).
- [ ] Invocarlo **sin** pasar el argumento → el texto recibido deja `{{mes}}` tal cual, sin
  vaciarlo ni inventar un valor.
- [ ] Invocar el prompt personalizado creado en el bloque 2 (una vez marcado público) → mismo
  comportamiento que uno de fábrica, sin ningún tratamiento especial.

---

## 5. Efecto inmediato de la visibilidad — US2 (FR-005)

- [ ] Con el cliente MCP ya conectado y con la lista de prompts ya consultada una vez: desde el
  backoffice, marcar como **privado** un prompt que antes era público → volver a pedir la lista
  desde el cliente (sin reconectar ni reiniciar nada) → el prompt ya NO aparece.
- [ ] Volver a marcarlo **público** → pedir la lista otra vez → reaparece, de nuevo sin reiniciar
  nada (SC-002).
- [ ] Edge Case: si el cliente ya tenía una conversación en curso usando ese prompt (ya invocado
  antes de marcarlo privado), esa conversación ya iniciada no debería verse afectada — solo las
  consultas *nuevas* de la lista dejan de mostrarlo.

---

## 6. Casos límite y aislamiento

- [ ] Instancia sin ningún prompt público (marca todos como privados temporalmente) →
  `prompts/list` desde el cliente devuelve una lista **vacía**, nunca un error (Edge Case).
- [ ] Con el MCP de la familia **desactivado por completo** (specs/046) → el cliente ni siquiera
  llega a conectar — ningún prompt, público o no, se expone (mismo criterio que las tools).
- [ ] **Aislamiento entre instancias**: si tienes acceso a dos instancias/familias distintas,
  confirma que los prompts creados/editados en una nunca aparecen ni son modificables desde la
  otra (FR-008).
- [ ] Intentar invocar por nombre un prompt que no existe, o uno que existe pero es privado → el
  cliente recibe el mismo tipo de "no encontrado" en ambos casos — nunca una forma de distinguir
  "existe pero es privado" de "no existe" desde fuera (Edge Case, spec.md).

---

## 7. Regresión — nada más se ha roto

- [ ] El catálogo de tools `gastos_*` sigue teniendo el mismo número de herramientas de siempre
  (105) — esta spec no añade ninguna tool nueva, solo el primitivo `prompts`.
- [ ] El resto de pestañas de Configuración (Miembros, Gastos periódicos, Telegram, Ajustes,
  Backups) siguen funcionando exactamente igual que antes de esta spec.
- [ ] `cargo test`/`npm run build` siguen en verde (validación de desarrollo, no de usuario final —
  referencia si hace falta reabrir un issue).

---

## Notas para reportar un error encontrado

Si algo de lo anterior no se comporta como está descrito, apunta aquí (o en el issue/mensaje
correspondiente):

1. **Bloque y paso exacto** de este documento.
2. **Qué esperabas** que pasara (según la descripción del paso).
3. **Qué pasó de verdad** — mensaje de error literal, captura, o comportamiento observado.
4. **¿Reproducible?** — ¿pasa siempre, o solo a veces / con datos concretos?
