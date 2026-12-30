<#
.SYNOPSIS
Runs an already-built M0 or standalone Player executable with bounded waits and preserves per-run evidence.
.DESCRIPTION
Use Mode gpu for render/readback or window/editor for real native-window lifecycle cycles.
Only child processes created by this script are stopped if their timeout expires.
#>
[CmdletBinding()]
param(
    [ValidateSet('assets','gpu','window','editor','player')][string]$Mode = 'assets',
    [ValidateSet('vulkan','dx12')][string]$Backend = 'vulkan',
    [ValidateSet(320,640)][int]$Width = 320,
    [ValidateRange(1,100)][int]$Cycles = 1,
    [ValidateRange(1,180)][int]$Seconds = 5,
    [ValidateSet('native','x86_64-pc-windows-msvc','i686-pc-windows-msvc')][string]$Target = 'native',
    [switch]$Interactive
)
$ErrorActionPreference = 'Stop'
$ritaRoot = Split-Path -Parent $PSScriptRoot
$ritaRelativeExe = if ($Target -eq 'native') { 'target\debug\rita-m0.exe' } else { "target\$Target\debug\rita-m0.exe" }
if ($Mode -eq 'player') { $ritaRelativeExe = $ritaRelativeExe.Replace('rita-m0.exe','rita_player.exe') }
$ritaExe = Join-Path $ritaRoot $ritaRelativeExe
if (-not (Test-Path -LiteralPath $ritaExe)) { throw "Build the requested target first: $ritaRelativeExe" }
if ($Mode -in @('window','editor','player') -and -not $Interactive) { throw 'GUI validation requires -Interactive and a visible desktop.' }
# Verify the actual PE machine before running; a path name is not architecture evidence.
$ritaReader = [System.IO.BinaryReader]::new([System.IO.File]::OpenRead($ritaExe))
try {
    if ($ritaReader.ReadUInt16() -ne 0x5a4d) { throw 'Executable has no DOS header.' }
    $null = $ritaReader.BaseStream.Seek(0x3c, [System.IO.SeekOrigin]::Begin)
    $ritaPeOffset = $ritaReader.ReadInt32()
    $null = $ritaReader.BaseStream.Seek($ritaPeOffset, [System.IO.SeekOrigin]::Begin)
    if ($ritaReader.ReadUInt32() -ne 0x4550) { throw 'Executable has no PE signature.' }
    $ritaMachine = $ritaReader.ReadUInt16()
} finally { $ritaReader.Dispose() }
$ritaExpectedMachine = if ($Target -eq 'i686-pc-windows-msvc') { 0x014c } else { 0x8664 }
if ($ritaMachine -ne $ritaExpectedMachine) { throw "Wrong executable architecture: $ritaMachine for $Target" }
$ritaHash = (Get-FileHash -LiteralPath $ritaExe -Algorithm SHA256).Hash
$ritaFolder = if ($Mode -eq 'player') { 'logs\m1\' } else { 'logs\m0\' }
$ritaArgs = if ($Mode -eq 'player') { @($Backend,$Width,$Seconds) } else { @($Mode,$Backend,$Width,$Seconds) }
$ritaOutput = Join-Path $ritaRoot ($ritaFolder + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '-' + $Target + '-' + $Mode + '-' + $Backend + '-' + $Width)
New-Item -ItemType Directory -Path $ritaOutput -Force | Out-Null
$ritaResults = @()
for ($ritaIndex = 1; $ritaIndex -le $Cycles; $ritaIndex++) {
    $ritaOut = Join-Path $ritaOutput "$ritaIndex.stdout.log"
    $ritaErr = Join-Path $ritaOutput "$ritaIndex.stderr.log"
    $ritaStart = Get-Date
    $ritaStyle = if ($Interactive) { 'Normal' } else { 'Hidden' }
    $ritaProcess = Start-Process -FilePath $ritaExe -ArgumentList $ritaArgs -WorkingDirectory $ritaRoot -WindowStyle $ritaStyle -RedirectStandardOutput $ritaOut -RedirectStandardError $ritaErr -PassThru
    $null = $ritaProcess.Handle
    $ritaMemory = @()
    if ($env:RITA_M2_BASELINE -eq '1') {
        while (-not $ritaProcess.WaitForExit(1000) -and ((Get-Date) - $ritaStart).TotalSeconds -lt $Seconds) {
            $ritaProcess.Refresh()
            if ($ritaProcess.HasExited) { break }
            $ritaMemory += [ordered]@{ seconds=((Get-Date)-$ritaStart).TotalSeconds; private_bytes=$ritaProcess.PrivateMemorySize64; working_set=$ritaProcess.WorkingSet64 }
        }
    }
    $ritaTimeout = [Math]::Max(1, [int](($Seconds + 30) * 1000 - ((Get-Date) - $ritaStart).TotalMilliseconds))
    if (-not $ritaProcess.WaitForExit($ritaTimeout)) {
        $ritaProcess.Kill()
        throw "$Mode child timed out; see $ritaOutput"
    }
    $ritaProcess.WaitForExit()
    $ritaCode = $ritaProcess.ExitCode
    $ritaProcess.Dispose()
    $ritaLines = @(Get-Content -LiteralPath $ritaOut -Encoding UTF8)
    $ritaMetric = $ritaLines | Where-Object { $_.StartsWith('{') } | Select-Object -Last 1
    $ritaResult = [ordered]@{ target=$Target; pe_machine=('0x{0:x4}' -f $ritaMachine); executable_sha256=$ritaHash; host_os_64bit=[Environment]::Is64BitOperatingSystem; interactive=[bool]$Interactive; cycle=$ritaIndex; exit_code=$ritaCode; elapsed_seconds=((Get-Date)-$ritaStart).TotalSeconds; report=if($ritaMetric){$ritaMetric | ConvertFrom-Json}else{$null} }
    if ($ritaMemory.Count) { $ritaResult.memory = $ritaMemory }
    $ritaResults += $ritaResult
    $ritaResults | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $ritaOutput 'results.json') -Encoding UTF8
    if ($ritaCode -ne 0) { Get-Content -LiteralPath $ritaErr -Encoding UTF8; throw "$Mode failed; see $ritaOutput" }
    if ($Mode -ne 'assets' -and -not $ritaMetric) { throw "$Mode produced no metrics; see $ritaOutput" }
    if ($Mode -in @('window','editor','player') -and $ritaResult.report.submitted_frames -lt 1) { throw "$Mode produced no rendered frames; see $ritaOutput" }
    if ($Mode -eq 'editor' -and $ritaResult.report.last_displayed_frame -lt 1) { throw "GPUI displayed no renderer frames; see $ritaOutput" }
    # Verify actual backend and query policy, including hosts that intentionally omit timestamps.
    if ($Mode -in @('player','window','editor','gpu')) {
        $caps = $ritaResult.report.capabilities
        $expectTiming = if ($Mode -in @('player','window') -and $env:RITA_DISABLE_TIMESTAMPS -eq '1') { 'disabled_by_host' }
            elseif ($caps.timestamp_supported) { 'enabled' } else { 'unsupported_by_adapter' }
        if ($caps.backend -ne $Backend -or $caps.timestamps -ne $expectTiming -or $caps.attachments.Count -ne 4 -or
            $caps.device_limits.max_color_attachments -lt 3 -or $caps.device_limits.max_color_attachment_bytes_per_sample -lt 20 -or
            ($expectTiming -ne 'enabled' -and ($ritaResult.report.metrics.gpu_room_ms -or $ritaResult.report.metrics.gpu_frame_ms))) {
            throw "Backend capability check failed; see $ritaOutput"
        }
        if ($Mode -in @('player','window') -and ($caps.surface_generation -lt 1 -or
            ($env:RITA_RECREATE_SURFACE -eq '1' -and ($caps.surface_generation -lt 2 -or $ritaResult.report.scene_frames_after_recreation -lt 1)))) {
            throw "Surface lifecycle check failed; see $ritaOutput"
        }
    }
    # A blank surface, an early close or a diagnostic placeholder cannot pass a Player cycle.
    if ($Mode -eq 'player') {
        $report = $ritaResult.report
        if ($report.mode -ne 'window' -or $report.backend -ne $Backend -or
            $report.resolution[0] -ne $Width -or $report.resolution[1] -ne ($Width * 9 / 16) -or
            $report.timed_exit -ne $true -or $report.settings_loaded -ne $true -or
            $report.fixed_ticks -lt 1 -or $report.scene_frames -lt 1 -or
            $report.scene_frames -gt $report.submitted_frames -or
            $report.scene_issues -ne 0 -or $report.scene_nodes -lt 1 -or
            $report.player_position.Count -ne 3) {
            throw "Player lifecycle check failed on cycle $ritaIndex. See $ritaOutput"
        }
        Write-Host "  $($report.scenario)  nodes=$($report.scene_nodes)  ticks=$($report.fixed_ticks)  scene_frames=$($report.scene_frames)"
    }
    Write-Host "PASS $Mode $Backend $Width cycle $ritaIndex/$Cycles"
}
Write-Host "Evidence: $ritaOutput"
