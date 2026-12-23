# UAT consolidada — Gastos Familiares v0.6.0

Checklist único de todo lo que se puede probar **como usuario real**, hoy, en
`https://gastosfamiliares.example.com/<InstanceId>`. Sustituye a `uat_0.3.0.md` (specs
017-036) sumando todo lo publicado desde entonces (specs 037-043, 046).

## Cómo usar esto

- Marca `[x]` según confirmes el resultado esperado. Los pasos **(destructivo)** modifican datos
  reales — mejor en una instancia de prueba.
- Este producto tiene **dos superficies de usuario** distintas — este documento las separa
  explícitamente en cada bloque:
  - 🌐 **Backoffice web** — lo que ves y clicas en el navegador.
  - 🤖 **Cliente MCP** — lo que ve un asistente de IA (Claude Desktop/Code, u otro cliente MCP
    compatible) conectado a tu instancia. Necesita MCP activado para tu Member (specs/037/046) y
    un cliente real — nada de esto se puede probar solo desde el navegador.
- Algunas capacidades (marcadas explícitamente) **solo existen hoy vía MCP o API directa** — no
  tienen ninguna pantalla propia en el backoffice todavía. No es un error si no encuentras un menú
  para ellas.
- Si algo falla, apunta: bloque + paso exacto, qué esperabas, qué pasó de verdad (mensaje literal
  si lo hay), y si es reproducible.

---

## 0. Antes de empezar

- [X] `https://gastosfamiliares.example.com/version.json` → muestra la versión que estás
  probando y el enlace de descarga del agente.
- [X] `https://gastosfamiliares.example.com/` (sin `InstanceId`) → landing pública con la
  descarga, no un formulario de login.
- [X] Iniciar sesión en `/<InstanceId>/login` con un usuario válido → entra al Dashboard.
- [X ] Cerrar sesión y volver a intentar entrar a cualquier pantalla protegida → redirige a login.

---

## 1. 🌐 Dashboard

- [X] El Dashboard carga con datos reales del rango de fechas por defecto (mes actual).
- [X] Cambiar el rango de fechas → los widgets se actualizan.
- [X] Un rango sin ningún dato → widgets en cero/vacíos, sin error en pantalla.
- [X] El widget de tickets pendientes de validar enlaza directamente al ticket correspondiente.

---

## 2. 🌐 Tickets — ciclo de vida completo

- [X] **Crear gasto manual**: desde Tickets, dar de alta un gasto con fecha, miembro, importe y al
  menos una línea → aparece como pendiente de validar.
- [X] **Capturar por foto**: subir una foto de un ticket real (con un proveedor de visión activo
  en Configuración) → se procesa y llega a "Completado" con comercio/fecha/líneas extraídas.
- [X] **Revisar y validar**: abrir un ticket pendiente, ajustar líneas/reparto hasta que sumen el
  100%/el total, guardar → queda "Válido".
- [X] Intentar guardar una revisión cuyo reparto NO sume el 100% → el sistema lo rechaza con un
  aviso, no lo guarda a medias. **Si pero muestra un 400 escueto.**
- [X] Cambiar el estado de un ticket ya validado de vuelta a "Pendiente" → rechazado explícitamente
  (no se puede deshacer una validación así).
- [X] Navegar entre tickets con los botones anterior/siguiente → sigue un orden consistente.
- [X] **(destructivo)** Borrar un ticket → desaparece de la lista, sin dejar líneas huérfanas.
- [ ] Al escribir el texto de una línea nueva, el sistema sugiere/normaliza contra el catálogo de
  artículos genéricos ya existente (autocompletar/equivalencias). **No lo hace**

---

## 3. 🌐 Captura y análisis por IA de tickets

**Prerrequisito**: al menos un proveedor de visión configurado en Configuración → Ajustes
generales (Groq/GLM-4V con API key, o un CLI local como Claude Code/Codex ya instalado y
autenticado en la máquina del agente).

- [X] Configuración → catálogo de proveedores de Visión y de Texto visibles, con "Probar
  conexión" funcionando para cada uno configurado.
- [ ] Subir una foto de ticket real con un proveedor HTTP (Groq) activo → extracción completa y
  correcta (comercio, fecha, líneas, importes, IVA).
- [X] Repetir con un proveedor CLI (Claude Code/Codex) activo → mismo resultado, misma calidad.
- [X] Forzar un fallo de proveedor (API key inválida, o el comando CLI no disponible) → el ticket
  termina en "Fallido" con un mensaje de error claro — nunca se queda "Procesando" para siempre.
