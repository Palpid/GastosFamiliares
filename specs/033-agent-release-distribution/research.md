# Research: Publicación y distribución de versiones del agente

## 1. Dónde alojar los binarios descargables

**Decision**: los binarios se publican como activos estáticos del propio Worker
(`worker/public/downloads/`), servidos por el binding `ASSETS` ya usado para el frontend
(`worker/src/index.ts`, fallback `env.ASSETS.fetch(request)`).

**Rationale**: el repositorio es **privado** (`example-org/GastosFamiliares`, confirmado por el
usuario). GitHub Releases habría sido la opción obvia (versionado nativo, sin coste, integrado con
`git tag`), pero descargar un asset de un Release de un repo privado **exige estar autenticado en
GitHub con acceso al repo** — rompe FR-004/el supuesto de la spec de que la descarga es pública y
sin login. Los activos estáticos de un Worker de Cloudflare son públicos por diseño
independientemente de la visibilidad del repo de código fuente, así que no tienen ese problema.
Cloudflare Workers Sites/Assets no impone un límite de tamaño que afecte a este caso (los binarios
`release` del agente pesan ~5 MB cada uno, ver `agent/target/release/gastos-agent.exe` ya
compilado en este repo).

**Alternatives considered**:
- *GitHub Releases*: rechazado por el problema de autenticación en repo privado (ver arriba). Se
  podría reconsiderar si el repo pasara a público en el futuro, pero no es una decisión de esta
  spec.
- *R2 (object storage de Cloudflare)*: viable y más apropiado a mayor escala (versionado real,
  sin tocar el deploy del Worker en cada release), pero añade un servicio de infraestructura
  nuevo (bucket, binding adicional) para un caso de 3-4 ficheros de pocos MB — desproporcionado
  para el alcance actual (Assumptions de spec.md: solo se mantiene descargable la última versión).
  Se deja como evolución futura si el histórico de versiones se vuelve un requisito real.

## 2. Cómo distinguir "build para el Worker" de "build self-hosted" en el mismo frontend

**Decision**: nuevo modo de build de Vite (`--mode worker`), activado por un fichero
`frontend/.env.worker` con `VITE_DEPLOY_TARGET=worker`, y una nueva bandera de npm script
`build:worker` en `frontend/package.json` que compila con `--outDir ../worker/public
--mode worker`. `App.tsx` decide qué renderizar en la ruta raíz sin `InstanceId` mirando
`import.meta.env.VITE_DEPLOY_TARGET === 'worker'`.

**Rationale**: `LoginPage` hoy se usa en **dos** contextos legítimos con la misma URL raíz sin
`InstanceId`: (a) el despliegue self-hosted .NET actual (`vite.config.ts`, `outDir:
'../src/GastosFamiliares.WebApi/wwwroot'`) — ahí "sin InstanceId" es el caso normal y el login
debe seguir funcionando exactamente igual; (b) el Worker remoto, donde "sin InstanceId" ahora debe
ser la landing pública (FR-006). El código fuente de `App.tsx` es compartido entre ambos destinos
(confirmado: no hay hoy ningún script que produzca `worker/public` — se generó a mano durante
specs/017-018, ver Assumptions) — sin una señal de qué build es cuál, no hay forma de bifurcar el
comportamiento sin romper uno de los dos casos. Una variable de entorno inyectada en tiempo de
build por Vite (`import.meta.env.*`) es el mecanismo estándar del propio stack ya usado por el
proyecto (`server.proxy` en `vite.config.ts` ya condiciona comportamiento por entorno).

**Alternatives considered**:
- *Detectar el modo en runtime por hostname*: fragile — el hostname de desarrollo local
  (`127.0.0.1:8787` para el Worker) no se puede distinguir de forma fiable de un hostname
  self-hosted arbitrario sin mantener una lista.
- *Un flag en el propio HTML servido por el Worker* (`<meta name="gf-deploy-target">`): funciona
  pero es un mecanismo ad-hoc paralelo al que Vite ya ofrece nativamente (`--mode` + `.env.<mode>`);
  se prefiere la solución idiomática del propio build tool.

## 3. Cómo se dispara y estructura el release en GitHub Actions

**Decision**: se extiende el workflow existente `.github/workflows/agent-build.yml` (que ya
compila las 4 combinaciones de plataforma) con un job adicional `release`, condicionado a
`github.ref_type == 'tag'` y a que el tag cumpla `vX.Y.Z` (regex), que depende (`needs:`) de que
los 4 builds de la matriz hayan terminado con éxito. El job de release: descarga los 4 artefactos
ya subidos por la matriz (`actions/download-artifact`), los coloca en
`worker/public/downloads/` con nombres estables por plataforma, genera
`worker/public/version.json` con la versión (del tag) y las rutas, y ejecuta `wrangler deploy`
(con `CLOUDFLARE_API_TOKEN`/`CLOUDFLARE_ACCOUNT_ID` como secrets del repo).

