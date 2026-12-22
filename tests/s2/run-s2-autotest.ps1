# Ehone Browser 3.0 - S2 acceptance driver (pwsh) — fail-closed (report P1-1)
param([string]$Simulate = '', [string]$IpcFault = '')
Remove-Item Env:EHONE_S1_AUTOTEST -ErrorAction SilentlyContinue
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$out = Join-Path $here 'out'
$data = Join-Path $out 'data'
$log = Join-Path $out 's2-autotest.log'
$drv = Join-Path $out 's2-driver.log'
New-Item -ItemType Directory -Force -Path $out | Out-Null
if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force }
Remove-Item -LiteralPath $log -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $drv -ErrorAction SilentlyContinue
$exe = Join-Path $here '..\..\target\debug\ehone-browser-3.exe' | Resolve-Path
if ($IpcFault) { $env:EHONE_S2_IPC_FAULT = $IpcFault } else { Remove-Item Env:EHONE_S2_IPC_FAULT -ErrorAction SilentlyContinue }
function Log([string]$m) { Add-Content -LiteralPath $drv -Value $m; Write-Host $m }

function Run-Phase([string]$mode, [string]$doneToken, [string[]]$required) {
  $env:EHONE_S2_AUTOTEST = $mode
  $env:EHONE_S2_AUTOTEST_LOG = $log
  $env:EHONE_DATA_DIR = $data
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here
  Log "driver: phase $mode started pid=$($p.Id)"
  if ($Simulate -eq 'early_exit') { Start-Sleep -Milliseconds 200; if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
  $deadline = (Get-Date).AddSeconds(45)
  while ((Get-Date) -lt $deadline) {
    if ((Test-Path $log) -and ((Get-Content -LiteralPath $log -Raw) -match [regex]::Escape($doneToken))) { break }
    if ($p.HasExited) { break }
    Start-Sleep -Milliseconds 200
  }
  $raw = if (Test-Path $log) { Get-Content -LiteralPath $log -Raw } else { '' }
  $doneSeen = $raw -match [regex]::Escape($doneToken)
  if ($Simulate -eq 'missing_done') { $doneSeen = $false }
  $problems = New-Object System.Collections.Generic.List[string]
  if (-not $doneSeen) { $problems.Add("missing $doneToken") }
  foreach ($k in $required) { if ($raw -notmatch ("(?m)^" + [regex]::Escape($k) + "=true(\s|$)")) { $problems.Add("missing or false $k") } }
  if ($Simulate -eq 'false_ac') { $problems.Add('SIMULATED false AC') }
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

$p1 = Run-Phase '1' 'S2_AUTOTEST_DONE_1' @('S2_SETTINGS_SET','S2_OPEN_INTERNAL_SETTINGS','S2_SEARCH_ENGINE_USED','S2_BOOKMARK_ADD_COMMAND','S2_AUTOCOMPLETE_AFTER_BOOKMARK','AC11_INTERNAL_PAGES_IPC','AC10_SESSION_RESTORE_PREP')
if (-not $p1) { Log 'driver: FAIL phase1 -> skip phase2'; exit 1 }
$p2 = Run-Phase '2' 'S2_AUTOTEST_DONE_2' @('AC10_SESSION_RESTORE','AC10_SETTINGS_PERSISTED','AC12_AC_MATCH')
if (-not $p2) { exit 1 }
Log 'driver: ALL PASS'
exit 0
