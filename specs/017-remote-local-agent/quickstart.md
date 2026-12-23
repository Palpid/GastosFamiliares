# Quickstart: validar el flujo end-to-end

Guía de validación manual/local de que la arquitectura funciona — no es una suite de tests ni
contiene código de implementación (eso pertenece a `tasks.md` y a la fase de implementación).

## Prerrequisitos

- Toolchain Rust estable instalado (para compilar el agente en local durante el desarrollo — el
  binario final distribuido no requiere que el cliente tenga Rust instalado, ver FR-015).
- `wrangler` (CLI de Cloudflare) para levantar el Worker/Durable Object en modo desarrollo local.
- Node.js solo para las herramientas de desarrollo del Worker (`wrangler`, `vitest`) — no es una
  dependencia del binario del agente ni del despliegue final del control plane.

## 1. Levantar el control plane en local

```powershell
cd worker
wrangler dev
```

Expone el Worker + Durable Object en `http://localhost:8787`, incluyendo el registro de conexiones
en memoria (sin base de datos central, FR-007).

## 2. Compilar y arrancar el agente apuntando al control plane local

```powershell
cd agent
cargo run -- --control-plane ws://localhost:8787/agent-connect
```

**Resultado esperado**:
- El agente genera (primer arranque) o recupera (arranques siguientes) su identidad criptográfica
  (FR-002) y muestra su `InstanceId` por consola.
- El agente completa el handshake de autenticación (FR-002a) y queda listado como conectado.

## 3. Verificar el registro de conexiones

```powershell
curl -H "Authorization: Bearer <admin-secret-local>" http://localhost:8787/admin/agents
```

**Resultado esperado**: la respuesta incluye el `InstanceId` mostrado por el agente en el paso 2,
con `platform` y `version` correctos (contrato: `contracts/admin-portal.md`).

## 4. Acceder desde el navegador

1. Abrir `http://localhost:8787/<InstanceId>/login` en el navegador.
2. Introducir un usuario local válido (sembrado por `specs/016-seed-data-bootstrap` en el propio
   agente, p. ej. el usuario `admin`).

**Resultado esperado**:
- El navegador y el agente completan el intercambio de claves ECDH (FR-021a) antes de enviar las
  credenciales.
- La validación de credenciales ocurre en el agente (FR-004), no en el Worker.
- Tras un login correcto, el agente emite un `SessionToken` (`data-model.md`) y el navegador accede
  al dashboard.

## 5. Verificar aislamiento entre instancias (FR-013)

1. Levantar un segundo agente con una identidad distinta (segundo `InstanceId`).
2. Iniciar sesión en la instancia A; con esa sesión activa, intentar acceder a una URL con el
   `InstanceId` de la instancia B.

**Resultado esperado**: la sesión de A MUST NOT dar acceso a los datos de B — el `SessionToken` de
A es inválido/irrelevante en el contexto cifrado de B (ver `data-model.md`, `EncryptionHandshake`
es por sesión de navegador, no compartido entre instancias).

## 6. Verificar reconexión (FR-018, SC-008)

1. Con el agente conectado, detener el proceso `wrangler dev` (simula caída del control plane) o
   cortar la red local del agente durante unos segundos.
2. Restaurar la conectividad.

**Resultado esperado**: el agente reaparece en `GET /admin/agents` en 30 segundos o menos desde que
la conectividad se restablece, sin intervención manual.

## 7. Verificar cifrado de extremo a extremo (FR-021)

Con herramientas de desarrollo del navegador o un proxy de inspección de tráfico (p. ej. mitmproxy)
apuntando al tráfico entre el navegador y `wrangler dev`: confirmar que el cuerpo de las peticiones
de negocio (incluido el login del paso 4) nunca aparece en claro — solo bytes cifrados en el
`payload` de la envolvente RPC (`contracts/agent-worker-protocol.md`).

## Referencias

- Contratos completos: `contracts/agent-worker-protocol.md`, `contracts/http-api-gateway.md`,
  `contracts/admin-portal.md`.
- Modelo de datos: `data-model.md`.
- Decisiones técnicas y su razonamiento: `research.md`.
