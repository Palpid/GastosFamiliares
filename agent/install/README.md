# Instalación del agente — specs/017-remote-local-agent (US2/US3, FR-016/FR-017)

El agente es un único binario sin runtimes externos (FR-015). Estos scripts lo registran para que
arranque automáticamente con el sistema y se reinicie si falla, en cada plataforma soportada.

## Estado de verificación (2026-08-25)

| Plataforma | Build release | Instalación como servicio |
|---|---|---|
| Windows x86_64 | ✅ Compilado y ejecutado en local (CRT estático, sin dependencia del Visual C++ Redistributable) | Escrito y revisado; instalación real con NSSM **no verificada en vivo** en esta sesión (requiere Administrador, entorno sin esos privilegios) |
| Linux x86_64 (musl) | Sin verificar en este entorno (Windows) — se compila y prueba vía CI (`.github/workflows/agent-build.yml`) | Escrito, no ejecutado (requiere una máquina Linux) |
| macOS x86_64 / ARM64 | Sin verificar en este entorno — se compila y prueba vía CI | Escrito, no ejecutado (requiere una máquina macOS) |

No se ha fingido una verificación que no se hizo — la compilación cruzada real de Linux/macOS
desde Windows sin Docker/WSL no es viable de forma fiable en esta sesión; el mecanismo real de
verificación multiplataforma es el pipeline de CI, que compila y ejecuta `cargo test`/`clippy` en
el runner nativo de cada sistema operativo.

## Windows (NSSM)

Sigue el mismo mecanismo ya usado en este proyecto para el sistema .NET actual (M003 de
`Docs/DecisionesArquitectura.md`, "Consola interactiva con deploy NSSM") — el agente es un binario
de consola normal, NSSM lo envuelve como Servicio de Windows sin necesitar que el binario hable el
protocolo de Service Control Manager.

**Requisitos**: [NSSM](https://nssm.cc/) instalado y en el `PATH` (o indicar `-NssmPath`).

```powershell
# Como Administrador
.\windows\install-service.ps1 -ControlPlaneUrl "wss://gastos.example.com/agent-connect"

# Para desinstalar:
.\windows\uninstall-service.ps1
```

Datos por defecto en `%ProgramData%\GastosFamiliaresAgent`; logs en `...\logs\stdout.log` /
`stderr.log` con rotación a 10 MB.

## Linux (systemd)

```bash
sudo ./linux/install-systemd.sh --control-plane wss://gastos.example.com/agent-connect

# Para desinstalar:
sudo ./linux/uninstall-systemd.sh
```

Crea un usuario de servicio dedicado sin shell (`gastos-agent`), aísla el proceso
(`ProtectSystem=strict`, `NoNewPrivileges=true`) y solo le da permiso de escritura sobre su propio
directorio de datos (por defecto `/var/lib/gastos-agent`). Logs: `journalctl -u gastos-agent -f`.

## macOS (launchd)

```bash
sudo ./macos/install-launchd.sh --control-plane wss://gastos.example.com/agent-connect

# Para desinstalar:
sudo ./macos/uninstall-launchd.sh
```

Se instala como **LaunchDaemon** (no LaunchAgent) — arranca con el sistema sin necesitar ninguna
sesión de usuario iniciada, igual que el servicio de Windows/Linux. Datos por defecto en
`/usr/local/var/gastos-agent`.

## Por qué no un Servicio de Windows nativo en Rust

Se valoró añadir la crate `windows-service` para que el propio binario implementara el protocolo
SCM (como ya hace el sistema .NET actual vía `AddWindowsService()` de ASP.NET Core). Se descartó
para esta fase por desproporcionado: habría exigido reestructurar `main.rs` en dos modos de
arranque (consola / servicio) solo para evitar depender de NSSM, que este proyecto ya usa y tiene
instalado. Si en el futuro se quiere eliminar la dependencia de NSSM, es una tarea aislada y
opcional, no bloqueante.
