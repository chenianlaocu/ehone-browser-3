# S0 验证记录（命令 + 真实输出）

日期 2026-12-21。所有命令在 `D:\Code\ehone-browser-3` 下由本机执行。输出为原文摘录（时间戳/pid 为本次运行值）。

## A. 只读文件未改动（开始/结束同一 SHA-256）

```powershell
Get-FileHash 'D:\Documents\Playground\ehone-browser\docs\TAURI2_WEBVIEW2_REWRITE_GUIDE.md' -Algorithm SHA256
Get-FileHash 'D:\Code\Python\py浏览器\ProjectBrim.py' -Algorithm SHA256
Get-FileHash 'D:\NDM_Down\Lframe.css' -Algorithm SHA256
```

```
0A8CFC7231D08CA45D45A3BE37C0828335690064862B43318A97F2CA688CBDE4  TAURI2_WEBVIEW2_REWRITE_GUIDE.md
061697203AFAF19A5B868AC67030BE088AA62BC871C9C03185830F8857C3A88D  ProjectBrim.py
A78F1E3D8EC137540FC1386F198809B8B2DCD734951D108D1591A91015FF7890  Lframe.css
```

LastWriteTime 分别 2026-12-21 23:12:13 / 2026-08-01 14:27:10 / 2026-12-21 23:10:51（与开始时一致，未被写）。

## B. CSS 提取（3 个）+ 设计基线副本

```powershell
python work\extract_css.py
```

```
LFRAME_NG_v3.0.3.css: assignment line 110, chars 8909, bytes 9236, sha256 199BD05BB6FA7A9D05F44405B9B8B4922C935E0744E3DD7A346B5728387A7AEB
EHONE_PAGES_v2.0.2.css: assignment line 1552, chars 5303, bytes 5303, sha256 E17C50964BD5482F2CD06209A26E4A32D9A85712782B3F1F7F6FEC314260BC23
EHONE_NEWTAB_v2.0.2.css: assignment line 2612, chars 2743, bytes 2743, sha256 2F115EE9550A16D04B47B6FC9E1E3F54B76383FB2CACAF53BA97CD2FC5E45C72
LFRAME_v3.1.0.css: bytes 19547, sha256 A78F1E3D8EC137540FC1386F198809B8B2DCD734951D108D1591A91015FF7890
```

与指南头部所载 hash 全部一致（v3.0.3 199b...、PAGE e17c...、NEWTAB 2f11...、v3.1.0 A78F...）。

## C. 构建

```powershell
cargo build -p wv2-spike
```

```
   Compiling wv2-spike v0.1.0 (D:\Code\ehone-browser-3\spikes\wv2-spike)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.80s
```

（首次：failed 修 `icons/icon.ico` 后成功；上面是最终一次。）

## D. 运行 S0 spike（driver）

```powershell
pwsh -NoProfile -File D:\Code\ehone-browser-3\spikes\wv2-spike\run\run-spike.ps1
```

```
driver: started pid=5008 exe=D:\Code\ehone-browser-3\target\debug\wv2-spike.exe
driver: ready.flag after 12637ms
driver: shot 01 at 15766ms
driver: shot 02 at 17838ms
driver: shot 03 at 20909ms
driver: exited=True code=0 total=32591ms
driver: files in run:
```

## E. `spikes/wv2-spike/run/logs/spike.log` 关键行（真实）

