# Dot-source this script: . .\scripts\dev-shell.ps1
# Changes only the current process environment; no persistent system PATH edits.
[CmdletBinding()]
param([ValidateSet('x64','x86')][string]$TargetArch = 'x64')

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') {
    throw 'This development shell currently supports Windows only.'
}

$ritaVswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $ritaVswhere)) {
    throw 'Install Visual Studio C++ Build Tools and the Windows SDK first.'
}
$ritaVsRoot = & $ritaVswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $ritaVsRoot) {
    throw 'No Visual Studio installation with the x64/x86 C++ tools was found.'
}

Import-Module (Join-Path $ritaVsRoot 'Common7\Tools\Microsoft.VisualStudio.DevShell.dll')
Enter-VsDevShell -VsInstallPath $ritaVsRoot -SkipAutomaticLocation -DevCmdArguments "-arch=$TargetArch -host_arch=x64" | Out-Null

$ritaCargoRoot = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$ritaPaths = @(
    (Join-Path $ritaCargoRoot 'bin'),
    (Join-Path $env:ProgramFiles 'GitHub CLI'),
    (Join-Path $ritaVsRoot 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin'),
    (Join-Path $ritaVsRoot 'Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja')
)
foreach ($ritaPath in $ritaPaths) {
    if ((Test-Path -LiteralPath $ritaPath) -and ($env:PATH -split ';' -notcontains $ritaPath)) {
        $env:PATH = "$ritaPath;$env:PATH"
    }
}
Write-Host "RitaEngine development environment: Rust x64 host + MSVC $TargetArch target + Windows SDK + CMake + Ninja."
