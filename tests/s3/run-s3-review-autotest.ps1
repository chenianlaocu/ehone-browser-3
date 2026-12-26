# Ehone Browser 3.0 - S3 review real WebView2 bridge autotest (fail-closed)
param()
$ErrorActionPreference = 'Stop'
Remove-Item Env:EHONE_S1_AUTOTEST -ErrorAction SilentlyContinue
Remove-Item Env:EHONE_S2_AUTOTEST -ErrorAction SilentlyContinue
Remove-Item Env:EHONE_S3_AUTOTEST -ErrorAction SilentlyContinue
Remove-Item Env:EHONE_S3_THEME -ErrorAction SilentlyContinue
$here = $PSScriptRoot
$out = Join-Path $here 'out'
$data = Join-Path $out 'data-review'
$udf = Join-Path $out 'data-review-udf'
$log = Join-Path $out 's3-review-autotest.log'
New-Item -ItemType Directory -Force -Path $out | Out-Null
if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force }
if (Test-Path $udf) { Remove-Item -LiteralPath $udf -Recurse -Force }
Get-ChildItem -LiteralPath $out -Directory -Filter 'Private-session-*' -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction SilentlyContinue }
Remove-Item -LiteralPath $log -ErrorAction SilentlyContinue
$exe = Join-Path $here '..\..\target\debug\ehone-browser-3.exe' | Resolve-Path
$env:EHONE_REVIEW_AUTOTEST = '1'
$env:EHONE_REVIEW_AUTOTEST_LOG = $log
$env:EHONE_DATA_DIR = $data
$env:EHONE_WEBVIEW2_UDF = $udf
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here -RedirectStandardError (Join-Path $out 's3-review-stderr.log') -RedirectStandardOutput (Join-Path $out 's3-review-stdout.log')
Write-Host "driver: started pid=$($p.Id)"
$deadline = (Get-Date).AddSeconds(75)
while ((Get-Date) -lt $deadline) {
  if ((Test-Path $log) -and ((Get-Content -LiteralPath $log -Raw) -match 'REVIEW_AUTOTEST_DONE')) { break }
  if ($p.HasExited) { break }
  Start-Sleep -Milliseconds 200
}
$raw = if (Test-Path $log) { Get-Content -LiteralPath $log -Raw } else { '' }
$problems = New-Object System.Collections.Generic.List[string]
if ($raw -notmatch 'REVIEW_AUTOTEST_DONE') { $problems.Add('missing REVIEW_AUTOTEST_DONE') }
$required = @(
  'REVIEW_PAGE_LOADED','REVIEW_NATIVE_FIND','REVIEW_ZOOM_APPLY','REVIEW_MUTE',
  'REVIEW_FIND_INSENSITIVE','REVIEW_FIND_CASE','REVIEW_FIND_STOP','REVIEW_PRIVATE_UDF',
  'REVIEW_DUP_INHERIT','REVIEW_REOPEN_INHERIT','REVIEW_SESSION','REVIEW_PRIVATE_HISTORY','REVIEW_PRIVATE_HISTORY_AFTER_NORMAL','REVIEW_CLEAR_CACHE_ONLY','REVIEW_CLEAR_COOKIES_ONLY','REVIEW_CLEAR_BOTH','REVIEW_CLEAR_HISTORY_DOWNLOADS_ONLY'
)
foreach ($k in $required) {
  if ($raw -notmatch ("(?m)^" + [regex]::Escape($k) + "=true(\s|$)")) { $problems.Add("missing or false $k") }
}
if ($raw -notmatch 'REVIEW_FIND_NEXT_CMD=Ok\(\(\)\)') { $problems.Add('find_next did not succeed') }
if ($raw -notmatch 'REVIEW_FIND_PREV_CMD=Ok\(\(\)\)') { $problems.Add('find_prev did not succeed') }
if ($raw -notmatch 'REVIEW_FIND_NEXT_RESULT last=Some\(\(\d+, \d+, 5\)\)') { $problems.Add('find_next did not report total 5') }
if ($raw -notmatch 'REVIEW_FIND_PREV_RESULT last=Some\(\(\d+, \d+, 5\)\)') { $problems.Add('find_prev did not report total 5') }
if ($raw -notmatch 'REVIEW_FIND_WRAP_RESULT idx=4 last=Some\(\(\d+, 1, 5\)\)') { $problems.Add('find_next did not wrap from last match to first') }
if ($problems.Count -gt 0) {
  Write-Host ("driver: FAIL problems=" + ($problems -join '; '))
  if ($raw) { Write-Host ("driver: lastlog=" + (($raw -split "`n" | Select-Object -Last 12) -join ' | ')) }
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
  Start-Sleep -Milliseconds 500; exit 1
}
Write-Host "driver: S3 REVIEW ALL PASS elapsed=$($sw.ElapsedMilliseconds)ms"
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Start-Sleep -Milliseconds 1500
Get-ChildItem -LiteralPath $out -Directory -Filter 'Private-session-*' -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction SilentlyContinue }
exit 0
