# Ehone Browser 3.0 - S1 acceptance driver (pwsh) — fail-closed (report P1-1)
param([string]$Simulate = '')
Remove-Item Env:EHONE_S2_AUTOTEST -ErrorAction SilentlyContinue
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$out = Join-Path $here 'out'
$shots = Join-Path $out 'screenshots'
New-Item -ItemType Directory -Force -Path $out, $shots | Out-Null
$logp = Join-Path $out 's1-autotest.log'
$drvp = Join-Path $out 's1-driver.log'
Remove-Item -LiteralPath $logp -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $drvp -ErrorAction SilentlyContinue
Get-ChildItem -LiteralPath $shots -Filter 's1-0*.png' -ErrorAction SilentlyContinue | Remove-Item -Force
$exe = Join-Path $here '..\..\target\debug\ehone-browser-3.exe' | Resolve-Path
$data = Join-Path $out 'data'
if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force }
New-Item -ItemType Directory -Force -Path $data | Out-Null
$env:EHONE_DATA_DIR = $data
$env:EHONE_S1_AUTOTEST = '1'
$env:EHONE_S1_AUTOTEST_LOG = $logp

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
function Save-Screen([string]$path) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}
function Has([string]$needle) { (Test-Path $logp) -and ((Get-Content -LiteralPath $logp -Raw) -match [regex]::Escape($needle)) }
function Log([string]$m) { Add-Content -LiteralPath $drvp -Value $m; Write-Host $m }

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here
Log "driver: started pid=$($p.Id)"
if ($Simulate -eq 'early_exit') { Start-Sleep -Milliseconds 200; if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force } }

$checkpoints = @(
  @('STEP1_AFTER_5TABS', 's1-01-five-tabs.png'),
  @('STEP2_AFTER_SEARCH', 's1-02-omnibox-search.png'),
  @('STEP3_AFTER_P1', 's1-03-page1.png'),
  @('STEP4_AFTER_P2', 's1-04-page2.png')
)
$taken = @{}
$deadline = (Get-Date).AddSeconds(60)
while ((Get-Date) -lt $deadline) {
    foreach ($c in $checkpoints) {
        if (-not $taken[$c[0]] -and (Has $c[0])) { Start-Sleep -Milliseconds 250; Save-Screen (Join-Path $shots $c[1]); $taken[$c[0]] = $true; Log "driver: shot $($c[1]) at $($sw.ElapsedMilliseconds)ms" }
    }
    if (Has 'S1_AUTOTEST_DONE') { break }
    if ($p.HasExited) { break }
    Start-Sleep -Milliseconds 200
}
Start-Sleep -Milliseconds 300
Save-Screen (Join-Path $shots 's1-05-final.png')
$raw = if (Test-Path $logp) { Get-Content -LiteralPath $logp -Raw } else { '' }
if ($Simulate -eq 'ac05_missing') { $raw = (($raw -split "`n") | Where-Object { $_ -notmatch '^AC05_NEWWINDOW_AS_TAB=' }) -join "`n" }
if ($Simulate -eq 'ac05_false') { $raw = $raw -replace 'AC05_NEWWINDOW_AS_TAB=true', 'AC05_NEWWINDOW_AS_TAB=false' }
$problems = New-Object System.Collections.Generic.List[string]
if (-not (Has 'S1_AUTOTEST_DONE')) { $problems.Add('missing S1_AUTOTEST_DONE') }
$required = @('AC01_FIVE_TABS','AC02_TAB_SWITCH','AC03_ADDRESS_SEARCH','AC04_BACK_TO_P1','AC04_FORWARD_TO_P2','AC04_RELOAD_OK','AC01_CLOSE_COUNT_OK','AC05_NEWWINDOW_AS_TAB')
foreach ($k in $required) { if ($raw -notmatch ("(?m)^" + [regex]::Escape($k) + "=true(\s|$)")) { $problems.Add("missing or false $k") } }
$ac05lines = @(($raw -split "`n") | Where-Object { $_ -match '^AC05_NEWWINDOW_AS_TAB=' }); if ($ac05lines.Count -ne 1) { $problems.Add("AC05 line count=$($ac05lines.Count) (want exactly 1)") }
if ($Simulate -eq 'false_ac') { $problems.Add('SIMULATED false AC01_FIVE_TABS') }
if ($Simulate -eq 'missing_done') { $problems.Add('SIMULATED missing S1_AUTOTEST_DONE') }
if ($p.HasExited -and -not (Has 'S1_AUTOTEST_DONE')) { $problems.Add("process exited early code=$($p.ExitCode)") }
if ($problems.Count -gt 0) {
    Log ("driver: FAIL problems=" + ($problems -join '; '))
    if ($raw) { Log ("driver: lastlog=" + (($raw -split "`n" | Select-Object -Last 5) -join ' | ')) }
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    Start-Sleep -Milliseconds 500
    exit 1
}
Log "driver: ALL PASS required AC=true elapsed=$($sw.ElapsedMilliseconds)ms"
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Start-Sleep -Milliseconds 500
exit 0
