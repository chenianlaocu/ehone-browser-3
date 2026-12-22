# Ehone Browser 3.0 - S3 theme light/dark screenshot probe (7.5)
$ErrorActionPreference = 'Stop'
Remove-Item Env:EHONE_S1_AUTOTEST -ErrorAction SilentlyContinue
Remove-Item Env:EHONE_S2_AUTOTEST -ErrorAction SilentlyContinue
Remove-Item Env:EHONE_S3_AUTOTEST -ErrorAction SilentlyContinue
$here = $PSScriptRoot
$out = Join-Path $here 'out'
$shots = Join-Path $out 'screenshots'
New-Item -ItemType Directory -Force -Path $out, $shots | Out-Null
$drv = Join-Path $out 's3-theme-shots.log'
Set-Content -LiteralPath $drv -Value ''
function Log([string]$m) { Add-Content -LiteralPath $drv -Value $m; Write-Host $m }
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
function Shot([string]$path) {
  $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height
  $g=[System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size)
  $bmp.Save($path,[System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}
function MeanBrightness([string]$path) {
  $bmp=[System.Drawing.Bitmap]::FromFile($path); $sum=0.0; $n=0
  for($x=100;$x -lt $bmp.Width;$x+=80){ for($y=100;$y -lt $bmp.Height;$y+=80){ $c=$bmp.GetPixel($x,$y); $sum += ($c.R+$c.G+$c.B)/765.0; $n++ } }
  $bmp.Dispose(); if($n -gt 0){ [math]::Round($sum/$n,3) } else { 0 }
}
$exe = Join-Path $here '..\..\target\debug\ehone-browser-3.exe' | Resolve-Path
$results=@()
foreach($theme in 'light','dark'){
  $data = Join-Path $out "data-theme-$theme"
  if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force }
  $log = Join-Path $out "s3-theme-$theme.log"
  Remove-Item -LiteralPath $log -ErrorAction SilentlyContinue
  $env:EHONE_S3_THEME = $theme
  $env:EHONE_S3_AUTOTEST_LOG = $log
  $env:EHONE_S2_AUTOTEST_LOG = $log
  $env:EHONE_DATA_DIR = $data
  $p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -WorkingDirectory $here
  $deadline=(Get-Date).AddSeconds(30)
  while((Get-Date) -lt $deadline){
    if ((Test-Path $log) -and ((Get-Content -LiteralPath $log -Raw) -match 'S3_THEME_READY')) { break }
    if ($p.HasExited) { break }
    Start-Sleep -Milliseconds 200
  }
  Start-Sleep -Milliseconds 800
  $shot=Join-Path $shots "s3-theme-$theme.png"
  Shot $shot
  $mb=MeanBrightness $shot
  Log "S3_THEME_SHOT $theme path=$shot mb=$mb"
  $results += "$theme=$mb"
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
  Start-Sleep -Milliseconds 400
}
Remove-Item Env:EHONE_S3_THEME -ErrorAction SilentlyContinue
Log ("S3_THEME_SHOTS_DONE " + ($results -join ' '))
exit 0