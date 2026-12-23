# Quickstart: validar el control plane autoalojado

## Prerrequisitos (manuales, del usuario — no automatizables desde aquí)

1. **VPS de OVH con Docker y Docker Compose instalados**, acceso administrativo del usuario. ✅
   Hecho (`vps.example.com`, 14 vCPU / 34GB RAM).
2. **Runner self-hosted de GitHub Actions instalado en el VPS**. ✅ Hecho
   (`vps-runner`, servicio systemd activo, `runs-on: self-hosted` sin etiquetas extra).
3. **Ruta pública de Cloudflare Tunnel**. ✅ Hecho — el VPS ya tenía `cloudflared` nativo corriendo
   (túnel "Pixel" en Zero Trust, gestiona ~11 rutas de otros servicios del mismo host); se le
   añadió una "Published application route" (`Networks → Tunnels & Mesh → Pixel → Published
   application routes`) para `gastosfamiliares.example.com → http://localhost:8787`. Se quitó
   también el custom domain que tenía reservado el Worker de Cloudflare (specs/033) para el mismo
   hostname (bloqueaba la ruta del túnel con "DNS record managed by Workers already exists").
4. **Secret `VPS_ADMIN_SECRET`** en GitHub (`Settings → Secrets and variables → Actions`) — mismo
   patrón que `CLOUDFLARE_API_TOKEN` en specs/033. Pendiente de crear.

## Validación 1 — el control plane arranca y sirve la landing

```bash
# en el VPS, tras el primer despliegue
docker compose ps          # ambos servicios "Up"
docker compose logs control-plane --tail 50
curl -s https://gastosfamiliares.example.com/          # landing pública, 200
curl -s https://gastosfamiliares.example.com/version.json
```

**Resultado esperado**: los mismos resultados que ya se validaron contra el Worker de Cloudflare
en `specs/033-agent-release-distribution/quickstart.md` — landing, `version.json`, descargas.

## Validación 2 — el agente conecta igual que contra el Worker (US1)

```powershell
.\gastos-agent-windows-x86_64.exe --control-plane wss://gastosfamiliares.example.com/agent-connect
```

**Resultado esperado**: se autentica igual que antes (mismo protocolo, `contracts/protocol-
unchanged.md`), sin ningún error de cuota — a diferencia del incidente que motivó esta spec.

## Validación 3 — el navegador no nota la migración (US2)

Visitar `/<InstanceId>/login` de una instancia real conectada y confirmar login + dashboard
funcionando exactamente igual que antes de la migración.

## Validación 4 — publicar una versión sigue siendo una sola acción (US3)

```bash
git tag v0.2.0
git push origin v0.2.0
```

**Resultado esperado**: el runner self-hosted ejecuta el job, `docker compose up -d` sustituye el
contenedor sin dejar dos versiones activas a la vez (`contracts/deployment.md`).

## Validación 5 — recuperación automática (US4)

```bash
# en el VPS
docker kill <container_id_del_control-plane>
docker compose ps   # debe volver a "Up" solo, en segundos, sin intervención manual
```

Repetir reiniciando el propio VPS (si es viable probarlo) para confirmar que ambos contenedores
arrancan solos al volver a estar disponible Docker.

## Validación 6 — logs consultables (US4)

```bash
docker compose logs control-plane --since 1h
```

Debe mostrar actividad reciente con suficiente detalle para diagnosticar un problema — equivalente
a lo que hoy ofrecía el dashboard de Observability de Cloudflare.
