# Contrato: puerta de enlace HTTP del Worker (navegador → agente)

Define cómo el Worker traduce peticiones HTTP del frontend a mensajes RPC (ver
`agent-worker-protocol.md`) y de vuelta, preservando el contrato REST ya documentado en
`specs/006-rest-api-and-auth` (incorporado por FR-023) con el mínimo cambio posible.

## 1. Prefijo de ruta

Toda petición de negocio va prefijada por el `InstanceId`:

```text
https://gastos.example.com/<InstanceId>/api/<resto-de-la-ruta-existente>
```

El `<resto-de-la-ruta-existente>` es exactamente el contrato ya definido en `specs/006-rest-api-and-auth`
(p. ej. `/api/tickets`, `/api/members/{id}`) — no se renombra ni reestructura.

> **Corrección descubierta al validar la Fase 6 (T043)**: el método HTTP *real* de la petición
> que hace el navegador siempre es `POST`, independientemente de la semántica REST de la
> operación — la Fetch API prohíbe enviar `body` en peticiones `GET`, y el payload cifrado
> (que incluye el token de sesión, FR-024) siempre viaja en el body. El método "lógico" (el que
> el agente usa para despachar la operación, p. ej. `GET /api/tickets`) viaja aparte en la
> cabecera `X-HTTP-Method-Override`, sin cifrar (no es sensible — solo indica qué verbo REST
> representa la operación, igual que ya hace explícito el propio nombre de la ruta).

## 2. Traducción HTTP → RPC

1. El Worker resuelve `InstanceId` contra el Durable Object (FR-006). Si no hay conexión activa
   para esa instancia → `503` con un mensaje "instancia no disponible" (User Story 1, escenario 3).
2. El cuerpo de la petición (si lo hay) MUST llegar ya cifrado por el frontend (FR-021,
   `EncryptionHandshake` de `data-model.md`) — el Worker no lo descifra, solo lo envuelve en un
   `rpc_request` (`operation` = `X-HTTP-Method-Override` (o el método HTTP real si falta esa
   cabecera) + ruta, `payload` = cuerpo cifrado).
3. El Worker reenvía el `rpc_request` por el WebSocket de la conexión resuelta en el paso 1 y
   espera el `rpc_response` correlacionado por `request_id`, con el mismo `timeout_ms` de FR-012.

## 3. Traducción RPC → HTTP

1. `rpc_response` recibido antes del timeout → el Worker traduce su `payload` (aún cifrado) al
   cuerpo de la respuesta HTTP, con el código de estado que el agente indique en la envolvente.
2. Timeout sin respuesta → `504 Gateway Timeout`.
3. El navegador descifra el cuerpo de la respuesta con la clave de sesión ya establecida
   (`EncryptionHandshake`) — el Worker nunca ve el contenido en claro en ningún punto de esta
   traducción (FR-021).

## 4. Mapeo de errores heredado

`specs/006-rest-api-and-auth` (FR-006/FR-007 de esa spec) documenta el mapeo de excepciones a HTTP
del sistema .NET actual (`KeyNotFoundException`→404, `DomainException`→400,
`InvalidOperationException`→409, etc., vía `ErrorHandlerMiddleware`). El agente Rust MUST preservar
esos mismos códigos de estado para las operaciones equivalentes — el Worker es agnóstico a esta
capa, simplemente retransmite el código de estado que el agente decide.

## 5. Autenticación (FR-024)

El `SessionToken` (ver `data-model.md`) viaja dentro del payload cifrado, no como cabecera HTTP en
claro — el Worker no puede leerlo ni validarlo, ni falta que le haga: la validación ocurre
enteramente dentro del agente, en cada operación, sin excepción por endpoint (FR-024).

## 6. Ruta especial: login

```text
POST /<InstanceId>/api/auth/login
```

Es la única operación que se ejecuta **sin** `SessionToken` previo (por definición, aún no existe).
El `EncryptionHandshake` sí debe existir ya (FR-021a se establece al abrir la sesión de navegador,
antes del primer request de negocio) — las credenciales viajan cifradas, nunca en claro, incluso en
esta primera petición.
