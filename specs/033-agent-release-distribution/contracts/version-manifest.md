# Contrato: `GET /version.json`

Servido como activo estático del Worker (mismo `env.ASSETS.fetch` que sirve el resto del
frontend), en la **raíz del sitio** — no bajo `/<InstanceId>/`, es información pública compartida
por todas las instancias.

## Petición

```
GET /version.json
```

Sin autenticación, sin parámetros.

## Respuesta — versión publicada

`200 OK`, `Content-Type: application/json`

```json
{
  "version": "0.3.0",
  "publishedAt": "2026-08-25T20:00:00Z",
  "downloads": {
    "windows": "/downloads/gastos-agent-windows-x86_64.exe",
    "linux": "/downloads/gastos-agent-linux-x86_64",
    "macosAppleSilicon": "/downloads/gastos-agent-macos-aarch64"
  }
}
```

Cada clave de `downloads` es **opcional** — una plataforma sin binario en el release actual
simplemente no aparece como propiedad (no se representa con un valor vacío/roto). Actualmente
`macosIntel` está excluida a propósito: el runner `macos-13` de GitHub Actions se ha quedado en
cola indefinidamente varias veces seguidas (capacidad de GitHub, no un fallo del proyecto) — ver
`research.md` y `agent-build.yml`. Sigue compilándose y validándose en cada push (job
`build-macos-intel`, best-effort, no bloqueante), solo que de momento no forma parte de lo que
`release` publica. Toda ruta que SÍ está presente siempre resuelve a un binario existente en el
momento en que este fichero es servido (invariante de atomicidad, ver `data-model.md`).

## Respuesta — sin versión publicada todavía

`404 Not Found` (el fichero simplemente no existe hasta el primer release exitoso).

El frontend (landing pública y enlace secundario del login) MUST interpretar este `404`
específicamente como "aún no hay versión publicada" (FR-011) y mostrar un mensaje acorde, nunca un
error genérico de red.

## Consumidores

- `frontend/src/pages/LandingPage.tsx` (nueva, US2) — landing pública en la raíz cuando no hay
  `InstanceId` en la URL, en el build `--mode worker`.
- `frontend/src/pages/LoginPage.tsx` (existente, US3) — enlace de descarga secundario, visible en
  ambos modos de build pero solo con contenido real cuando `version.json` existe.

## Productor

El job `release` de `.github/workflows/agent-build.yml` (ver `research.md` §3) escribe este
fichero junto con los binarios en `worker/public/`, inmediatamente antes de `wrangler deploy`, y
solo si los 4 builds de la matriz de plataformas terminaron con éxito.
