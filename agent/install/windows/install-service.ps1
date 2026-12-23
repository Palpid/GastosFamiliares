<#
.SYNOPSIS
  Instala el agente de GastosFamiliares como Servicio de Windows usando NSSM (FR-017), el mismo
  mecanismo ya usado historicamente en este proyecto (M003, "Consola interactiva con deploy
  NSSM" -- ver Docs/DecisionesArquitectura.md).

.DESCRIPTION
  El agente sigue siendo una aplicacion de consola normal (no implementa el protocolo de Service
  Control Manager en Rust) -- NSSM hace de envoltorio: lo arranca, redirige su salida a fichero,
  y lo reinicia si el proceso termina. Evita anadir la dependencia `windows-service` y reestructurar
  main.rs solo para este caso de uso.

.PARAMETER InstallDir
  Carpeta donde esta gastos-agent.exe (por defecto, la carpeta de este script).

.PARAMETER ControlPlaneUrl
  URL del control plane (wss://.../agent-connect).

.PARAMETER DataDir
  Carpeta de datos del agente (identidad, base de datos). Por defecto %ProgramData%\GastosFamiliaresAgent.

.PARAMETER NssmPath
  Ruta al ejecutable nssm.exe. Por defecto se busca en PATH.

.EXAMPLE
  .\install-service.ps1 -ControlPlaneUrl "wss://gastos.example.com/agent-connect"
#>
[CmdletBinding()]
param(
    [string]$InstallDir = $PSScriptRoot,
    [Parameter(Mandatory = $true)]
    [string]$ControlPlaneUrl,
    [string]$DataDir = "$env:ProgramData\GastosFamiliaresAgent",
    [string]$NssmPath = "nssm"
)

$ErrorActionPreference = "Stop"
$ServiceName = "GastosFamiliaresAgent"

$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole] "Administrator")
if (-not $isAdmin) {
    throw "Este script debe ejecutarse como Administrador."
}

# El binario descargado desde la landing page se llama "gastos-agent-windows-x86_64.exe" (nombre
# estable por plataforma, ver agent-build.yml) -- se acepta ese nombre o "gastos-agent.exe" (por
# si el usuario ya lo renombro, o para desarrollo local con `cargo build --release`), sin exigir
# un paso de renombrado manual que nadie documenta en ningun sitio.
$exeCandidates = @("gastos-agent.exe", "gastos-agent-windows-x86_64.exe")
$exePath = $exeCandidates | ForEach-Object { Join-Path $InstallDir $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $exePath) {
    throw "No se encuentra gastos-agent.exe ni gastos-agent-windows-x86_64.exe en '$InstallDir'. Copia el binario descargado junto a este script o indica -InstallDir."
}

$nssmCmd = Get-Command $NssmPath -ErrorAction SilentlyContinue
if (-not $nssmCmd) {
    throw "No se encuentra nssm ('$NssmPath'). Descargalo de https://nssm.cc/ e indica -NssmPath, o ponlo en el PATH."
}
$nssm = $nssmCmd.Source

New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
$logDir = Join-Path $DataDir "logs"
New-Item -ItemType Directory -Force -Path $logDir | Out-Null

$existing = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
if ($existing) {
    Write-Host "Deteniendo y eliminando el servicio existente '$ServiceName'..." -ForegroundColor Yellow
    & $nssm stop $ServiceName 2>$null | Out-Null
    Start-Sleep -Seconds 2
    & $nssm remove $ServiceName confirm | Out-Null
    Start-Sleep -Seconds 1
}

Write-Host "Instalando el servicio '$ServiceName'..." -ForegroundColor Cyan
& $nssm install $ServiceName $exePath | Out-Null

$argumentList = '--control-plane "{0}" --data-dir "{1}"' -f $ControlPlaneUrl, $DataDir
& $nssm set $ServiceName AppParameters $argumentList | Out-Null
& $nssm set $ServiceName AppDirectory $InstallDir | Out-Null
& $nssm set $ServiceName DisplayName "GastosFamiliares -- Agente remoto" | Out-Null
& $nssm set $ServiceName Description "Agente local de GastosFamiliares (specs/017-remote-local-agent) -- conecta con el portal remoto en Cloudflare." | Out-Null
& $nssm set $ServiceName Start SERVICE_AUTO_START | Out-Null
& $nssm set $ServiceName AppStdout (Join-Path $logDir "stdout.log") | Out-Null
& $nssm set $ServiceName AppStderr (Join-Path $logDir "stderr.log") | Out-Null
& $nssm set $ServiceName AppRotateFiles 1 | Out-Null
& $nssm set $ServiceName AppRotateBytes 10485760 | Out-Null
# Reinicio automatico ante fallo (FR-018, en espiritu -- esto cubre caidas del propio proceso;
# la reconexion de red mientras el proceso sigue vivo es responsabilidad del propio agente, T035).
& $nssm set $ServiceName AppExit Default Restart | Out-Null
& $nssm set $ServiceName AppRestartDelay 5000 | Out-Null

Write-Host "Arrancando el servicio '$ServiceName'..." -ForegroundColor Cyan
& $nssm start $ServiceName

Write-Host "Servicio '$ServiceName' instalado y arrancado. Logs en '$logDir'." -ForegroundColor Green
