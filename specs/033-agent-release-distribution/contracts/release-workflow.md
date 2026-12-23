# Contrato: disparador y estructura del workflow de release

## Disparador

```
git tag vX.Y.Z
git push origin vX.Y.Z
```

- El tag MUST cumplir el patrón `v[0-9]+\.[0-9]+\.[0-9]+` (semver estricto, sin sufijos
  `-rc1`/`-beta` en esta primera iteración). Un tag que no cumpla el patrón no dispara el release
  (FR-013).
- `git push --tags` (empuja todos los tags locales) también dispara el workflow para cada tag
  nuevo que matchee el patrón — es válido usarlo, pero cada tag adicional dispara su propia
  ejecución del workflow.

## Estructura del workflow (`.github/workflows/agent-build.yml`, extendido)

```
on:
  push:
    tags: ['v[0-9]+.[0-9]+.[0-9]+']   # nuevo — dispara el job release
    paths: [...]                       # existente — dispara solo el job build
  pull_request: [...]                  # existente, sin cambios
  workflow_dispatch:                   # existente, sin cambios

jobs:
  build:            # existente — matriz de 4 plataformas, sin cambios de lógica
    strategy:
      matrix: [windows, linux-musl, macos-intel, macos-arm64]
    steps: [checkout, toolchain, test, clippy, fmt, build --release, upload-artifact]

  release:          # NUEVO
    needs: build     # MUST esperar a que las 4 combinaciones de matriz terminen con éxito
    if: startsWith(github.ref, 'refs/tags/v')
    runs-on: ubuntu-latest
    steps:
      - checkout
      - download-artifact (los 4 binarios subidos por `build`)
      - renombrar/colocar en worker/public/downloads/ con los nombres estables de data-model.md
      - generar worker/public/version.json (versión = tag sin la `v`, publishedAt = timestamp UTC)
      - setup-node + npm ci (worker/)
      - wrangler deploy (worker/), con CLOUDFLARE_API_TOKEN / CLOUDFLARE_ACCOUNT_ID como secrets
```

## Atomicidad (FR-005 / SC-004)

`release` declara `needs: build`. En GitHub Actions, un job con `needs` no se ejecuta si **cualquier**
job del que depende falla — pero solo si el `if:` del job **no** menciona ninguna función de
estado (`success()`/`failure()`/`always()`/`cancelled()`); en cuanto el `if:` menciona una, ese
default implícito desaparece por completo. Bug real encontrado validando esta spec en vivo:
`release` tenía `if: startsWith(github.ref, 'refs/tags/v')` sin ninguna de esas funciones, así que
GitHub sí aplicaba el `success()` implícito — pero ese `success()` comprueba **todos** los jobs
anteriores en la cadena de dependencias, no solo `needs: build` directo. `detect-changes` queda
`skipped` a propósito en un push de tag (ver su propio `if:`), y un `skipped` no cuenta como
`success()` — así que ese `skipped` transitivo hacía que `release` se saltara aunque `build`
hubiera terminado en verde. Arreglado con
`if: always() && needs.build.result == 'success' && startsWith(...)`: `always()` anula el chequeo
transitivo por completo, y `needs.build.result == 'success'` comprueba explícitamente solo lo que
de verdad importa — que las 3 plataformas requeridas hayan terminado bien.

## Fuera de alcance de este contrato

- Qué pasa si `wrangler deploy` falla después de que los 4 builds tuvieron éxito (p. ej. cuota de
  Cloudflare, token caducado): el job `release` falla y el paso de `wrangler deploy` no llega a
  publicar nada nuevo — el Worker sigue sirviendo la versión previamente desplegada. No se
  implementa reintento automático en esta iteración.
- Rollback a una versión anterior: no soportado (Assumptions de `spec.md` — solo se mantiene la
  última versión).
