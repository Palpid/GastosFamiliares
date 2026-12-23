# Quickstart: validar el servidor MCP integrado

## Prerrequisitos

- Agente real conectado a un control plane real (local o `gastosfamiliares.example.com`),
  con al menos un `Member` con username/password conocidos.
- `mcp-gateway` corriendo (local vía `docker compose`, o desplegado junto al control plane),
  apuntando al realm de Keycloak ya existente (`auth.example.com/realms/mcp-gest`).
- Acceso a ese realm para observar/confirmar altas de usuario (o simplemente el correo que reciba
  el email de prueba usado).

## Validación 1 — MCP desactivado por defecto (US1)

1. Con un Member recién creado (`mcp_enabled: false`), visitar `/<InstanceId>/mcp`.
2. **Esperado**: respuesta que indica claramente "MCP no disponible", no un 404/500 genérico.

## Validación 2 — Activar MCP dispara el aprovisionamiento (US1, US2)

1. Desde Ajustes/Miembros, activar "MCP activado" para ese Member, indicando su email.
2. **Esperado**: si el email no existía en Keycloak, aparece como usuario nuevo (`UPDATE_PASSWORD`
   requerido) — verificable en el propio realm o por el correo de Keycloak recibido.

## Validación 3 — Vincular la cuenta (US2)

1. Iniciar sesión con ese email en Keycloak (fijando contraseña si es la primera vez).
2. Visitar `/<InstanceId>/mcp/link`, introducir las credenciales LOCALES del Member.
3. **Esperado**: "cuenta vinculada"; `member_keycloak_links` tiene una fila nueva para ese Member.

## Validación 4 — Usar herramientas MCP (US3)

1. Con un cliente MCP real (p. ej. Claude) apuntando a `/<InstanceId>/mcp`, completar el flujo de
   autorización OAuth (DCR + login de Keycloak con la cuenta ya vinculada).
2. Invocar una herramienta de lectura (`gastos_list_tickets`) → mismo resultado que el backoffice
   web para esa instancia.
3. Invocar una herramienta de escritura (`gastos_create_ticket` / gasto manual) → el ticket
   aparece en el backoffice web, igual que si se hubiera creado desde el navegador.

## Validación 5 — Aislamiento entre instancias (US3, FR-008)

1. Con dos instancias (A y B) y una sesión MCP vinculada y autorizada solo para A, intentar
   invocar herramientas contra `/<InstanceId-B>/mcp` con el mismo token.
2. **Esperado**: acceso denegado — sin vínculo Keycloak↔Member para B, el token no basta.

## Validación 6 — Revocación (FR-009, SC-005)

1. Desactivar "MCP activado" para el Member del paso 2.
2. **Esperado**: en menos de 1 minuto, su cuenta de Keycloak queda bloqueada — cualquier llamada
   de herramienta con su token empieza a fallar por autenticación, sin tocar a otros Members con
   MCP activo en la misma instancia.
3. Reactivarlo → la cuenta se desbloquea, sin tener que repetir el alta ni la vinculación.

## Validación 7 — Catálogo limitado a lo real (FR-006)

1. Listar las herramientas disponibles vía el propio cliente MCP (`tools/list`).
2. **Esperado**: `gastos_learn_bank_format` (interpretación de extractos por IA) NO aparece en el
   catálogo — el resto de las ~77 herramientas sí.
