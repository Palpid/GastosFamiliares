# Contrato: protocolo agente↔control plane y navegador↔control plane (sin cambios)

Esta spec **no introduce ni modifica** ningún contrato de protocolo. Los contratos ya
documentados en `specs/017-remote-local-agent/contracts/` siguen vigentes literalmente:

- `agent-worker-protocol.md` — conexión WebSocket, autenticación por reto-respuesta (FR-002a),
  formato del `Envelope`.
- `http-api-gateway.md` — traducción de peticiones HTTP del navegador a `rpc_request`/
  `rpc_response` hacia el agente correcto.

**Lo único que cambia es la URL a la que el agente y el navegador se conectan** — de
`wss://gastosfamiliares.example.com/agent-connect` servido por un Worker de Cloudflare, a la
misma URL servida por el control plane autoalojado (vía Cloudflare Tunnel — mismo dominio,
mismo `InstanceId`, mismas rutas). Ningún cliente existente (agente Rust, frontend) necesita
cambiar su lógica de protocolo — el agente solo necesita apuntar a la URL correcta (que no cambia,
es la misma), y el frontend no cambia en absoluto.

## Verificación de equivalencia

Antes de dar por buena la migración, `quickstart.md` exige comprobar que las mismas secuencias de
mensajes documentadas en `agent-worker-protocol.md` (challenge → auth_response → conexión
autenticada; `session_init` → `session_init_ack`; `rpc_request` → `rpc_response`) producen
resultados idénticos contra el nuevo control plane que contra el Worker de Cloudflare — sin
diferencias de comportamiento observables desde el agente o el navegador.
