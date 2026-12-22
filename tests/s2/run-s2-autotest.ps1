# Ehone Browser 3.0 - S2 acceptance driver (pwsh)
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

function Run-Phase([string]$mode, [string]$doneToken) {
  $env:EHONE_S2_AUTOTEST = $mode
  $env:EHONE_S2_AUTOTEST_LOG = $log
  $env:EHONE_DATA_DIR = $data
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here
  "driver: phase $mode started pid=$($p.Id)" | Tee-Object -FilePath $drv -Append
  $deadline = (Get-Date).AddSeconds(45)
  while ((Get-Date) -lt $deadline) {
    if ((Test-Path $log) -and ((Get-Content -LiteralPath $log -Raw) -match [regex]::Escape($doneToken))) { break }
    if ($p.HasExited) { break }
    Start-Sleep -Milliseconds 200
  }
  "driver: phase $mode done-seen=$((Test-Path $log) -and ((Get-Content -LiteralPath $log -Raw) -match [regex]::Escape($doneToken))) elapsed=$($sw.ElapsedMilliseconds)ms" | Tee-Object -FilePath $drv -Append
  Start-Sleep -Milliseconds 500
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
  Start-Sleep -Milliseconds 300
}
Run-Phase '1' 'S2_AUTOTEST_DONE_1'
Run-Phase '2' 'S2_AUTOTEST_DONE_2'
"driver: done" | Tee-Object -FilePath $drv -Append