- [ ] El catálogo de proveedores de **Texto** (interpretación de extractos bancarios por IA) solo
  permite "Probar conexión" — no hay análisis real conectado todavía; no esperes que interprete un
  CSV bancario por su cuenta.

**Codex no existe en en las ias de reconocimiento de extractos

---

## 4. 🌐 Catálogos (categorías, proveedores, locales, artículos)

- [X] Crear/editar/desactivar una categoría, un proveedor y un local desde Catálogos → cambios
  visibles al instante en las listas correspondientes.**Desactivar, no muestra visualmente nada **
- [ ] Crear un proveedor con un tipo repetido en distinta capitalización (p. ej. "Super" y
  "super") → el catálogo de tipos no duplica la entrada.
- [ ] Intentar borrar un proveedor con locales todavía vinculados → rechazado con el conteo de
  locales; borrar los locales primero → ahora sí se puede.
- [ ] Crear un artículo genérico nuevo → aparece con origen "Manual"; repetir el mismo nombre →
  rechazado (no duplica).
- [ ] Crear/editar/borrar una equivalencia manual de artículo (texto específico → artículo
  genérico) → se refleja en el listado filtrado y en el reconocimiento de líneas nuevas.

---

## 5. 🌐 Bancos, cuentas y extractos bancarios

- [ ] Crear un banco y una cuenta con uno o varios miembros asociados.
- [ ] Marcar una cuenta como cuenta familiar (`isFamilyAccount`) — usada por las aportaciones
  familiares del bloque 12.
- [ ] Subir un extracto bancario (CSV) → se parsea, muestra el nº de movimientos detectados.
- [ ] Revisar el extracto (`/bank-imports/{id}/review`) → cada movimiento clasificado, ninguno
  marcado como duplicado si es la primera vez que se sube.
- [ ] Confirmar los movimientos revisados → se crean los tickets correspondientes; el ingreso se
  reparte a quien subió el extracto, los gastos entre los miembros de la cuenta.
- [ ] Volver a subir el mismo fichero exacto → los movimientos del nuevo lote se marcan como
  duplicados de los ya importados, no se duplican los tickets.
- [ ] El saldo de la cuenta (`GET .../balance` o la vista correspondiente) es coherente con el
  saldo inicial + movimientos importados.

---

## 6. 🌐 Configuración — Miembros y unidad familiar

- [ ] Crear un miembro sin usuario/contraseña (solo perfil, sin acceso a la app).
- [ ] Crear un miembro con usuario+contraseña → iniciar sesión con esas credenciales funciona.
- [ ] Cambiar la contraseña de un miembro con usuario → la contraseña antigua deja de funcionar,
  la nueva sí.
- [ ] Intentar cambiar la contraseña de un miembro **sin** usuario → rechazado.
- [ ] **(destructivo)** Borrar un miembro → sus credenciales (si tenía) dejan de funcionar para
  iniciar sesión.
- [ ] Activar "MCP activado" para un miembro con su email → ver bloque 10 para completar la
  vinculación.

---

## 7. 🌐 Configuración — Gastos periódicos

- [ ] Crear un gasto periódico (importe, periodicidad, próxima fecha, categoría, reparto de gasto
  y de aportación) → aparece en la lista con su próxima fecha.
- [ ] Editarlo (importe, repartos) → los cambios persisten.
- [ ] **(destructivo)** Borrarlo → deja de aparecer.
- [ ] `GET /api/recurring-expenses` (o la vista de propuestas recurrentes en Informes, bloque 11) —
  distinto de esto: son propuestas *detectadas* automáticamente del historial, no los periódicos
  que tú das de alta a mano aquí.

---

## 8. 🌐 Configuración — Telegram bot

- [ ] Guardar el token del bot → queda persistido (no se muestra en claro tras recargar).
- [ ] Enviar una foto de ticket al bot desde un `telegram_id` ya registrado → el ticket se crea y
  procesa en segundo plano, visible luego en Tickets.
- [ ] Enviarla desde un `telegram_id` NO registrado → rechazo explícito, nada se crea.
- [ ] Usar los botones de acción del bot (validar/rechazar/revisar/crear proveedor) sobre un
  ticket recién capturado → cada uno hace lo esperado.
- [ ] Enviar al bot un documento que no sea una copia de seguridad (`backup_*.zip`) → rechazado con
  un mensaje de ayuda, no un fallo silencioso.

---

## 9. 🌐 Configuración — Copias de seguridad

- [ ] Ver los ajustes por defecto (retención 30 días, programación diaria) la primera vez, sin
  haber configurado nada.
