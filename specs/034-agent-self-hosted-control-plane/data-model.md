# Data Model: Control plane autoalojado en VPS propio

No hay entidades de datos nuevas ni esquema persistido nuevo — esta spec reutiliza íntegramente el
modelo de protocolo ya documentado en `specs/017-remote-local-agent` (`Envelope`,
`worker/src/types.ts`) y el modelo de release ya documentado en `specs/033-agent-release-
distribution` (`version.json`, binarios del agente). El cambio es de **dónde** corre el proceso
que implementa ese protocolo, no de qué datos gestiona.

## Estado en memoria del proceso (equivalente al `ConnectionAttachment` de `registry.ts`)

Vive únicamente en memoria del proceso Node — se pierde al reiniciar (mismo carácter efímero que
hoy: "el estado online es efímero", Principio de diseño ya documentado en `registry.ts`). No hay
`state.storage` que sustituir por una base de datos — nunca hubo datos persistidos ahí (confirmado
en `specs/033-agent-release-distribution/research.md` §6: `SQL rows read/written: 0`).

| Campo | Tipo | Descripción |
|---|---|---|
| `authenticated` | boolean | Si el WebSocket completó el reto-respuesta (FR-002). |
| `pendingNonce` | string, opcional | Nonce del reto en curso, antes de autenticar. |
| `instanceId` | string, opcional | `InstanceId` del agente, una vez autenticado. |
| `platform` | string, opcional | Declarado por el agente en `auth_response`. |
| `version` | string, opcional | Declarado por el agente en `auth_response`. |
| `connectedAt` | string (ISO 8601), opcional | Momento de autenticación. |

Estructura de datos: un `Map<WebSocket, ConnectionAttachment>` del propio proceso — sustituye
directamente a `ws.serializeAttachment()`/`ws.deserializeAttachment()` de la Hibernation API de
Cloudflare (que ya no aplica: el proceso es persistente, no necesita serializar el estado para
sobrevivir a una hibernación que ya no existe).

## Sin cambios de protocolo de red

`Envelope` (auth_challenge, auth_response, session_init, session_init_ack, rpc_request,
rpc_response, heartbeat) permanece exactamente igual — ver `worker/src/types.ts` y
`agent/src/rpc/envelope.rs`, que deben seguir en sincronía byte-a-byte como ya documenta ese
fichero. Ningún campo nuevo, ningún campo eliminado.
