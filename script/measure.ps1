<#
.SYNOPSIS
  Measures Nimbus: exe size, warm startup time, idle working set and idle CPU.

.DESCRIPTION
  Run on Windows after `cargo build --release` (default path) or against any
  downloaded nimbus.exe. Startup is measured from process start until the
  window handle exists and the process reports as responding; three trials
  are run and the median reported. Always close any running Nimbus first —
  the script stops a running instance it finds.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File script\measure.ps1
  powershell -ExecutionPolicy Bypass -File script\measure.ps1 -ExePath C:\tools\nimbus.exe
#>
param(
    [string]$ExePath = (Join-Path $PSScriptRoot "..\target\release\nimbus.exe")
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ExePath)) {
    Write-Error "nimbus.exe not found at '$ExePath'. Build first: cargo build --release"
}

$exe = Get-Item $ExePath
Write-Host ("exe:        {0}  ({1:N0} bytes)" -f $exe.FullName, $exe.Length)

function Stop-Nimbus {
    Get-Process -Name "nimbus" -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 300
}

function Measure-StartupMs {
    Stop-Nimbus
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $ExePath -PassThru
    # Wait until the main window exists and the UI thread is responding.
    while ($sw.ElapsedMilliseconds -lt 10000) {
        $p.Refresh()
        if ($p.MainWindowHandle -ne 0 -and $p.Responding) { break }
        Start-Sleep -Milliseconds 5
    }
    $sw.Stop()
    return $sw.ElapsedMilliseconds
}

$trials = @()
1..3 | ForEach-Object { $trials += Measure-StartupMs }
$sorted = $trials | Sort-Object
$median = $sorted[[int]($sorted.Count / 2)]
Write-Host ("startup:    {0} ms (trials: {1} ms, median)" -f $median, ($trials -join ", "))

# Idle cost: let it sit untouched for 5 seconds and watch CPU + memory.
Start-Sleep -Seconds 2
$p = Get-Process -Name "nimbus" -ErrorAction Stop | Select-Object -First 1
$cpuBefore = $p.TotalProcessorTime
Start-Sleep -Seconds 5
$p.Refresh()
$idleCpuMs = ($p.TotalProcessorTime - $cpuBefore).TotalMilliseconds
Write-Host ("idle RAM:   {0:N1} MB working set" -f ($p.WorkingSet64 / 1MB))
Write-Host ("idle CPU:   {0:N0} ms of CPU in 5 s idle (budget: ~0)" -f $idleCpuMs)

Stop-Nimbus
Write-Host ""
Write-Host "Budgets: exe <= 11000000 bytes | warm startup < 250 ms | idle CPU ~0 ms/5s | working set < 120 MB"
Write-Host "Record the results in docs/PERFORMANCE.md (results log)."
