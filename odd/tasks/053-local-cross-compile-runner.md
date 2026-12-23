# 053 — Runner local de compilación cruzada (Linux/Windows/macOS)

## Objetivo

Sustituir la compilación del agente en runners de GitHub-hosted (lenta, y limitada a Windows
desde 2026-09-01) por un runner self-hosted en esta máquina de desarrollo (CachyOS Linux) que
compile de forma cruzada los 3 binarios de distribución: Linux (nativo), Windows (cruzado) y
macOS Apple Silicon (cruzado).

## Por qué

Pedido explícito del usuario: "La compilación en GitHub es muy lenta, podría tener un agente
local que compile linux, windows (compilación cruzada) y osx (usando xtools por ejemplo o
compilación cruzada)". Confirmado que el runner corre en esta misma máquina de desarrollo (no en
el VPS, que ya tiene su propio runner self-hosted dedicado a `control-plane-deploy.yml`).

## Contexto / evidencia ya reunida

- `agent-build.yml` solo compila `x86_64-pc-windows-msvc` en `windows-latest` desde que Linux/macOS
  se quitaron de la matriz el 2026-09-01 (decisión explícita del usuario, "tiempo inútil" en
  plataformas sin usuarios reales todavía — ver cabecera del workflow). Los scripts de instalación
  para Linux (`agent/install/linux/{install,uninstall}-systemd.sh` + `gastos-agent.service`) y
  macOS (`agent/install/macos/*`) YA EXISTEN en el repo, nunca se publicaron. La landing page
  (`frontend/src/pages/LandingPage.tsx`) YA TIENE las instrucciones de instalación Linux
  completas (curl de `gastos-agent-linux-x86_64` + los 3 ficheros de systemd) — es un enlace roto
  hoy, no código por escribir.
- `agent` crate: **cero dependencias nativas específicas de plataforma** (confirmado:
  `rg "cfg(windows)|cfg(target_os"` sin resultados; TLS vía `rustls` en `tokio-tungstenite` y
  `reqwest`, no OpenSSL/native-tls/Security.framework) — esto simplifica mucho la compilación
  cruzada, especialmente a macOS.
- Esta máquina (CachyOS Linux) ya tiene: `x86_64-w64-mingw32-gcc` instalado y el target rustup
  `x86_64-pc-windows-gnu` ya añadido (compilación cruzada a Windows prácticamente lista). Docker
  29.9.2 disponible. `gh` autenticado como `example-org` con acceso de API al repo.
- Ya existe 1 runner self-hosted registrado (`vps-runner`, labels `self-hosted,Linux,X64`)
  — es el del VPS, usado por `control-plane-deploy.yml`'s `runs-on: self-hosted`. **Riesgo real a
  evitar**: si el runner nuevo de esta máquina se registra con la misma etiqueta genérica
  `self-hosted`, GitHub podría despacharle por error un job de `control-plane-deploy.yml`
  (¡ejecutaría `docker compose down` la app en producción desde esta máquina, no desde el VPS!).
  **Decisión de diseño obligatoria**: el runner nuevo lleva una etiqueta propia y distinta (p.ej.
  `linux-build-cross`), y la matriz nueva de `agent-build.yml` usa `runs-on: [self-hosted,
  linux-build-cross]` explícito — nunca la etiqueta genérica `self-hosted` sola.
- Falta investigar/confirmar la ruta de compilación cruzada a macOS (`aarch64-apple-darwin`) —
  investigación en curso vía agente de research (cargo-zigbuild vs. osxcross, si hace falta algún
  fichero del SDK de Apple dado que el crate no usa ningún framework nativo).

## Alcance

- [x] **T01** — Registrar esta máquina como runner self-hosted de GitHub Actions con etiqueta
  propia (`linux-build-cross`), corriendo como servicio persistente (systemd, no un proceso
  efímero en foreground).
- [x] **T02** — Target Linux nativo: `x86_64-unknown-linux-musl` (rustup target +
  paquete `musl` del sistema) añadido a la matriz de `agent-build.yml`, publica
  `gastos-agent-linux-x86_64` + los 3 ficheros de `agent/install/linux/` en
  `mcp-gateway/public/downloads/` y añade la clave `linux` a `version.json`.
- [x] **T03** — Target Windows cruzado: MSVC vía `cargo-xwin` (decisión del usuario: mantener el
  ABI ya distribuido en vez de cambiar a GNU). Verificado con `file` (PE32+ executable válido);
  no hay Wine disponible en este runner para una prueba de ejecución real, queda pendiente de
  verificación funcional en un entorno Windows real si se quiere ese nivel de certeza.
