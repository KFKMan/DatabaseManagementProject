# ============================================================================
# TechMart launcher — Windows PowerShell 5.1+ (also works in PowerShell 7)
# ----------------------------------------------------------------------------
#   .\start.ps1                 build what changed and start the whole stack
#   .\start.ps1 up -NoBuild     start without rebuilding images
#   .\start.ps1 down            stop and remove the containers (data survives)
#   .\start.ps1 logs            follow the container logs
#   .\start.ps1 status          show container state
#   .\start.ps1 reset           stop and DELETE the database volume (asks first)
#
# If scripts are blocked, run:
#   powershell -ExecutionPolicy Bypass -File .\start.ps1
# ============================================================================
#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [ValidateSet('up', 'down', 'logs', 'status', 'reset', 'help')]
    [string]$Command = 'up',

    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

function Write-Step([string]$Message) { Write-Host "-> $Message" -ForegroundColor DarkGray }
function Write-Info([string]$Message) { Write-Host $Message }
function Write-Warn([string]$Message) { Write-Host "! $Message" -ForegroundColor Yellow }
function Stop-WithError([string]$Message) {
    Write-Host "error: $Message" -ForegroundColor Red
    exit 1
}

function Show-Usage {
    Get-Content -LiteralPath $PSCommandPath |
        Select-Object -Skip 1 -First 14 |
        ForEach-Object { $_ -replace '^# ?', '' }
}

# --- pick a container engine ------------------------------------------------
$engine = $null
$composeArgs = @()

if (Get-Command docker -ErrorAction SilentlyContinue) {
    & docker compose version *> $null
    if ($LASTEXITCODE -eq 0) {
        $engine = 'docker'
        $composeArgs = @('compose')
    }
}

if (-not $engine -and (Get-Command podman -ErrorAction SilentlyContinue)) {
    & podman compose version *> $null
    if ($LASTEXITCODE -eq 0) {
        $engine = 'podman'
        $composeArgs = @('compose')
    }
}

if (-not $engine) {
    Stop-WithError "no Compose provider found. Install Docker Desktop (WSL 2 backend) or Podman Desktop with 'podman compose'."
}

& $engine info *> $null
if ($LASTEXITCODE -ne 0) {
    Stop-WithError "'$engine' is installed but its engine is not running. Start Docker Desktop or 'podman machine start' and try again."
}

function Invoke-Compose([string[]]$Arguments) {
    & $engine $composeArgs $Arguments
    if ($LASTEXITCODE -ne 0) {
        Stop-WithError "compose command failed: $engine $($composeArgs -join ' ') $($Arguments -join ' ')"
    }
}

# --- first run: .env --------------------------------------------------------
if (-not (Test-Path -LiteralPath '.env')) {
    Copy-Item -LiteralPath '.env.example' -Destination '.env'
    Write-Info 'Created .env from .env.example (edit it to change ports or passwords).'
}

function Get-EnvValue([string]$Name, [string]$Default) {
    $pattern = '^' + [regex]::Escape($Name) + '='
    $line = Get-Content -LiteralPath '.env' | Where-Object { $_ -match $pattern } | Select-Object -Last 1
    if ($line) {
        return $line.Substring($line.IndexOf('=') + 1).Trim()
    }
    return $Default
}

$appPort = Get-EnvValue 'APP_PORT' '8080'
$postgresPort = Get-EnvValue 'POSTGRES_PORT' '15432'
$appUrl = "http://localhost:$appPort"

function Wait-ForGateway {
    Write-Step "Waiting for $appUrl to answer"
    for ($attempt = 0; $attempt -lt 60; $attempt++) {
        try {
            $response = Invoke-WebRequest -Uri "$appUrl/api/health" -UseBasicParsing -TimeoutSec 3
            if ($response.StatusCode -eq 200) { return $true }
        } catch {
            Start-Sleep -Seconds 1
        }
    }
    Write-Warn "The gateway did not answer within 60s. Run '.\start.ps1 logs' to see why."
    return $false
}

switch ($Command) {
    'up' {
        if ($NoBuild) {
            Write-Step "Starting with $engine $($composeArgs -join ' ') (no rebuild)"
            Invoke-Compose @('up', '-d')
        } else {
            Write-Step "Building and starting with $engine $($composeArgs -join ' ')"
            Invoke-Compose @('up', '-d', '--build')
        }
        Wait-ForGateway | Out-Null
        Write-Host ''
        Write-Host 'TechMart is up' -ForegroundColor White
        Write-Host "  Web UI   $appUrl"
        Write-Host "  API docs $appUrl/docs"
        Write-Host "  Database localhost:$postgresPort"
        Write-Host ''
        Write-Info 'Logs: .\start.ps1 logs   Stop: .\start.ps1 down'
    }
    'down' {
        Write-Step 'Stopping the stack (the database volume is kept)'
        Invoke-Compose @('down')
        Write-Info 'Stopped.'
    }
    'logs' {
        & $engine $composeArgs logs -f --tail=200
    }
    'status' {
        Invoke-Compose @('ps')
    }
    'reset' {
        Write-Warn 'This deletes the PostgreSQL volume and every row in it.'
        $answer = Read-Host 'Type "yes" to continue'
        if ($answer -ne 'yes') {
            Write-Info 'Cancelled.'
            exit 0
        }
        Invoke-Compose @('down', '-v')
        Write-Info "Removed. Run '.\start.ps1' to start from an empty, freshly seeded database."
    }
    'help' {
        Show-Usage
    }
}