- [ ] Configurar un canal de Telegram para backups → al disparar una copia, el fichero aparece
  también como documento en ese canal en menos de 1 minuto.
- [ ] "Crear copia de seguridad ahora" → aparece en la lista con tamaño > 0.
- [ ] **(destructivo)** Restaurar una copia anterior → los datos vuelven exactamente a ese punto
  (pruébalo creando algo de prueba antes, para confirmar que desaparece tras restaurar).
- [ ] Reenviar al bot un `backup_*.zip` recibido antes → queda disponible para restaurar desde
  aquí también.

---

## 10. 🤖 Vinculación de cuenta MCP (specs/037, 046)

**Prerrequisito**: un miembro con "MCP activado" (bloque 6) y su email.

- [ ] Con MCP recién activado para un miembro cuyo email no existía en Keycloak → recibe/se genera
  un alta nueva (contraseña a establecer en el primer login).
- [ ] Visitar `/<InstanceId>/mcp/link`, iniciar sesión con las credenciales de Keycloak, e
  introducir las credenciales **locales** del miembro → "cuenta vinculada".
- [ ] Intentar usar ese mismo email de Keycloak para activar MCP en **otra familia/instancia
  distinta** → rechazado explícitamente ("email ya en uso por otra familia") — un email no puede
  administrar dos familias a la vez (specs/046).
- [ ] Desactivar "MCP activado" para ese miembro → en menos de 1 minuto, su cuenta de Keycloak
  queda bloqueada; cualquier cliente MCP con su token empieza a fallar.
- [ ] Reactivarlo → se desbloquea sin tener que repetir el alta ni la vinculación.

---

## 11. 🤖 Herramientas MCP (tools) — solo vía cliente MCP

**Prerrequisito**: cliente MCP real conectado a `/<InstanceId>/mcp` con la cuenta ya vinculada
(bloque 10).

- [ ] El cliente completa el flujo de autorización (OAuth/login de Keycloak) sin pasos manuales
  raros.
- [ ] `tools/list` (o la vista de herramientas del cliente) muestra el catálogo completo — pide al
  LLM "haz un cierre de mes" o similar y observa que invoca las tools correctas por su cuenta
  (`gastos_list_tickets`, `gastos_get_report`, etc.).