- [x] **T04** — Target macOS cruzado, AMBAS arquitecturas (no solo Apple Silicon — el usuario
  pidió explícitamente añadir también Intel una vez confirmado que la compilación cruzada
  funciona): `cargo-zigbuild` + `zig` 0.15.2 (instalado sin apt/pacman, descarga directa a
  `~/.local/zig`, symlink en `~/.local/bin` que ya está en el PATH del runner). Confirmado en la
  práctica, no solo en teoría: ambos binarios (`aarch64-apple-darwin`, `x86_64-apple-darwin`)
  compilan y enlazan limpio sin ningún fichero del SDK de Apple/Xcode — solo un warning de
  `xcrun` al no encontrarlo, nunca un error. Verificado con `file`: Mach-O arm64/x86_64 válidos.
  Landing page: ya tenía instrucciones completas para macOS (como ya las tenía para Linux) —
  cero trabajo de contenido nuevo, solo se quitó la nota obsoleta "macOS Intel no se publica
  actualmente" y se corrigió el subtítulo del hero que decía "macOS (Apple Silicon)" a secas.
- [x] **T05** — Matriz de `agent-build.yml` actualizada: 4 entradas (linux-musl, windows-msvc,
  macos-aarch64, macos-x86_64), todas en `runs-on: [self-hosted, linux-build-cross]` — nunca la
  etiqueta genérica `self-hosted` sola, para no arriesgar que GitHub despache un job de
  compilación al runner de despliegue del VPS (o viceversa). `windows-latest` (GitHub-hosted)
  retirado por completo de la matriz. Verificación en vivo de un tag real de disparo pendiente
  (T06 cubre esto).
- [ ] **T06** — Verificación de extremo a extremo con un tag real: confirmar que `agent-build.yml`
  dispara en el runner nuevo, los 4 binarios se publican con los nombres correctos, `version.json`
  trae las 4 claves, y la landing page los muestra/descarga sin enlaces rotos. Pendiente — los
  4 binarios se verificaron individualmente en este mismo runner con compilación manual
  (`cargo build`/`cargo xwin build`/`cargo zigbuild` directos), pero el workflow completo
  (matriz + job `release` + `version.json` + disparo de `control-plane-deploy`) todavía no se ha
  probado disparando un tag real.

## Decisiones tomadas con el usuario

- Runner: esta máquina de desarrollo (no el VPS, no otra máquina).
- Windows: MSVC vía `cargo-xwin` (mantiene el ABI ya distribuido), no GNU/mingw-w64.
- macOS: ambas arquitecturas (Apple Silicon Y Intel), no solo Apple Silicon — Intel se reintroduce
  por primera vez (nunca se había publicado, ni siquiera antes del 2026-09-01).

## Progreso

- 2026-10-26: Documento creado tras confirmar con el usuario que el runner vive en esta máquina
  de desarrollo. Evidencia reunida (targets ya instalados, ausencia de dependencias nativas en el
  crate, riesgo de colisión de etiquetas con el runner del VPS).
- 2026-10-26: Investigación de macOS confirmada (agente de research, verificó el `Cargo.lock`
  real del proyecto, no solo la premisa): `cargo-zigbuild` sin SDK de Apple es plausible dado que
  no hay `chrono`/`core-foundation`/`security-framework` en el árbol de dependencias.
- 2026-10-26: Decisión de usuario — MSVC vía `cargo-xwin` para Windows.
- 2026-10-26: Runner registrado y activo (`Nifir-build`, labels `self-hosted,Linux,X64,
  linux-build-cross`, confirmado online vía API de GitHub). Las 4 compilaciones cruzadas
  verificadas manualmente en este runner antes de tocar el workflow: ELF static-pie (Linux),
  PE32+ (Windows MSVC), Mach-O arm64 y Mach-O x86_64 (macOS, ambas sin SDK de Apple). `zig`
  instalado sin sudo (descarga directa), `musl-gcc`/runner systemd instalados por el usuario.
- 2026-10-26: `agent-build.yml` reescrito (matriz de 4 targets, `runs-on` con etiqueta propia,
  job `release` coloca los 4 binarios + 8 ficheros de instalación + `version.json` con las 3
  claves nuevas). `agent/install/macos/install-launchd.sh` corregido para aceptar también el
  nombre `gastos-agent-macos-x86_64` (solo conocía el de Apple Silicon). Landing page: nota
  obsoleta de "macOS Intel no se publica" eliminada, subtítulo del hero corregido. `npx tsc -b`
  limpio, lint en baseline (36/0), YAML validado con `python3 -c "import yaml..."`.
  T01-T05 cerrados. T06 (verificación con tag real end-to-end) pendiente.
