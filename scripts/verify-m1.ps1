<#
.SYNOPSIS
Test the runtime without a display, then optionally cycle the standalone desktop Player.
#>
[CmdletBinding()]
param(
    [ValidateSet('x64','x86')][string]$Arch = 'x64',
    [ValidateSet('vulkan','dx12')][string]$Backend = 'vulkan',
    [ValidateSet(320,640)][int]$Width = 320,
    [ValidateRange(2,100)][int]$Cycles = 3,
    [ValidateRange(1,180)][int]$Seconds = 3,
    [switch]$Interactive
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    . (Join-Path $PSScriptRoot 'dev-shell.ps1') -TargetArch $Arch
    $target = 'native'
    $arguments = @('--locked','--offline','--target-dir',(Join-Path $root 'target'))
    if ($Arch -eq 'x86') {
        $target = 'i686-pc-windows-msvc'
        $arguments += @('--target',$target)
    }
    # Keep tests independent of GPUI, a window manager, or a physical adapter.
    cargo test @arguments -p rita_core -p rita_platform -p rita_demo -p rita_render -p rita_render_wgpu -p rita_player
    if ($LASTEXITCODE -ne 0) { throw "Runtime tests failed ($LASTEXITCODE)" }
    if ($Interactive) {
        cargo build @arguments -p rita_player
        if ($LASTEXITCODE -ne 0) { throw "Player build failed ($LASTEXITCODE)" }
        & (Join-Path $PSScriptRoot 'verify-m0.ps1') -Mode player -Target $target -Backend $Backend -Width $Width -Cycles $Cycles -Seconds $Seconds -Interactive
    } else {
        Write-Host 'Headless tests passed. Player windows were not tested.'
    }
} finally {
    Pop-Location
}
