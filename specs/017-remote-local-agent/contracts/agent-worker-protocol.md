# Contrato: protocolo WebSocket agente ↔ Worker/Durable Object

Cubre la conexión saliente persistente del agente (FR-010) y los mensajes que circulan por ella.
Todo el contenido de `payload` viaja cifrado de extremo a extremo (FR-021) — el Worker solo
manipula la envolvente, nunca el contenido.

## 1. Establecimiento de conexión

1. El agente abre un WebSocket saliente `wss://<control-plane>/agent-connect` (FR-010).
2. El Worker emite un `AuthChallenge` con un nonce aleatorio.
3. El agente responde `AuthResponse` firmando `(nonce, instance_id)` con la clave privada de su
   identidad Ed25519 (FR-002a), incluyendo también `platform`/`version` (informativos, para el
   panel administrativo — FR-020; no forman parte de la firma ni de la verificación).
4. El Worker verifica la firma contra la clave pública asociada al `instance_id` reclamado
   (primera conexión: el agente aporta la clave pública tal cual, autorregistrándose — FR-001,
   registro abierto sin aprobación). Si la verificación falla, el Worker cierra la conexión.
5. Verificación superada → el Worker registra `AgentConnection` para ese `instance_id` en el
   Durable Object (FR-009), sustituyendo cualquier conexión previa activa para el mismo id.

## 2. Relay del handshake ECDH por sesión de navegador (FR-021a)

> **Corrección respecto a la versión inicial de este contrato** (descubierta al implementar T020/T021,
> Fase 3): faltaba un identificador de sesión de navegador explícito — sin él, el agente no puede
> saber qué clave de sesión (`EncryptionHandshake`) usar para descifrar cada `rpc_request` cuando
> hay varias pestañas/sesiones de navegador concurrentes sobre la misma conexión de agente. Se
> añaden `session_id` a `rpc_request`/`rpc_response` (§3) y los mensajes `session_init`/
> `session_init_ack` de esta sección.

```json
// Navegador → agente (vía Worker, POST /<InstanceId>/session-init)
{ "type": "session_init", "session_id": "uuid", "instance_id": "7K4M-P9Q2", "browser_ephemeral_pubkey": "hex X25519" }

// Agente → navegador (vía Worker)
{ "type": "session_init_ack", "session_id": "uuid", "agent_ephemeral_pubkey": "hex X25519" }
```

Cloudflare solo retransmite estos valores públicos (no secretos); la clave de sesión AEAD se
deriva independientemente en cada extremo (ECDH + HKDF-SHA256, `research.md` R5) y nunca sale del
navegador ni del agente.

## 3. Envolvente de mensajes (tras autenticación)

```json
{
  "type": "rpc_request | rpc_response | heartbeat | error",
  "request_id": "uuid",
  "session_id": "uuid",
  "instance_id": "7K4M-P9Q2",
  "operation": "string, p.ej. 'POST /api/auth/login' (método + ruta completa, con el prefijo /api/ del contrato REST existente — ver http-api-gateway.md)",
  "payload": "bytes cifrados en base64 (AEAD, ver EncryptionHandshake de la sesión identificada por session_id)",
  "timeout_ms": 30000
}
```

- **`rpc_request`** (Worker → agente): una operación HTTP entrante traducida (ver
  `http-api-gateway.md`). `session_id` identifica qué `EncryptionHandshake` (§2) usar para
  descifrar `payload` — imprescindible porque un agente puede tener varias sesiones de navegador
  concurrentes sobre su única conexión de transporte.
- **`rpc_response`** (agente → Worker): respuesta correlacionada por `request_id`. Una respuesta
  que llega después de `timeout_ms` desde el envío del `rpc_request` MUST descartarse (FR-012).
- **`heartbeat`**: mantiene viva la conexión y permite detectar caídas antes del timeout TCP.
- **`error`**: fallo de protocolo (p. ej. `instance_id` no coincide con la identidad autenticada de
  esta conexión — FR-013, nunca debe ocurrir por diseño, pero el mensaje existe para cierre seguro
  si ocurriera).

## 4. Aislamiento (FR-013)

El Durable Object asocia cada WebSocket conectado a **un único** `instance_id`, fijado en el
handshake (paso 1–5) y nunca reasignado durante la vida de la conexión. Un `rpc_request` solo se
enruta a la conexión cuyo `instance_id` coincide exactamente — no hay mecanismo de "broadcast" ni
de reenvío entre instancias.

## 5. Reconexión (FR-018)

Si la conexión cae, el agente reintenta con backoff, objetivo ≤30s desde que la red vuelve
(SC-008). Al reconectar repite el handshake completo (pasos 1–5) — no hay reanudación de sesión de
transporte; las sesiones de aplicación (`SessionToken`, ver `data-model.md`) sobreviven porque las
valida el agente localmente, no dependen de la conexión de transporte.
