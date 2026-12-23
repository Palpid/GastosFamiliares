# Contrato: el `mcp-gateway` como "un navegador más"

Sin cambios sobre los contratos ya fijados en `specs/017-remote-local-agent/contracts/` — este
documento explica cómo el `mcp-gateway` los consume, no redefine nada.

## Secuencia por sesión MCP

1. Cliente MCP completa `initialize` contra `/<InstanceId>/mcp` (transporte streamable HTTP de
   `rmcp`, ya autenticado por `mcp-auth` con un token válido y scope `mcp:gastos_familiares`).
2. En la primera llamada de herramienta (perezoso, no en `initialize`), el `mcp-gateway`:
   a. Genera un par de claves X25519 efímero.
   b. `POST /<InstanceId>/session-init` al control plane con su clave pública — mismo cuerpo que
      ya envía `secureChannel.ts` (`contracts/agent-worker-protocol.md` de specs/017, sin cambios).
   c. Recibe la clave pública efímera del agente, deriva el secreto compartido (X25519) y una
      clave de sesión ChaCha20-Poly1305 — mismo derivado que ya hace el frontend.
3. Cada llamada de herramienta se traduce a `{logicalMethod} {apiPath}` (mismo mapeo que ya usa
   `secureChannel.ts` para cada operación de negocio — p. ej. `gastos_list_tickets` →
   `GET /api/Tickets`), el cuerpo (si aplica) se cifra con la clave de sesión, y se envía como
   `POST /<InstanceId>/api/...` con el `sessionId` — mismo `handleGatewayRequest` ya existente.
4. La respuesta cifrada se descifra con la misma clave de sesión y se devuelve como resultado de
   la herramienta MCP (JSON), o como error MCP explícito si el agente respondió con un status de
   error (FR-010).
5. La sesión ECDH se reutiliza para todas las llamadas de herramienta de la misma sesión MCP;
   se descarta cuando la sesión MCP termina o el `mcp-gateway` detecta que ya no es válida
   (p. ej. el agente se desconectó, `503` del gateway) — en ese caso, la siguiente llamada de
   herramienta reinicia desde el paso 2.

## Qué NO cambia

- El formato de la envolvente RPC (`Envelope`), `session-init`, `handleGatewayRequest` — cero
  cambios en `worker/src/server/registry.ts`.
- El aislamiento entre instancias (specs/017 FR-013) — una sesión del `mcp-gateway` establecida
  para la instancia A nunca comparte secreto ni `sessionId` con la de la instancia B.
- El agente no distingue en absoluto si quien le habla es un navegador o el `mcp-gateway` — mismo
  protocolo, mismo contrato, sin rama de código nueva en el agente para esto.