**Rationale**: cumple FR-012 (extender el pipeline existente, no duplicar la lógica de
compilación) y FR-005 (atomicidad: `needs:` sobre los 4 jobs de matriz hace que si cualquiera
falla, el job de release ni siquiera se ejecuta — nunca se despliega una versión con un binario
roto o ausente).

**Alternatives considered**:
- *Workflow de release completamente separado que vuelve a compilar*: rechazado explícitamente
  por FR-012 y porque duplicaría ~70 líneas de matriz ya mantenidas en `agent-build.yml`.
- *Publicar en cuanto cada plataforma termina (sin esperar a las demás)*: rechazado — rompe la
  atomicidad exigida por FR-005/SC-004 (dejaría una ventana con binarios de solo alguna
  plataforma).

## 4. Formato de `version.json` y cómo lo consume el frontend

**Decision**: fichero estático `GET /version.json` (raíz del sitio del Worker, fuera de
`/<InstanceId>/...`) con forma:

```json
{
  "version": "0.3.0",
  "publishedAt": "2026-08-25T20:00:00Z",
  "downloads": {
    "windows": "/downloads/gastos-agent-windows-x86_64.exe",
    "linux": "/downloads/gastos-agent-linux-x86_64",
    "macosIntel": "/downloads/gastos-agent-macos-x86_64",
    "macosAppleSilicon": "/downloads/gastos-agent-macos-aarch64"
  }
}
```

La landing y el login lo piden con `fetch('/version.json')` en cliente. Un `404` (fichero
ausente porque nunca se ha publicado un release) se interpreta como "sin versión publicada
todavía" (FR-011) — no como error.

**Rationale**: reutiliza el mismo mecanismo de activos estáticos que ya sirve el frontend
compilado y los binarios — cero infraestructura nueva (ni KV, ni un endpoint de Worker
hecho a mano). Es trivialmente cacheable/servible por el edge de Cloudflare.

**Alternatives considered**:
- *Endpoint dinámico en `worker/src/index.ts` que lee de una Durable Object/KV*: más flexible a
  futuro (permitiría histórico de versiones) pero introduce estado nuevo que gestionar para un
  valor que en la práctica solo cambia una vez por release — desproporcionado para el alcance
  actual.

## 5. Prerrequisito no automatizable: credenciales de Cloudflare como secrets de GitHub

**Decision/Assunción operativa**: el usuario debe crear manualmente un API Token de Cloudflare
con permiso de despliegue de Workers y añadirlo (junto al Account ID) como secrets del
repositorio de GitHub (`CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`) antes de que el workflow
de release pueda ejecutar `wrangler deploy` con éxito. Esto no se puede automatizar desde este
entorno de trabajo (requiere acceso a la cuenta de Cloudflare del usuario) — se documenta como
paso manual explícito en `quickstart.md`.

## 6. Bug real descubierto en el primer deploy de verdad: Durable Objects clásicos exigen plan de pago

**Hallazgo**: `worker/wrangler.toml` (de `specs/017-remote-local-agent`) declaraba la migración
del Durable Object `AgentRegistry` como `new_classes` (el backend clásico de almacenamiento).
`wrangler dev` nunca lo prueba de verdad (100% local/simulado vía Miniflare) — el primer
`wrangler deploy` real de todo el proyecto ocurrió validando esta spec, y falló:
`"In order to use Durable Objects with a free plan, you must create a namespace using a
'new_sqlite_classes' migration. [code: 10097]"`. La cuenta de Cloudflare del usuario está en el
plan gratuito, que solo admite Durable Objects respaldados por SQLite.

**Fix**: cambiar la migración a `new_sqlite_classes = ["AgentRegistry"]`. Sin datos que migrar
(el namespace nunca había llegado a crearse), el cambio es directo y sin riesgo de pérdida de
datos.

**Por qué no se detectó antes**: ninguna sesión anterior había llegado a ejecutar un
`wrangler deploy` real contra una cuenta de Cloudflare — todo el desarrollo/pruebas de
specs/017-032 se hizo con `wrangler dev` (simulación local). Confirma la utilidad de llevar esta
spec hasta un release end-to-end real, no solo hasta "el código compila".
