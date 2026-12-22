# Ehone Browser 3.0 - S3 Chrome completeness acceptance driver (fail-closed)
param([string]$Simulate = '')
$ErrorActionPreference = 'Stop'
Remove-Item Env:EHONE_S1_AUTOTEST -ErrorAction SilentlyContinue
Remove-Item Env:EHONE_S2_AUTOTEST -ErrorAction SilentlyContinue
$here = $PSScriptRoot
$out = Join-Path $here 'out'
$data = Join-Path $out 'data'
$log = Join-Path $out 's3-autotest.log'
$drv = Join-Path $out 's3-driver.log'
New-Item -ItemType Directory -Force -Path $out | Out-Null
if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force }
Remove-Item -LiteralPath $log -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $drv -ErrorAction SilentlyContinue
$exe = Join-Path $here '..\..\target\debug\ehone-browser-3.exe' | Resolve-Path
function Log([string]$m) { Add-Content -LiteralPath $drv -Value $m; Write-Host $m }
$env:EHONE_S3_AUTOTEST = '1'
$env:EHONE_S3_AUTOTEST_LOG = $log
$env:EHONE_DATA_DIR = $data
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here
Log "driver: started pid=$($p.Id)"
if ($Simulate -eq 'early_exit') { Start-Sleep -Milliseconds 200; if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
$deadline = (Get-Date).AddSeconds(60)
while ((Get-Date) -lt $deadline) {
  if ((Test-Path $log) -and ((Get-Content -LiteralPath $log -Raw) -match 'S3_AUTOTEST_DONE')) { break }
  if ($p.HasExited) { break }
  Start-Sleep -Milliseconds 200
}
$raw = if (Test-Path $log) { Get-Content -LiteralPath $log -Raw } else { '' }
$problems = New-Object System.Collections.Generic.List[string]
if ($raw -notmatch 'S3_AUTOTEST_DONE') { $problems.Add('missing S3_AUTOTEST_DONE') }
$required = @('S3_AC13_AC','S3_AC14_AC','S3_AC15_AC','S3_AC16_AC','S3_AC17_AC','S3_AC18_AC','S3_AC19_AC','S3_AC20_AC')
foreach ($k in $required) { if ($raw -notmatch ("(?m)^" + [regex]::Escape($k) + "=true(\s|$)")) { $problems.Add("missing or false $k") } }
if ($Simulate -eq 'false_ac') { $problems.Add('SIMULATED false AC') }
if ($problems.Count -gt 0) {
  Log ("driver: FAIL problems=" + ($problems -join '; '))
  if ($raw) { Log ("driver: lastlog=" + (($raw -split "`n" | Select-Object -Last 5) -join ' | ')) }
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
  Start-Sleep -Milliseconds 500; exit 1
}
Log "driver: S3 ALL PASS required AC=true elapsed=$($sw.ElapsedMilliseconds)ms"
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Start-Sleep -Milliseconds 500
exit 0