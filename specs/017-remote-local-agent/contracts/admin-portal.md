# Contrato: portal administrativo mínimo

Cubre User Story 5 (FR-019, FR-020). No forma parte del sistema de usuarios familiares (FR-004) —
es una superficie operativa separada, para el operador del servicio.

## Autenticación

`GET/POST /admin/*` protegido por una credencial administrativa única, configurada como secreto de
despliegue del Worker (FR-019) — no hay gestión de usuarios administrativos en Fase 1, ni relación
con `SessionToken` (que es por-familia, emitido por cada agente).

## Endpoints

### `GET /admin/agents`

Devuelve el estado en tiempo real del registro de conexiones (FR-020) — sin histórico:

```json
{
  "connected_count": 3,
  "agents": [
    { "instance_id": "7K4M-P9Q2", "platform": "Windows", "version": "0.1.0", "connected_at": "2026-08-25T10:00:00Z" },
    { "instance_id": "HX82-4MKP", "platform": "Linux",   "version": "0.1.0", "connected_at": "2026-08-25T10:02:11Z" },
    { "instance_id": "9PM3-K8LT", "platform": "macOS",   "version": "0.1.0", "connected_at": "2026-08-25T10:05:47Z" }
  ]
}
```

Fuente: lectura directa del estado en memoria del Durable Object (`AgentConnection` en
`data-model.md`) — no hay tabla ni almacenamiento propio que consultar (FR-007).

## Fuera de alcance de este contrato

Gestión de usuarios finales, aprobación/rechazo de agentes, histórico de conexiones pasadas,
métricas agregadas — todo explícitamente fuera de alcance de Fase 1 (ver "Out of Scope" en
`spec.md`).
