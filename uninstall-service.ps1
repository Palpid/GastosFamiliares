<#
.SYNOPSIS
    Uninstalls the GastosFamiliares Windows Service.

.EXAMPLE
    .\uninstall-service.ps1
#>

$ErrorActionPreference = "Stop"
$ServiceName = "GastosFamiliares"

# Check for admin privileges
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole] "Administrator")
if (-not $isAdmin) {
    throw "This script must be run as Administrator."
}

# ---------------------------------------------------------------------------
# Check if service exists
# ---------------------------------------------------------------------------
$existing = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
if (-not $existing) {
    Write-Host "Service '$ServiceName' is not installed. Nothing to do." -ForegroundColor Yellow
    exit 0
}

# ---------------------------------------------------------------------------
# Stop the service
# ---------------------------------------------------------------------------
$status = $existing.Status
if ($status -ne "Stopped") {
    Write-Host "Stopping service '$ServiceName' (current state: $status)..." -ForegroundColor Cyan
    sc.exe stop $ServiceName | ForEach-Object {
        if ($_ -match "\[SC\]") { Write-Host "  $_" -ForegroundColor Gray }
    }

    # Wait for the service to stop (up to 15 seconds)
    $maxWait = 15
    $waited = 0
    while ($waited -lt $maxWait) {
        $svc = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
        if (-not $svc -or $svc.Status -eq "Stopped") {
            break
        }
        Start-Sleep -Seconds 1
        $waited++
    }

    $svc = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
    if ($svc -and $svc.Status -ne "Stopped") {
        Write-Host "Service did not stop gracefully. Forcing..." -ForegroundColor Yellow
        # Give it one more second, then proceed with delete anyway
        Start-Sleep -Seconds 1
    }
}

# ---------------------------------------------------------------------------
# Delete the service
# ---------------------------------------------------------------------------
Write-Host "Deleting service '$ServiceName'..." -ForegroundColor Cyan
sc.exe delete $ServiceName | ForEach-Object {
    if ($_ -match "\[SC\]") { Write-Host "  $_" -ForegroundColor Gray }
}

# Wait briefly for the SCM to process the deletion
Start-Sleep -Seconds 2

# ---------------------------------------------------------------------------
# Verify
# ---------------------------------------------------------------------------
$check = Get-Service -Name $ServiceName -ErrorAction SilentlyContinue
if ($check) {
    Write-Host ""
    Write-Host "========================================" -ForegroundColor Red
    Write-Host "  Service still exists — SCM may need a moment" -ForegroundColor Red
    Write-Host "========================================" -ForegroundColor Red
    Write-Host ""
    Write-Host "  Run 'sc.exe query $ServiceName' to confirm removal." -ForegroundColor Gray
    Write-Host ""
    exit 1
} else {
    Write-Host ""
    Write-Host "========================================" -ForegroundColor Green
    Write-Host "  Service uninstalled successfully!" -ForegroundColor Green
    Write-Host "========================================" -ForegroundColor Green
    Write-Host ""
}
