# Ehone Browser 3.0 - S1 acceptance driver (pwsh)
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

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here
"driver: started pid=$($p.Id)" | Tee-Object -FilePath $drvp -Append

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
        if (-not $taken[$c[0]] -and (Has $c[0])) { Start-Sleep -Milliseconds 250; Save-Screen (Join-Path $shots $c[1]); $taken[$c[0]] = $true; "driver: shot $($c[1]) at $($sw.ElapsedMilliseconds)ms" | Tee-Object -FilePath $drvp -Append }
    }
    if (Has 'S1_AUTOTEST_DONE') { break }
    if ($p.HasExited) { break }
    Start-Sleep -Milliseconds 200
}
Start-Sleep -Milliseconds 300
Save-Screen (Join-Path $shots 's1-05-final.png')
"driver: done seen=$(Has 'S1_AUTOTEST_DONE') elapsed=$($sw.ElapsedMilliseconds)ms exited=$($p.HasExited)" | Tee-Object -FilePath $drvp -Append
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
"driver: exit" | Tee-Object -FilePath $drvp -Append
