# Data Model: Publicación y distribución de versiones del agente

No hay base de datos ni tablas nuevas — esta feature no toca el `AppSettings`/SQLite del agente ni
del backend .NET. El "modelo de datos" es el contenido publicado como activos estáticos del
Worker, descrito aquí como estructura de fichero (contrato completo en
[`contracts/version-manifest.md`](contracts/version-manifest.md)).

## Release publicado

Representa la versión actualmente publicada y descargable. Vive como un único fichero
`worker/public/version.json`, sobrescrito en cada release exitoso (no hay histórico — ver
Assumptions de `spec.md`).

| Campo | Tipo | Descripción |
|---|---|---|
| `version` | string (semver, sin `v`) | Tomado del tag de git que disparó el release (`vX.Y.Z` → `X.Y.Z`). |
| `publishedAt` | string (ISO 8601 UTC) | Momento en que el job de release completó el deploy. |
| `downloads.windows` | string (ruta relativa) | Binario `x86_64-pc-windows-msvc`. |
| `downloads.linux` | string (ruta relativa) | Binario `x86_64-unknown-linux-musl`. |
| `downloads.macosIntel` | string (ruta relativa), opcional | Binario `x86_64-apple-darwin`. Ausente mientras el runner `macos-13` de GitHub tenga colas largas (ver `research.md`) — el propio release no lo incluye. |
| `downloads.macosAppleSilicon` | string (ruta relativa) | Binario `aarch64-apple-darwin`. |

**Estado implícito**: la *ausencia* del fichero (`404` al pedirlo) es un estado válido y
esperado — "todavía no se ha publicado ninguna versión" (FR-011). No se modela como un campo
(`status: "none"`); la ausencia del recurso ES el estado.

**Invariante (FR-005/FR-010)**: este fichero solo se escribe/sobrescribe atómicamente junto con
los 4 binarios a los que apunta, en el mismo paso del job de release, y solo si los 4 builds de la
matriz de `agent-build.yml` terminaron con éxito. Nunca debe existir un `version.json` que
referencie un binario ausente.

## Binario del agente (activo estático, no entidad con identidad propia)

Cada uno de los 4 ficheros ejecutables en `worker/public/downloads/`. No tiene metadatos propios
más allá del nombre de fichero (que ya codifica plataforma) — su versión se infiere de que
siempre coexiste con el `version.json` que lo referencia; al publicarse una nueva versión, el
fichero se sobrescribe con el mismo nombre estable (no se versiona el nombre, ver Alternatives en
`research.md` §1).

| Plataforma | Nombre de fichero |
|---|---|
| Windows x86_64 | `gastos-agent-windows-x86_64.exe` |
| Linux x86_64 | `gastos-agent-linux-x86_64` |
| macOS Intel | `gastos-agent-macos-x86_64` |
| macOS Apple Silicon | `gastos-agent-macos-aarch64` |
