# Ehone Browser 3.0 - S0 WebView2 spike driver (Windows PowerShell 7 / pwsh)
# Usage: pwsh -File D:\Code\ehone-browser-3\spikes\wv2-spike\run\run-spike.ps1
$ErrorActionPreference = 'Stop'
$run = $PSScriptRoot
$exe = Join-Path $run '..\..\..\target\debug\wv2-spike.exe' | Resolve-Path
$shots = Join-Path $run 'screenshots'
$logs = Join-Path $run 'logs'
New-Item -ItemType Directory -Force -Path $shots, $logs, (Join-Path $run 'downloads') | Out-Null

# clean previous run state (strictly inside this run dir)
Get-ChildItem -LiteralPath $run -Directory | Where-Object { $_.Name -like 'private-udf-*' -or $_.Name -eq 'default-udf' } | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Recurse -Force }
foreach ($f in @('ready.flag', 'logs\spike.log', 'logs\driver.log', 'downloads\ehone-s0-spike-download.txt')) {
    $fp = Join-Path $run $f
    if (Test-Path -LiteralPath $fp) { Remove-Item -LiteralPath $fp -Force }
}

$env:EHONE_SPIKE_OUT = $run
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
function Save-Screen([string]$path) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $run
"driver: started pid=$($p.Id) exe=$exe" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append

$deadline = (Get-Date).AddSeconds(120)
while (-not (Test-Path (Join-Path $run 'ready.flag'))) {
    if ($p.HasExited) { "driver: process exited before ready, code=$($p.ExitCode)" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append; break }
    if ((Get-Date) -gt $deadline) { "driver: timeout waiting for ready.flag" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append; break }
    Start-Sleep -Milliseconds 200
}

if (Test-Path (Join-Path $run 'ready.flag')) {
    "driver: ready.flag after $($sw.ElapsedMilliseconds)ms" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append
    Start-Sleep -Seconds 3
    Save-Screen (Join-Path $shots 's0-spike-01-ready.png'); "driver: shot 01 at $($sw.ElapsedMilliseconds)ms" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append
    Start-Sleep -Seconds 2
    Save-Screen (Join-Path $shots 's0-spike-02-actions.png'); "driver: shot 02 at $($sw.ElapsedMilliseconds)ms" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append
    Start-Sleep -Seconds 3
    Save-Screen (Join-Path $shots 's0-spike-03-late.png'); "driver: shot 03 at $($sw.ElapsedMilliseconds)ms" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append
}

if (-not $p.HasExited) { $p.WaitForExit(90000) | Out-Null }
"driver: exited=$($p.HasExited) code=$(if($p.HasExited){$p.ExitCode}else{'TIMEOUT'}) total=$($sw.ElapsedMilliseconds)ms" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append
if (-not $p.HasExited) { try { $p.Kill() } catch {} }

"driver: files in run:" | Tee-Object -FilePath (Join-Path $logs 'driver.log') -Append
Get-ChildItem -LiteralPath $run -Recurse -File | ForEach-Object { $_.FullName.Substring($run.Length+1) } | Out-File -FilePath (Join-Path $logs 'run-files.txt') -Encoding utf8