```
[+   735ms] RUNTIME_VERSION 159.0.4402.72
[+   586ms] MAIN_CLIENT 1750x1125
[+   594ms] CONTENT_CONTAINER_HWND 0x2313B0 class=Static
[+  1007ms] CONTENT_CONTROLLER_READY
[+  1059ms] SUBSCRIBE DownloadStarting (ICoreWebView2_4) ok=true
[+  1060ms] SUBSCRIBE PermissionRequested ok=true
[+  6281ms] EVENT PermissionRequested: kind=3 uri="file:///"
[+  6282ms] EVENT PermissionRequested: GetDeferral OK -> handler returns WITHOUT answering (deferred)
[+  6372ms] EVENT DownloadStarting: default_result_file_path="D:\\NDM_Down\\ehone-s0-spike-download.txt"
[+  6374ms] EVENT DownloadStarting: SetResultFilePath ok=true SetHandled(true) ok=true SetCancel(false) ok=true
[+  6846ms] EVENT DownloadOperation.StateChanged: state=2 (COMPLETED) bytes=49 total=49
[+  6846ms] DOWNLOAD_COMPLETED_FILE_EXISTS=true path="D:\\Code\\ehone-browser-3\\spikes\\wv2-spike\\run\\downloads\\ehone-s0-spike-download.txt" bytes=49
[+ 10830ms] COOKIE_COUNTS initial: default=Some(0) private=Some(0)
[+ 10831ms] COOKIE_AFTER_DEFAULT_SET counts default=Some(1) private=Some(0) default_names=["ehone_public"] private_names=[]
[+ 10832ms] COOKIE_NAMES_FINAL default=["ehone_public"] private=["ehone_private"]
[+ 10832ms] COOKIE_ISOLATION_VERDICT default_has_private_cookie=false private_has_public_cookie=false
[+ 12105ms] PRIVATE_UDF_DELETE_ATTEMPT ok=true exists_after=false
[+ 12177ms] OVERLAY_CREATED hwnd=0x2D1E32 pos=(450, 305) size=640x240
[+ 12178ms] FOCUS_BEFORE_CONTENT_MOVEFOCUS main_is_focused=Ok(false)
[+ 12225ms] FOCUS_AFTER_CONTENT_MOVEFOCUS main_is_focused=Ok(true) foreground_hwnd=0xD31ACA foreground_is_main=true class="Tauri Window"
[+ 12226ms] CHILD[0] hwnd=0x2313B0 class="Static" rect=(159,241,1909,1238)
[+ 12227ms] CHILD[1] hwnd=0xB182A class="WRY_WEBVIEW" rect=(159,113,1909,1238)
[+ 12228ms] SETUP_OK
[+ 12229ms] EVENT PermissionRequested: deferred answer after 1500ms -> SetState(ALLOW) ok=true SetHandled(true) ok=true Deferral.Complete() ok=true
[+ 16313ms] EVENT DocumentTitleChanged: "S0-GEO-ALLOWED"
[+ 32228ms] AUTO_EXIT after 20s
```

## F. 落盘/截图校验

```powershell
Get-ChildItem D:\Code\ehone-browser-3\spikes\wv2-spike\run\downloads
  ehone-s0-spike-download.txt      49
Get-Content ...\downloads\ehone-s0-spike-download.txt
  EHONE S0 WebView2 DownloadStarting spike payload
Get-ChildItem ...\run\screenshots
  s0-spike-01-ready.png   789576
  s0-spike-02-actions.png 398197
  s0-spike-03-late.png    398197
```

view_image 观察：01 = 白色 chrome 顶栏 → 深蓝 content → 橙色 OVERLAY POPUP 盖在 content 上；02 = `geo: SUCCESS 26.09...`（permission SetState(ALLOW) 生效后的 JS 回调），`S0-GEO-ALLOWED` 也记于日志。

## G. 安全边界自检（S0 基线）

- `withGlobalTauri: false`（spike tauri.conf.json）。
- CSP：`default-src 'self'`（spike 局部 `style-src 'unsafe-inline'`）。
- capability 只有 `windows: ["main"]`，`permissions: []`（无 IPC）。
- spike 没有 127.0.0.1 HTTP server（无任何监听代码；只 file:// 页面）。
- 远程 content 用直接 CoreWebView2Controller：设置 `IsWebMessageEnabled=false`、`AreHostObjectsAllowed=false`、`AreDefaultContextMenusEnabled=false`。
- private UDF 独立 + 退出删（见 E `PRIVATE_UDF_DELETE_ATTEMPT ok=true exists_after=false`）。

## H. Git

- 本地仓库：`D:\Code\ehone-browser-3\.git`，分支 main；remote origin = https://github.com/chenianlaocu/ehone-browser-3 (private)

```
cb64d7c chore: ignore generated tauri schema output
97aa3be S0: include src-tauri shell in workspace + icon; cargo check passes
18bd12a docs: record GitHub remote for the S0 repo
464262d S0: ADR-001 (direct WebView2 COM) + spike report + verification evidence
e752889 S0: add wv2-spike - Tauri main window + direct CoreWebView2 content controller + overlay popup
eb2390b S0: bootstrap ehone-browser-3 workspace skeleton, docs, CSS baseline
```

- Remote: https://github.com/chenianlaocu/ehone-browser-3 (private); branch main -> origin/main


## I. workspace 空壳 check

```powershell
cargo check -p ehone-core -p ehone-engine
# Finished `dev` profile ... in 10.55s
cargo check -p ehone-browser-3
# Finished `dev` profile ... in 36.96s
```