- [ ] Pide una acción de escritura real (p. ej. "dame de alta un gasto de 20€ de hoy en
  Alimentación") → el ticket aparece también en el backoffice web, igual que si lo hubieras creado
  tú a mano.
- [ ] `gastos_learn_bank_format` **no** debe aparecer en el catálogo — es la única tool del backend
  .NET original que nunca se portó (sin consumidor real en el agente).
- [ ] Con dos instancias distintas y una sesión MCP vinculada solo a una de ellas: confirma que no
  hay forma de que ese mismo token opere sobre la otra instancia.
- [ ] **Capacidades que solo existen vía estas tools hoy** (sin pantalla propia en el backoffice
  web todavía) — pruébalas pidiéndoselo al LLM:
  - Conciliación bancaria explícita: vincular un movimiento a un ticket/gasto periódico existente,
    ver sugerencias automáticas, deshacer una conciliación (specs/038).
  - Tarjetas de crédito (saldo pendiente, liquidaciones parciales), transferencias internas,
    conciliación N:M con varios tickets/movimientos a la vez, vista de calidad de conciliación
    (specs/039).
  - Registrar/confirmar una aportación familiar, atribuir una línea de ticket a un miembro
    concreto, informe de "Aportación vs Gasto atribuido" (specs/040 — el `reportType`
    `FamilyContributions` no tiene tarjeta en la pantalla de Informes web).

---

## 12. 🌐 Informes — filtro común y catálogo completo (specs/026, 041)

- [ ] Abrir cualquier informe → la barra de filtros (periodo, tipo de movimiento, pagador,
  receptor, beneficiario, categoría, artículo, establecimiento, cuenta, origen, estado de
  validación) es visible sin abrir ningún menú extra.
- [ ] Aplicar un filtro de miembro + rango de fechas → el resultado se acota y el filtro sigue
  visible.
- [ ] "Restablecer" → todos los filtros vuelven a su valor por defecto (mes actual).
- [ ] Cambiar de un informe a otro → los filtros aplicables se mantienen; los que no aplican al
  nuevo informe se descartan sin error.
- [ ] Una combinación de filtros sin datos → mensaje explícito de "sin datos", nunca una tabla en
  blanco sin explicación.
- [ ] Pulsar sobre un total agregado → lleva al detalle de movimientos que lo componen.
- [ ] Recorre el catálogo completo desde la pantalla de Informes: Ingresos/Gastos/Ahorro,
  Evolución Temporal, Top Productos, Top Categorías, Consumo por Artículo, Evolución por
  Categoría, Comparación de Precio, Informe de Proveedor, Recurrentes, Evolución de precio, Gasto
  vs precio, IPC personal, Comparación entre establecimientos — cada tarjeta abre y carga datos.
- [ ] Exportar cualquier informe a CSV → fichero descargado con cabecera y filas coherentes con lo
  que se ve en pantalla.

---

## 13. 🌐 Recurrentes, evolución de precios e IPC personal (specs/041, 042)

- [ ] **Recurrentes**: con el mismo gasto (importe/proveedor) apareciendo el mismo día del mes 3
  meses seguidos → aparece como propuesta detectada (no confirmada, solo sugerida).
  - Un 4º mes con importe distinto → se marca como "cambio de precio".
  - Un mes sin la aparición esperada → se marca como "falta la aparición esperada".
- [ ] **Evolución de precio**: con varias compras del mismo artículo genérico en fechas distintas
  → gráfico de precio por unidad normalizada (no el importe de línea en bruto), con mín/media/máx.
- [ ] **Gasto vs precio**: comparando dos periodos del mismo artículo/categoría → separa cuánto del
  cambio de gasto es por precio y cuánto por cantidad comprada.
- [ ] **IPC personal**: configurar un periodo base con varias compras → el índice del mes siguiente
  se calcula sobre esa cesta; si sustituyes un artículo de la cesta por otro similar, el sistema lo
  detecta como sustitución sin dar un salto artificial de precio.
- [ ] Consultar el IPC **sin** haber configurado nunca un periodo base → error explícito, nunca un
  cálculo silencioso con un periodo por defecto.
- [ ] **Comparación entre establecimientos**: el mismo artículo comprado en presentaciones de
  distinto tamaño en 2 sitios distintos → el precio mostrado ya está normalizado (por litro/kg),
  comparable de verdad entre ambos.

---

## 14. 🌐🤖 Prompts MCP estándar (specs/043)

Checklist detallado y completo en **`Docs/uats/uat_spec043_mcp_prompts.md`** — resumen aquí:

- [ ] 🌐 Configuración → pestaña "Prompts MCP": catálogo completo, crear/editar/visibilidad/
  restaurar a fábrica.
- [ ] 🌐 Instalación nueva → ya trae 2 prompts de fábrica públicos ("Cierre de mes", "Evaluación de
  gastos del periodo") sin ninguna acción manual.
- [ ] 🤖 Cliente MCP: `prompts/list` muestra solo los públicos; invocar uno sustituye sus
  `{{argumentos}}` literalmente, sin que el sistema invente cifras por su cuenta.
- [ ] 🤖 Cambiar la visibilidad de un prompt en el backoffice se refleja en la siguiente consulta
  del cliente MCP, sin reiniciar nada.

---

## 15. Regresión general

- [ ] El resto de pantallas del backoffice (Dashboard, Tickets, Catálogos, Bancos, Informes,
  Configuración) siguen funcionando exactamente igual tras toda esta ronda.
- [ ] `cargo test` (`agent/`, `mcp-gateway/`) y `dotnet test` siguen en verde.
- [ ] `npm run build`/`npm run lint` en `frontend/` sin errores.
- [ ] `docker ps` en el VPS muestra `gastos-control-plane`/`gastos-mcp-gateway` arriba y estables
  (sin reinicios en bucle).

---

## Fuera de alcance de esta ronda (no implementado todavía)

- **specs/044** (estadísticas colectivas) y **specs/045** (telemetría GF-20) — solo reservadas en
  el roadmap, sin código ni UI.
- Interpretación por IA del **formato** de un extracto bancario (el catálogo de proveedores de
  Texto solo permite "Probar conexión" hoy, bloque 3).
- Ninguna pantalla propia en el backoffice web para conciliación bancaria (específica/avanzada,
  specs/038/039) ni para aportaciones familiares (specs/040) — solo accesibles hoy vía tools MCP
  (bloque 11) o API directa.

## Notas para reportar un error encontrado

1. **Bloque y paso exacto** de este documento.
2. **Qué esperabas** que pasara.
3. **Qué pasó de verdad** — mensaje de error literal, captura, o comportamiento observado.
4. **¿Reproducible?** — ¿siempre, o solo a veces / con datos concretos?
