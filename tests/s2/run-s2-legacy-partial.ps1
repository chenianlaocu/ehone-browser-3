# Ehone Browser 3.0 - S2 legacy partial import + restore check (remaining-fixes #4)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$out = Join-Path $here 'out'
$data = Join-Path $out 'data-legacy'
$log = Join-Path $out 's2-legacy-partial.log'
$drv = Join-Path $out 's2-legacy-partial-driver.log'
New-Item -ItemType Directory -Force -Path $out | Out-Null
if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force }
Remove-Item -LiteralPath $log -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $drv -ErrorAction SilentlyContinue
$exe = Join-Path $here '..\..\target\debug\ehone-browser-3.exe' | Resolve-Path
function Log([string]$m) { Add-Content -LiteralPath $drv -Value $m; Write-Host $m }

function Run-Phase([string]$mode, [string]$doneToken, [string[]]$required) {
  $env:EHONE_S2_AUTOTEST = $mode
  $env:EHONE_S2_AUTOTEST_LOG = $log
  $env:EHONE_DATA_DIR = $data
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here
  Log "driver: phase $mode started pid=$($p.Id)"
  $deadline = (Get-Date).AddSeconds(45)
  while ((Get-Date) -lt $deadline) {
    if ((Test-Path $log) -and ((Get-Content -LiteralPath $log -Raw) -match [regex]::Escape($doneToken))) { break }
    if ($p.HasExited) { break }
    Start-Sleep -Milliseconds 200
  }
  $raw = if (Test-Path $log) { Get-Content -LiteralPath $log -Raw } else { '' }
  $doneSeen = $raw -match [regex]::Escape($doneToken)
  $problems = New-Object System.Collections.Generic.List[string]
  if (-not $doneSeen) { $problems.Add("missing $doneToken") }
  foreach ($k in $required) { if ($raw -notmatch ("(?m)^" + [regex]::Escape($k) + "=true(\s|$)")) { $problems.Add("missing or false $k") } }
  if ($p.HasExited -and -not $doneSeen) { $problems.Add("process exited early code=$($p.ExitCode)") }
  Log "driver: phase $mode done-seen=$doneSeen elapsed=$($sw.ElapsedMilliseconds)ms problems=$($problems.Count)"
  if ($problems.Count -gt 0) {
    Log ("driver: FAIL phase $mode : " + ($problems -join '; '))
    Log ("driver: lastlog=" + (($raw -split "`n" | Select-Object -Last 5) -join ' | '))
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    Start-Sleep -Milliseconds 500
    return $false
  }
  Log "driver: phase $mode PASS"
  Start-Sleep -Milliseconds 500
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
  Start-Sleep -Milliseconds 300
  return $true
}

$p1 = Run-Phase 'legacy' 'S2_LEGACY_PARTIAL_DONE' @('S2_LEGACY_PARTIAL_SESSION_IMPORTED','S2_LEGACY_PARTIAL_ERRORS_HAS_HISTORY','S2_LEGACY_PARTIAL_OK')
if (-not $p1) { Log 'driver: FAIL legacy phase -> skip restore'; exit 1 }
$p2 = Run-Phase 'legacy2' 'S2_LEGACY_RESTORE_DONE' @('S2_LEGACY_RESTORE_OK')
if (-not $p2) { exit 1 }
Log 'driver: LEGACY PARTIAL ALL PASS'
exit 0