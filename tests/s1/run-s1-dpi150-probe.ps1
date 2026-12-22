# Ehone Browser 3.0 - 150% DPI regression probe (remaining-fixes #6)
# Sets display scale to 150% via DisplayConfigSetDeviceInfo, starts the app, measures
# the ehone-content-container child window vs the main client rect, resizes, re-measures,
# saves a screenshot, then restores the original scale in finally.
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$out = Join-Path $here 'out'
$shots = Join-Path $out 'screenshots'
New-Item -ItemType Directory -Force -Path $out, $shots | Out-Null
$log = Join-Path $out 's1-dpi150-probe.log'
$data = Join-Path $out 'data-dpi150'
if (Test-Path $data) { Remove-Item -LiteralPath $data -Recurse -Force }
New-Item -ItemType Directory -Force -Path $data | Out-Null
Set-Content -LiteralPath $log -Value ''
function Log([string]$m) { Add-Content -LiteralPath $log -Value $m; Write-Host $m }

$code = @"
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class Dpi150Probe {
  [StructLayout(LayoutKind.Sequential)] public struct LUID { public uint LowPart; public int HighPart; }
  [StructLayout(LayoutKind.Sequential)] public struct PATH_SOURCE_INFO { public LUID adapterId; public uint id; public uint modeInfoIdx; public uint statusFlags; }
  [StructLayout(LayoutKind.Sequential)] public struct RATIONAL { public uint num; public uint den; }
  [StructLayout(LayoutKind.Sequential)] public struct PATH_TARGET_INFO { public LUID adapterId; public uint id; public uint modeInfoIdx; public uint outputTechnology; public uint rotation; public uint scaling; public RATIONAL refreshRate; public uint scanLineOrdering; public int targetAvailable; public uint statusFlags; }
  [StructLayout(LayoutKind.Sequential)] public struct PATH_INFO { public PATH_SOURCE_INFO sourceInfo; public PATH_TARGET_INFO targetInfo; public uint flags; }
  [StructLayout(LayoutKind.Sequential)] public struct MODE_INFO { public uint infoType; public uint id; public LUID adapterId; public ulong u1; public ulong u2; public ulong u3; public ulong u4; }
  [StructLayout(LayoutKind.Sequential)] public struct DPI_SCALE_GET { public uint type; public uint size; public LUID adapterId; public uint id; public int minScaleRel; public int curScaleRel; public int maxScaleRel; }
  [StructLayout(LayoutKind.Sequential)] public struct DPI_SCALE_SET { public uint type; public uint size; public LUID adapterId; public uint id; public int scaleRel; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left; public int top; public int right; public int bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int x; public int y; }
  public delegate bool EnumChildProc(IntPtr hWnd, IntPtr lParam);

  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint flags, out uint numPath, out uint numMode);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint flags, ref uint numPath, [Out] PATH_INFO[] paths, ref uint numMode, [Out] MODE_INFO[] modes, IntPtr currentTopologyId);
  [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(ref DPI_SCALE_GET p);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(ref DPI_SCALE_SET p);
  [DllImport("shcore.dll")] static extern int GetScaleFactorForMonitor(IntPtr hmon, out uint scale);
  [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(POINT pt, uint flags);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumChildProc proc, IntPtr lparam);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hWnd, StringBuilder sb, int max);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hWnd, out RECT r);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hWnd, ref POINT p);
  [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr hWnd);
  [DllImport("user32.dll")] static extern bool MoveWindow(IntPtr hWnd, int x, int y, int w, int h, bool repaint);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr ctx);
  public static bool MakeAware() { SetThreadDpiAwarenessContext(new IntPtr(-4)); return true; }

  public static int CurRel() {
    uint np=0, nm=0; GetDisplayConfigBufferSizes(2, out np, out nm);
    var paths=new PATH_INFO[np]; var modes=new MODE_INFO[nm];
    QueryDisplayConfig(2, ref np, paths, ref nm, modes, IntPtr.Zero);
    var g=new DPI_SCALE_GET{type=0xFFFFFFFD,size=(uint)Marshal.SizeOf(typeof(DPI_SCALE_GET)),adapterId=paths[0].sourceInfo.adapterId,id=paths[0].sourceInfo.id};
    DisplayConfigGetDeviceInfo(ref g); return g.curScaleRel;
  }
  public static int SetRel(int rel) {
    uint np=0, nm=0; GetDisplayConfigBufferSizes(2, out np, out nm);
    var paths=new PATH_INFO[np]; var modes=new MODE_INFO[nm];
    QueryDisplayConfig(2, ref np, paths, ref nm, modes, IntPtr.Zero);
    var s=new DPI_SCALE_SET{type=0xFFFFFFFC,size=(uint)Marshal.SizeOf(typeof(DPI_SCALE_SET)),adapterId=paths[0].sourceInfo.adapterId,id=paths[0].sourceInfo.id,scaleRel=rel};
    return DisplayConfigSetDeviceInfo(ref s);
  }
  public static uint ScaleFactor() { uint sc; IntPtr h=MonitorFromPoint(new POINT{x=0,y=0},1); GetScaleFactorForMonitor(h, out sc); return sc; }
  public static IntPtr FindChild(IntPtr parent) {
    IntPtr found=IntPtr.Zero;
    EnumChildWindows(parent, (h,l) => { var sb=new StringBuilder(256); GetWindowTextW(h, sb, 256); if (sb.ToString()=="ehone-content-container") { found=h; return false; } return true; }, IntPtr.Zero);
    return found;
  }
  public static string Measure(IntPtr hwnd) {
    uint dpi=GetDpiForWindow(hwnd);
    RECT cr; GetClientRect(hwnd, out cr); int cw=cr.right-cr.left, ch=cr.bottom-cr.top;
    IntPtr c=FindChild(hwnd);
    if (c==IntPtr.Zero) return "dpi="+dpi+" client="+cw+"x"+ch+" child=NONE";
    RECT wr; GetWindowRect(c, out wr);
    POINT p=new POINT{x=0,y=0}; ClientToScreen(hwnd, ref p);
    int off=wr.top-p.y, cwid=wr.right-wr.left, chei=wr.bottom-wr.top;
    return "dpi="+dpi+" client="+cw+"x"+ch+" child="+cwid+"x"+chei+" topOffset="+off;
  }
  public static bool Move(IntPtr hwnd, int x, int y, int w, int h) { return MoveWindow(hwnd, x, y, w, h, true); }
  public static string WinRect(IntPtr hwnd) { RECT r; GetWindowRect(hwnd, out r); return (r.right-r.left)+"x"+(r.bottom-r.top); }
}
"@
Add-Type -TypeDefinition $code
[Dpi150Probe]::MakeAware() | Out-Null
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

