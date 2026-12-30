<#
.SYNOPSIS
Records the local Windows build baseline without installing SDKs or probing remote hosts.
.DESCRIPTION
Loads the x64 development environment in this process, inspects standard SDK locations
and PATH, and writes a timestamped JSON file under logs/platforms. Device availability
and minimum supported OS versions remain separate, manually verified evidence.
#>
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$ritaRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot 'dev-shell.ps1') -TargetArch x64
$ritaRustVersion = @(& rustc -Vv)
if ($LASTEXITCODE -ne 0) { throw 'rustc inventory failed.' }
$ritaTargets = @(& rustup target list --installed)
if ($LASTEXITCODE -ne 0) { throw 'rustup target inventory failed.' }
$ritaTools = @()
foreach ($ritaToolName in @('cargo','cl','link','rc','cmake','ninja','adb','sdkmanager','java','gradle','wsl','docker','ssh')) {
    $ritaCommand = Get-Command $ritaToolName -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    $ritaTools += [ordered]@{ name=$ritaToolName; found=($null -ne $ritaCommand); path=if($ritaCommand){$ritaCommand.Source}else{$null} }
}
$ritaSdkRoots = @()
foreach ($ritaCandidate in @($env:ANDROID_HOME, $env:ANDROID_SDK_ROOT, (Join-Path $env:LOCALAPPDATA 'Android\Sdk'))) {
    if ($ritaCandidate -and $ritaSdkRoots -notcontains $ritaCandidate) { $ritaSdkRoots += $ritaCandidate }
}
$ritaAndroid = @()
foreach ($ritaSdkRoot in $ritaSdkRoots) {
    $ritaAndroid += [ordered]@{
        path=$ritaSdkRoot
        exists=(Test-Path -LiteralPath $ritaSdkRoot)
        ndk_versions=@(Get-ChildItem -LiteralPath (Join-Path $ritaSdkRoot 'ndk') -Directory -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
        platforms=@(Get-ChildItem -LiteralPath (Join-Path $ritaSdkRoot 'platforms') -Directory -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name)
    }
}
$ritaOs = Get-CimInstance Win32_OperatingSystem
$ritaGpus = @(Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion)
$ritaInventory = [ordered]@{
    schema_version=1
    captured_at_utc=[DateTime]::UtcNow.ToString('o')
    host=[ordered]@{ os=$ritaOs.Caption; version=$ritaOs.Version; architecture=$ritaOs.OSArchitecture; is_64bit=[Environment]::Is64BitOperatingSystem }
    rustc=$ritaRustVersion
    installed_rust_targets=$ritaTargets
    visual_studio_version=$env:VisualStudioVersion
    msvc_version=$env:VCToolsVersion
    windows_sdk_version=$env:WindowsSDKVersion
    msvc_x86_linker_exists=(Test-Path -LiteralPath (Join-Path $env:VCToolsInstallDir 'bin\Hostx64\x86\link.exe'))
    tools=$ritaTools
    android_sdk_candidates=$ritaAndroid
    gpu=$ritaGpus
    limits=@('PATH and standard SDK location inspection only; found tools are not build proof.', 'No remote hosts, mobile devices, WSL distributions, credentials or console SDKs were queried.', 'Minimum supported OS/GPU/SDK remains unqualified until per-target execution tests.')
}
$ritaOutputDir = Join-Path $ritaRoot 'logs\platforms'
New-Item -ItemType Directory -Path $ritaOutputDir -Force | Out-Null
$ritaOutput = Join-Path $ritaOutputDir ('inventory-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '.json')
$ritaInventory | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $ritaOutput -Encoding UTF8
Write-Host "Inventory: $ritaOutput"
