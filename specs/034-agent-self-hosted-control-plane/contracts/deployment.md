# Contrato: publicación y despliegue del control plane autoalojado

## Disparador

```
git tag vX.Y.Z
git push origin vX.Y.Z
```

Mismo mecanismo ya validado en `specs/033-agent-release-distribution/contracts/release-
workflow.md` — un tag `vX.Y.Z` es la única acción que dispara una publicación (FR-010).

## Estructura del job de release (runner self-hosted en el VPS)

Implementado en `.github/workflows/control-plane-deploy.yml`:

```
jobs:
  deploy:
    runs-on: self-hosted
    steps:
      - checkout
      - build frontend (npm run build:worker) → worker/public/
      - generar worker/.env desde secrets.VPS_ADMIN_SECRET
      - docker compose build   # construye la imagen del control plane con el código + frontend
                                # ya en el propio checkout, sin subir la imagen a ningún registro
      - docker compose up -d   # sustituye el contenedor anterior de forma atómica (FR-011)
      - rm -f worker/.env      # siempre, incluso si un paso anterior falla (if: always())
```

**Por qué `.env` se genera en cada despliegue, no un fichero persistente en el VPS**:
`actions/checkout` limpia el workspace (`git clean`) antes de cada checkout — un `.env` dejado a
mano en el directorio del runner desaparecería en el siguiente run. Generarlo desde GitHub Secrets
en cada despliegue es reproducible y no deja el secreto en claro en disco entre despliegues.

## Exposición pública (revisado — sin `cloudflared` propio, ver `research.md` §7)

`docker-compose.yml` **no** incluye un servicio `cloudflared` — el VPS ya tenía uno nativo
corriendo (túnel "Pixel" en Cloudflare Zero Trust, fuera de Docker), con una "Published
application route" añadida ahí para `gastosfamiliares.example.com → http://localhost:8787`.
El contenedor `control-plane` publica su puerto solo a `127.0.0.1:8787` del host — alcanzable por
ese `cloudflared` nativo, nunca expuesto directamente a la red pública.

## Atomicidad (FR-011)

`docker compose up -d` con el mismo `container_name` para el servicio `control-plane` sustituye
el contenedor anterior por el nuevo de forma atómica — Docker para el contenedor viejo y arranca
el nuevo, sin que ambos convivan atendiendo tráfico a la vez. Una breve interrupción de las
conexiones WebSocket activas es esperada (edge case de `spec.md`) — los agentes reconectan solos
(FR-018 de specs/017, ya implementado y probado).

## Reinicio automático (FR-008)

`docker-compose.yml` declara `restart: unless-stopped` en el servicio `control-plane` — cubre
tanto un fallo del proceso como un reinicio completo del VPS (asumiendo Docker configurado para
arrancar con el sistema, instalación estándar). El `cloudflared` nativo del host tiene su propio
mecanismo de reinicio ya establecido (no gestionado por esta spec).

## Logs (FR-009)

```
docker compose logs -f control-plane
```

Ejecutado directamente en el VPS (o vía el propio runner self-hosted, que corre ahí). El driver de
logging de Docker (`json-file`) se acota con `max-size`/`max-file` en `docker-compose.yml` para no
acumular disco indefinidamente.

## Prerrequisito no automatizable desde este entorno

Instalar el runner self-hosted de GitHub Actions en el VPS (`./config.sh` + servicio systemd,
proceso estándar de GitHub: Settings → Actions → Runners → New self-hosted runner) — ya hecho
(`vps-runner`, activo). Requiere acceso directo al VPS del usuario, que no tengo.
