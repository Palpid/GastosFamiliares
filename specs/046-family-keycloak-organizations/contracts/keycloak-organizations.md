# Contrato: ampliación de `POST /internal/keycloak/ensure-user`

Extiende `specs/037-agent-mcp-server/contracts/keycloak-admin-bridge.md` — mismo endpoint, misma
autenticación (firma Ed25519 del agente contra `InstanceId`), sin operaciones nuevas en
`mcp-gateway`. (Nombre de fichero conservado del diseño intermedio con Organizations, ya
retirado — ver `research.md`, "Nota de primer pivote".)

## `POST /internal/keycloak/ensure-user` (forma ampliada)

**Request**: sin cambios de forma — `{ "instanceId": "...", "email": "..." }` (firmado). El
`instanceId` ya viajaba (se usaba solo para autenticar la petición); ahora también se usa como
valor del atributo `familyInstanceId` del usuario de Keycloak.

**Efecto** (FR-006/FR-007/FR-011):
1. Busca el usuario por email.
2. Si existe y su atributo `familyInstanceId` es de OTRA familia → **falla** con
   `emailBelongsToOtherFamily` (FR-006), no modifica nada.
3. Si existe y su `familyInstanceId` es de esta familia (o no tiene ninguno todavía) → lo
   reutiliza, fijando el atributo si no lo tenía (FR-007).
4. Si no existe, lo crea con `attributes: { familyInstanceId: [instanceId] }` (comportamiento de
   creación ya existente, solo con el atributo añadido).

**Response** (sin cambios de forma respecto al contrato original): `{ "created": bool, "sub":
"..." }`.

**Response de error nueva**: `409 Conflict`, `{ "error": "emailBelongsToOtherFamily" }` — el
agente MUST reflejar esto como un error explícito al usuario en el flujo de vinculación de
Keycloak (nunca como un "vinculado correctamente" silencioso).

Sin ninguna operación nueva en el agente (a diferencia del diseño intermedio con alta obligatoria
del admin, ya revertido) — el arranque, login, y creación del admin local no cambian.
