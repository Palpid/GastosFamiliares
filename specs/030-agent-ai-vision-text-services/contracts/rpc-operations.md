# Contrato RPC: `specs/030-agent-ai-vision-text-services`

Todas requieren sesión válida.

## `GET /api/providers/vision`

**Response 200**: `ServiceCatalogEntry[]`
```json
[
  { "id": "groq", "name": "Groq (Llama 4 Scout)", "model": "meta-llama/llama-4-scout-17b-16e-instruct", "baseUrl": "https://api.groq.com/openai/v1", "kind": "Http", "command": "" },
  { "id": "glm4v", "name": "GLM-4V (ZhipuAI)", "model": "glm-4v", "baseUrl": "https://open.bigmodel.cn/api/paas/v4", "kind": "Http", "command": "" },
  { "id": "claude-code-cli", "name": "Claude Code CLI (suscripción propia, coste cero)", "model": "", "baseUrl": "", "kind": "Cli", "command": "claude" }
]
```

## `GET /api/providers/text`

**Response 200**: `ServiceCatalogEntry[]` — igual forma, 2 entradas (`groq`, `claude-code-cli`).

## `POST /api/providers/test-connection`

**Request**:
```json
{ "service": "vision", "provider": "groq", "apiKey": "sk-...", "model": null, "baseUrl": null }
```
- `service`: `"vision"` o `"text"`.
- `provider`: id del catálogo, o cualquier otro valor para un proveedor `"custom"`.
- `apiKey`: requerido salvo para proveedores `Cli`.
- `model`/`baseUrl`: opcionales si `provider` está en el catálogo (se resuelven de ahí);
  obligatorios si es `"custom"`.

**Response 200** (siempre — nunca 500 por un fallo del proveedor probado):
```json
{ "success": true, "error": null, "latencyMs": 234 }
```
```json
{ "success": false, "error": "HTTP 401: {\"error\":\"invalid api key\"}", "latencyMs": 189 }
```

**Response 400**: `service`/`provider` ausentes, o `apiKey` ausente para un proveedor HTTP, o
`model`/`baseUrl` ausentes para un proveedor `"custom"`.