function Shot([string]$path) {
  $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height
  $g=[System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size)
  $bmp.Save($path,[System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}

$orig=[Dpi150Probe]::CurRel()
$ok=$true
Log "DPI150_PROBE_BEGIN origScaleRel=$orig"
try {
  if ($orig -ne 2) { $r=[Dpi150Probe]::SetRel(2); Log "setScaleRel=2 ret=$r" }
  Start-Sleep -Seconds 2
  $sf=[Dpi150Probe]::ScaleFactor()
  Log "DPI150_SCALE_FACTOR=$sf curScaleRel=$([Dpi150Probe]::CurRel())"
  if ($sf -ne 150) { $ok=$false; Log 'DPI150_FAIL scale not 150' }

  $env:EHONE_DATA_DIR = $data
  $env:EHONE_S1_AUTOTEST = $null
  $env:EHONE_S2_AUTOTEST = $null
  $exe = Join-Path $here '..\..\target\debug\ehone-browser-3.exe' | Resolve-Path
  $p = Start-Process -FilePath $exe -PassThru -WorkingDirectory $here
  for ($i=0; $i -lt 150; $i++) { Start-Sleep -Milliseconds 200; $p.Refresh(); if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -eq 'Ehone Browser 3.0') { break } }
  $hwnd=$p.MainWindowHandle
  Log "DPI150_HWND=$hwnd title=$($p.MainWindowTitle)"
  for ($j=0; $j -lt 50; $j++) { if ([Dpi150Probe]::FindChild($hwnd) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 200 }
  Start-Sleep -Milliseconds 800

  $m1=[Dpi150Probe]::Measure($hwnd)
  Log "DPI150_AFTER_START $m1 winRect=$([Dpi150Probe]::WinRect($hwnd))"
  if ($m1 -notmatch 'dpi=144 ') { $ok=$false; Log 'DPI150_FAIL dpi != 144' }
  if ($m1 -notmatch 'topOffset=132') { $ok=$false; Log 'DPI150_FAIL topOffset != 132' }

  $r=[Dpi150Probe]::Move($hwnd, 100, 40, 1200, 800); Start-Sleep -Milliseconds 800
  $m2=[Dpi150Probe]::Measure($hwnd)
  Log "DPI150_AFTER_RESIZE_1 $m2 winRect=$([Dpi150Probe]::WinRect($hwnd)) moveRet=$r"
  if ($m2 -notmatch 'topOffset=132') { $ok=$false; Log 'DPI150_FAIL topOffset after resize1 != 132' }
  if ($m2 -match 'client=(\d+)x(\d+) child=(\d+)x(\d+) topOffset=(\d+)') { $cw=[int]$Matches[1]; $ch=[int]$Matches[2]; $cwid=[int]$Matches[3]; $chei=[int]$Matches[4]; if ($cwid -ne $cw -or $chei -ne ($ch-132)) { $ok=$false; Log "DPI150_FAIL size mismatch client=${cw}x${ch} child=${cwid}x${chei}" } } else { $ok=$false; Log 'DPI150_FAIL cannot parse measure2' }

  $r=[Dpi150Probe]::Move($hwnd, 120, 60, 1000, 700); Start-Sleep -Milliseconds 800
  $m3=[Dpi150Probe]::Measure($hwnd)
  Log "DPI150_AFTER_RESIZE_2 $m3 winRect=$([Dpi150Probe]::WinRect($hwnd)) moveRet=$r"
  if ($m3 -notmatch 'topOffset=132') { $ok=$false; Log 'DPI150_FAIL topOffset after resize2 != 132' }
  if ($m3 -match 'client=(\d+)x(\d+) child=(\d+)x(\d+) topOffset=(\d+)') { $cw=[int]$Matches[1]; $ch=[int]$Matches[2]; $cwid=[int]$Matches[3]; $chei=[int]$Matches[4]; if ($cwid -ne $cw -or $chei -ne ($ch-132)) { $ok=$false; Log "DPI150_FAIL size mismatch2 client=${cw}x${ch} child=${cwid}x${chei}" } } else { $ok=$false; Log 'DPI150_FAIL cannot parse measure3' }

  Start-Sleep -Milliseconds 300
  Shot (Join-Path $shots 's1-dpi150-probe.png')
  Log 'DPI150_SCREENSHOT=screenshots/s1-dpi150-probe.png'
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
} finally {
  if ($orig -ne 2) { [Dpi150Probe]::SetRel($orig) | Out-Null; Start-Sleep -Seconds 2 }
  Log "DPI150_RESTORED curScaleRel=$([Dpi150Probe]::CurRel()) scaleFactor=$([Dpi150Probe]::ScaleFactor())"
}
Log "DPI150_OK=$ok"
if ($ok) { exit 0 } else { exit 1 }