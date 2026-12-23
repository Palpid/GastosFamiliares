# Research: Control plane autoalojado en VPS propio

## 1. Lenguaje/runtime del nuevo control plane

**Decision**: Node.js + TypeScript, reutilizando casi literalmente el código ya existente en
`worker/src/types.ts` (el `Envelope` del protocolo) y `worker/src/crypto.ts` (`verifyChallenge`,
sobre Web Crypto API — disponible en Node vía `node:crypto`'s `webcrypto`, sin cambios). La lógica
de `worker/src/registry.ts` (autenticación por reto-respuesta, relay ECDH, gateway HTTP↔RPC) se
porta a un servidor `ws` normal en vez de un Durable Object — sustituyendo `state.storage`/
`serializeAttachment` (mecanismos específicos de la Hibernation API de Cloudflare) por un `Map`
en memoria del propio proceso Node, que ahora es persistente (no serverless), así que no necesita
"hibernar" nada.

**Rationale**: `worker/src/*.ts` ya implementa correctamente el contrato completo (~450 líneas,
recién validado en producción en specs/033) — reescribirlo en otro lenguaje sería repetir todo el
trabajo de specs/017 (verificación de firmas, envelope RPC, gateway HTTP) arriesgando introducir
bugs nuevos de protocolo, en contra del Principio VII de la constitución ("cambio mínimo
necesario; extender contratos, no romperlos"). El único código realmente específico de Cloudflare
(Durable Object, Hibernation API, `env.ASSETS`) es una fracción pequeña y bien delimitada.

**Alternatives considered**:
- *Reescribir en Rust* (para unificar lenguaje con el agente): rechazado — el agente y el control
  plane son procesos independientes que ya se comunican por un protocolo de red bien definido; no
  hay beneficio real de compartir lenguaje, y el coste de reimplementar crypto/RPC/gateway desde
  cero en un codebase nuevo es alto para cero beneficio funcional.
- *Otro runtime JS (Bun, Deno)*: descartado por ahora — Node es el runtime ya usado y probado en
  este proyecto (`worker/` ya es un proyecto Node/TS, mismo `npm`/`tsc`/`eslint`/`prettier` que el
  resto), no hay motivo para introducir un runtime nuevo solo por esta feature.

## 2. Servidor HTTP/WebSocket

**Decision**: `ws` (librería WebSocket estándar y madura de Node) sobre el módulo `http` nativo de
Node — sin framework HTTP adicional (Express/Hono/Fastify). El enrutamiento manual ya existente en
`worker/src/index.ts` (`if (url.pathname === ...)`) es igual de simple de portar tal cual sobre
`http.IncomingMessage`/`ServerResponse` que de reescribir con un framework nuevo.

**Rationale**: El propio `index.ts` actual ya demuestra que el enrutamiento de este control plane
es deliberadamente pequeño (4-5 rutas) — añadir un framework HTTP completo sería una dependencia
nueva sin necesidad real, en contra de la sección "Dependencias" de la constitución ("introducir
una dependencia externa significativa nueva requiere justificación cuando la funcionalidad pueda
implementarse razonablemente con el stack ya presente").

## 3. Servir el frontend estático

**Decision**: el mismo build `npm run build:worker` de `frontend/` (specs/033, ya genera
`worker/public/`) se copia dentro de la imagen Docker en tiempo de build; el control plane sirve
esos ficheros con una función mínima de servir-archivo-estático (lectura de `fs` + `Content-Type`
por extensión + fallback a `index.html` para las rutas de SPA, replicando
`not_found_handling = "single-page-application"` de `wrangler.toml`).

**Rationale**: Cero cambios en el pipeline de build del frontend ya construido en specs/033 — solo
cambia el sitio final donde acaban esos ficheros (dentro de la imagen Docker en vez de subidos a
Cloudflare). `version.json`/`downloads/` (specs/033) se generan igual, solo que el paso de
"colocarlos en el sitio que los sirve" pasa a ser parte del build de la imagen Docker en vez de
`wrangler deploy`.

## 4. Empaquetado Docker

**Decision**: `Dockerfile` multi-stage — stage 1 (`node:22-alpine`) instala dependencias y
compila TypeScript a JS; stage 2 (`node:22-alpine`, runtime) copia solo el JS compilado, los
`node_modules` de producción, y `worker/public/` (frontend ya construido). Imagen final mínima,
sin herramientas de build.

**Rationale**: patrón estándar de la industria para Node en Docker — imagen final pequeña, sin
superficie de ataque innecesaria (compiladores, `devDependencies`).

## 5. Cómo llega la nueva versión al VPS (CI/CD)

**Decision**: extender el mecanismo de "una sola acción = publicar" ya validado en specs/033
(`git tag vX.Y.Z`) con un runner **self-hosted de GitHub Actions instalado en el propio VPS** —
el job de release, en vez de desplegar a Cloudflare, corre físicamente en el VPS (`runs-on:
self-hosted`) y ejecuta `docker compose build && docker compose up -d` directamente ahí, con el
código ya compilado/traído por el propio checkout del workflow.

**Rationale**: evita la necesidad de gestionar una clave SSH privada como secret de GitHub (una
credencial más que rotar, más superficie de exposición) — el runner self-hosted ya corre con los
permisos que el usuario le dé en su propia máquina, sin necesitar exponer SSH ni una clave en
GitHub. GitHub Actions soporta runners self-hosted de forma nativa (`runs-on: [self-hosted,
linux]`), instalación de un solo servicio en el VPS. Coherente con FR-010 (una sola acción)/FR-011
(sustitución limpia, sin dos versiones compitiendo — `docker compose up -d` con la misma
`container_name` sustituye el contenedor anterior de forma atómica).

**Alternatives considered**:
- *Deploy por SSH desde un runner de GitHub-hosted* (como specs/033 hizo con `wrangler deploy`):
  viable, pero exige guardar una clave SSH privada como secret de GitHub y mantener el puerto SSH
  del VPS accesible desde los runners de GitHub (rango de IPs público) — más superficie de
  exposición que un runner self-hosted que solo hace conexiones salientes.
- *Watchtower* (contenedor que vigila un registro de imágenes y auto-actualiza): más "mágico" y
  menos explícito sobre cuándo ocurre el despliegue — peor encaje con FR-010 ("una sola acción
  explícita del responsable del proyecto", no un poll automático con demora variable).
- *Registro de imágenes intermedio (GHCR)*: no hace falta con el runner self-hosted — la imagen se
  construye directamente en el VPS a partir del código ya versionado en git, sin publicar la
  imagen a ningún registro externo.

## 6. Reinicio automático y logs (FR-008/FR-009)

**Decision**: `docker-compose.yml` con `restart: unless-stopped` en los dos servicios (control
plane y `cloudflared`) — Docker los reinicia solo ante un fallo del proceso o un reinicio del
propio Docker daemon al arrancar el VPS (con el propio Docker configurado para arrancar con el
sistema, configuración estándar de cualquier instalación de Docker). Logs vía
`docker compose logs`/`docker logs <container>`, con el driver de logging por defecto de Docker
(`json-file`) acotado con `max-size`/`max-file` en el propio `docker-compose.yml` para no
acumular disco indefinidamente (edge case de `spec.md`).

**Rationale**: es el mecanismo nativo y ya estándar de Docker para exactamente este caso de uso —
sin necesitar herramientas de orquestación adicionales (systemd units custom, supervisord) que
añadirían complejidad sin beneficio real a esta escala (un solo VPS, dos contenedores).

## 7. Exposición pública sin puertos abiertos

**Decision (revisada tras inspeccionar la cuenta real de Cloudflare)**: el VPS
(`vps.example.com`) ya tenía un `cloudflared` corriendo **nativo, fuera de Docker** — el túnel
"Pixel" en Cloudflare Zero Trust, gestionando ya ~11 rutas de otros servicios del mismo host, cada
una apuntando a `http://localhost:<puerto>`. Se añadió una "Published application route" más ahí
mismo (`gastosfamiliares.example.com → http://localhost:8787`) desde el dashboard, en vez de
levantar un SEGUNDO `cloudflared` dentro de Docker. El contenedor `control-plane` publica su
puerto solo a `127.0.0.1` del host (`ports: ['127.0.0.1:8787:8787']`) — alcanzable por el
`cloudflared` nativo, nunca expuesto a la red pública directamente.

**Rationale**: evita un contenedor `cloudflared` redundante gestionando un túnel separado cuando
ya existe uno funcionando para el mismo host — coherente con el Principio VII (extender lo
existente, no duplicar). También elimina la necesidad de un secret `CLOUDFLARE_TUNNEL_TOKEN`
nuevo: el túnel nativo ya está autenticado y no lo toca este despliegue.

**Nota sobre el custom domain de Cloudflare Workers**: al intentar guardar la ruta, Cloudflare
devolvió `"A DNS record managed by Workers already exists on that host"` — el Worker
`gastos-worker` (specs/033) tenía `gastosfamiliares.example.com` reservado como custom domain
en `wrangler.toml`. Se quitó ese binding desde el dashboard del Worker (Domains → Remove) antes de
poder crear la ruta del túnel — decisión explícita del usuario de cortar el dominio real de
Cloudflare al VPS directamente, sin fase de subdominio de pruebas intermedio. Cloudflare avisa de
hasta 24h para la propagación del cambio de DNS.

**Alternative descartada**: mantener `docker-compose.yml` con su propio servicio `cloudflared`
(diseño original de esta sección) — habría exigido crear un túnel nuevo dedicado solo para este
despliegue, cuando ya existía infraestructura equivalente lista para reutilizar en el mismo VPS.

## 8. Nota de gobernanza (constitution)

La excepción del Principio V documentada en la constitución (2026-08-25) está redactada
específicamente para "Cloudflare Worker + Durable Object como relay de conectividad". Esta spec
sustituye esa pieza concreta por infraestructura propia del usuario — en cierto sentido, **acerca
la arquitectura de destino de vuelta al espíritu original del Principio V** ("un solo proceso,
sin dependencias externas de runtime obligatorias de terceros") en vez de alejarse más de él. No
se considera necesaria una excepción nueva; sí sería razonable, como tarea de documentación
separada y no bloqueante, actualizar el Sync Impact Report de la constitución para reflejar este
cambio de la arquitectura de destino en una futura enmienda — fuera del alcance de esta spec.

## 9. Bug real descubierto validando el port: ping-pong infinito de heartbeat — causa raíz probable del incidente que motivó esta spec

**Hallazgo**: validando el port en local con el agente real conectado, el log mostró cientos de
miles de mensajes `heartbeat` en segundos. Causa: `agent/src/main.rs` respondía con OTRO
`Heartbeat` a cualquier `Heartbeat` entrante (propio o ajeno), y el control plane —
`worker/src/registry.ts` (Cloudflare, ya en producción) igual que este port nuevo — ecoaba
cualquier `Heartbeat` recibido. Combinados: bucle infinito, tan rápido como lo permita la red.

**Conexión con specs/033**: este es, con evidencia real (no hipótesis), la causa más probable de
los 4.36M de peticiones/día contra la Durable Object que agotaron la cuota gratuita de Cloudflare
y motivaron esta spec 034 entera (ver `specs/033-agent-release-distribution/research.md` para el
incidente original, donde no se pudo confirmar la causa exacta por falta de acceso a analíticas en
bruto). El bug ya existía en el código desplegado en producción antes de empezar esta migración —
no es específico del port a Node.

**Fix**: el heartbeat pasa a ser silencioso, de un solo sentido (agente→control plane, sin
respuesta) en los 3 sitios: `agent/src/main.rs`, `worker/src/registry.ts` y
`worker/src/server/registry.ts`. Su propósito real (detectar una conexión a medio cerrar antes de
un timeout TCP) no requiere respuesta — basta con que el envío/la lectura fallen cuando la conexión
esté realmente rota.

**Decisión de despliegue**: el fix de `worker/src/registry.ts` (Cloudflare) se despliega de forma
independiente y cuanto antes a producción (vía el pipeline ya existente de specs/033, sin esperar
a que el VPS esté listo) — el incidente de cuota puede repetirse en cualquier momento mientras el
Worker en producción siga con el bug, independientemente de qué arquitectura sea el destino final.

## 10. Bug real propio de este port: prefijo `api/` perdido en el gateway HTTP

**Hallazgo**: `worker/src/server/index.ts` calculaba la ruta a reenviar al agente quitando el
prefijo `api/` (`'/' + rest.slice('api/'.length)`), dando `POST /auth/login` en vez de
`POST /api/auth/login`. El Worker original (`worker/src/index.ts`) SÍ conserva ese prefijo — hay un
comentario explícito en el código fuente sobre por qué. El agente respondía `501` (ruta no
reconocida en su dispatch) de inmediato, sin timeout — parecía un cuelgue por cómo interactuaba con
el bug del heartbeat (§9) durante la misma sesión de depuración, pero era un bug independiente.

**Fix**: `apiPath = '/' + rest` (sin recortar el prefijo), replicando el comportamiento exacto del
Worker original.
