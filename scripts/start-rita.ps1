<#
.SYNOPSIS
Builds and starts the current RitaEngine prototype with one command.
.DESCRIPTION
Loads the existing development environment and lets Cargo incrementally build
the selected GUI host. All paths are relative to this script, not the caller.
Execution policy and environment changes affect only this launcher process.
#>
[CmdletBinding()]
param(
    [ValidateSet('editor', 'window', 'studio')][string]$Mode = 'editor',
    [ValidateSet('vulkan', 'dx12')][string]$Backend = 'vulkan',
    [ValidateSet(320, 640)][int]$Width = 320,
    [ValidateRange(0, 180)][int]$Seconds = 0,
    [string]$Project
)

$ErrorActionPreference = 'Stop'
$ritaRoot = Split-Path -Parent $PSScriptRoot
$ritaMode = $Mode.ToLowerInvariant()
$ritaBackend = $Backend.ToLowerInvariant()
$ritaExitCode = 1
$ritaLocationPushed = $false

# Cargo must run from the repository so its pinned toolchain and configuration apply.
try {
    if ($Project) {
        if (-not $PSBoundParameters.ContainsKey('Mode')) { $ritaMode = 'studio' }
        if ($ritaMode -ne 'studio') { throw '-Project requires -Mode studio' }
        $Project = (Resolve-Path -LiteralPath $Project).ProviderPath
    }
    Push-Location -LiteralPath $ritaRoot
    $ritaLocationPushed = $true
    Write-Host 'Starting RitaEngine...'
    . (Join-Path $PSScriptRoot 'dev-shell.ps1')
    Write-Host "Mode: $ritaMode"
    Write-Host 'Cargo will build changed files before opening the window.'

    # Cargo selects the current executable, including custom target-directory settings.
    # A failed build never launches a stale binary. A normal close returns exit code zero.
    if ($ritaMode -eq 'studio') {
        if ($PSBoundParameters.ContainsKey('Width')) { throw 'Use the .rita resolution setting in studio mode.' }
        $ritaArguments = @('--seconds', $Seconds)
        if ($Project) { $ritaArguments += $Project }
        if ($PSBoundParameters.ContainsKey('Backend')) { $ritaArguments += @('--backend', $ritaBackend) }
        & cargo run --locked -p rita_editor -- @ritaArguments
    } else {
        & cargo run --locked -p rita-m0 --all-features -- $ritaMode $ritaBackend $Width $Seconds
    }
    $ritaExitCode = $LASTEXITCODE
    if ($ritaExitCode -ne 0) {
        Write-Host "RitaEngine failed (exit code $ritaExitCode)." -ForegroundColor Red
    }
}
catch {
    Write-Host "RitaEngine launcher failed: $($_.Exception.Message)" -ForegroundColor Red
    $ritaExitCode = 1
}
finally {
    if ($ritaLocationPushed) {
        Pop-Location
    }
}

exit $ritaExitCode
