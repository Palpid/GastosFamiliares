# Quickstart: validar la publicación y distribución de versiones

## Prerrequisitos (manuales, una sola vez — no automatizables desde aquí)

1. **Secrets de Cloudflare en GitHub** (`https://github.com/example-org/GastosFamiliares/settings/secrets/actions`):
   - `CLOUDFLARE_API_TOKEN` — token con permiso de despliegue de Workers (Cloudflare dashboard →
     My Profile → API Tokens → Create Token → plantilla "Edit Cloudflare Workers").
   - `CLOUDFLARE_ACCOUNT_ID` — visible en el dashboard de Cloudflare, barra lateral de cualquier
     Worker.
2. El repo ya está conectado (`origin` → `example-org/GastosFamiliares`, hecho en esta sesión).

## Validación 1 — release de prueba end-to-end

```powershell
git tag v0.1.0
git push origin v0.1.0
```

**Resultado esperado**:
- En GitHub → Actions, se dispara `agent-build` con el job `build` (4 combinaciones de
  plataforma) y, tras completarse con éxito, el job `release`.
- `release` termina en verde. `wrangler deploy` reporta la URL del Worker.
- `GET https://<worker>.workers.dev/version.json` devuelve `200` con `"version": "0.1.0"` y las 4
  rutas de `downloads`.
- Cada ruta de `downloads` responde `200` y sirve un binario ejecutable no vacío.

## Validación 2 — landing pública sin InstanceId (US2)

```
https://<worker>.workers.dev/
```

**Resultado esperado**: se ve la landing (no un formulario de login) con: explicación del agente,
4 enlaces de descarga, el número de versión (coincide con el de la Validación 1), e instrucciones
de primer arranque (control plane, contraseña inicial).

## Validación 3 — login de instancia sin cambios (US2, caso negativo)

```
https://<worker>.workers.dev/HDNR-J6EF/login
```

(usar el `InstanceId` de una instancia real ya conectada, p. ej. la levantada en la sesión de
pruebas de `specs/028-032`).

**Resultado esperado**: se sigue viendo el formulario de login de siempre, sin cambios de
comportamiento — y ahora también un enlace de descarga secundario con la versión (US3).

## Validación 4 — sin versión publicada todavía (edge case, FR-011)

Aplica solo antes de la Validación 1 (o en un Worker recién desplegado sin releases). Visitar la
raíz del Worker sin `InstanceId` MUST mostrar un mensaje de "aún no hay versión publicada", nunca
un enlace de descarga roto ni un error genérico.

## Validación 5 — atomicidad de un release fallido (FR-005 / SC-004)

Forzar un fallo real (p. ej. un `cargo test` roto a propósito en una rama de prueba, tagueada) y
confirmar que:
- El job `release` **no llega a ejecutarse** (GitHub Actions lo marca como *skipped*, no failed,
  por el `needs: build`).
- `version.json` y los binarios servidos por el Worker siguen siendo los de la última versión
  buena anterior — sin cambios.

## Validación 6 — self-hosted (.NET) no se ve afectado (regresión)

```powershell
.\build.ps1
```

**Resultado esperado**: el build self-hosted sigue generando `wwwroot` con el login de siempre en
la raíz — el nuevo modo `--mode worker` de Vite (`research.md` §2) es un build **adicional**, no
sustituye al existente (`npm run build` sin flags sigue apuntando a `wwwroot`).
