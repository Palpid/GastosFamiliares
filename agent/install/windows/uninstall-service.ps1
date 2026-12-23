<#
.SYNOPSIS
  Elimina el servicio de Windows del agente de GastosFamiliares (ver install-service.ps1).
#>
[CmdletBinding()]
param(
    [string]$NssmPath = "nssm"
)

$ErrorActionPreference = "Stop"
$ServiceName = "GastosFamiliaresAgent"

$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole] "Administrator")
if (-not $isAdmin) {
    throw "Este script debe ejecutarse como Administrador."
}

$existing = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
if (-not $existing) {
    Write-Host "No existe el servicio '$ServiceName' -- nada que eliminar."
    return
}

$nssmCmd = Get-Command $NssmPath -ErrorAction SilentlyContinue
if (-not $nssmCmd) {
    throw "No se encuentra nssm ('$NssmPath'). Indica -NssmPath o ponlo en el PATH."
}
$nssm = $nssmCmd.Source

Write-Host "Deteniendo el servicio '$ServiceName'..." -ForegroundColor Yellow
& $nssm stop $ServiceName 2>$null | Out-Null
Start-Sleep -Seconds 2

Write-Host "Eliminando el servicio '$ServiceName'..." -ForegroundColor Yellow
& $nssm remove $ServiceName confirm | Out-Null

Write-Host "Servicio '$ServiceName' eliminado." -ForegroundColor Green
