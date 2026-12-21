# S0 WebView2 能力 Spike 报告

- 日期：2026-12-21
- 机器：Windows x64（当前开发机），WebView2 Runtime **159.0.4402.72**（`GetAvailableCoreWebView2BrowserVersionString` 实测，日志 `[+735ms] RUNTIME_VERSION 159.0.4402.72`）
- 工具链：rustc 1.97.1 (8bab26f4f 2026-07-14) · Tauri 2.13.1 · webview2-com 0.39.1 · windows 0.62.2 · Node 24.20.0
- 程序：`spikes/wv2-spike`（可运行的 Tauri 2 程序，S0 专用，**无业务功能**）
- 日志：`spikes/wv2-spike/run/logs/spike.log`（3625 bytes）；驱动：`run/logs/driver.log`
- 截图：`run/screenshots/s0-spike-01-ready.png` / `-02-actions.png` / `-03-late.png`

## 1. Spike 结构（与 gate 原文逐项对应）

```
Tauri 主窗口 (HWND 0xD31ACA) ── 主 Tauri webview: wry 管理的 WebView2（chrome 语境，本地 ui/index.html）
 ├─ child[0] Static container 0x2313B0（我们自己 CreateWindowExW，WS_CHILD|WS_VISIBLE|WS_CLIPCHILDREN）
 │    └─ CoreWebView2Controller #1 = CONTENT controller（default environment → default-udf）
 ├─ child[1] WRY_WEBVIEW 0xB182A（主 Tauri webview）
 └─ WS_POPUP 窗口 0x2D1E32（WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE|WS_EX_TOPMOST，owner=main）
      └─ CoreWebView2Controller #2 = OVERLAY popup（default environment，同一 env 多 controller 合法）
独立 CoreWebView2Environment #2 = private（private-udf-5008）+ 隐藏 controller #3（仅 UDF 隔离测试）
```

## 2. 逐 API 的 runtime 与结果

| 能力 / API | 结果（本机 159.0.4402.72） | 日志证据（`run/logs/spike.log`） |
|---|---|---|
| `GetAvailableCoreWebView2BrowserVersionString` | 159.0.4402.72 | `[+735ms] RUNTIME_VERSION 159.0.4402.72` |
| `CreateCoreWebView2EnvironmentWithOptions` + UDF | OK 默认 env；重新 create 也 OK | `ENV_DEFAULT_READY udf=...default-udf`、`ENV_PRIVATE_READY udf=...private-udf-5008` |
| `CreateCoreWebView2Controller(hwnd)` on child-HWND container | OK，`SetBounds` 于 client 1750x997；`SetIsVisible(true)` | `CONTENT_CONTROLLER_READY`、`CONTENT_CONTROLLER_VISIBLE bounds=client(1750x997)` |
| `DocumentTitleChanged` | OK（文件页 -> "S0-CONTENT-LOADED" -> "S0-GEO-ALLOWED"） | `EVENT DocumentTitleChanged: "S0-CONTENT-LOADED"`、`... "S0-GEO-ALLOWED"` |
| `NavigationCompleted` | isSuccess=true webErrorStatus=0 | `EVENT NavigationCompleted: isSuccess=true webErrorStatus=0` |
| `DownloadStarting`（**ICoreWebView2_4 cast**） | OK（见 §3） | `SUBSCRIBE DownloadStarting (ICoreWebView2_4) ok=true`、`EVENT DownloadStarting: ...` |
| `PermissionRequested` + `GetDeferral`（**deferral**） | OK（见 §4） | `EVENT PermissionRequested: kind=3 uri="file:///"`、`GetDeferral OK -> handler returns WITHOUT answering (deferred)` |
| 独立 UDF（private env） | OK（见 §5） | `UDF_STATS default_files=120 default_bytes=2681836 private_files=75 private_bytes=1623460` |
| `CookieManager`（ICoreWebView2_2 cast）+ `GetCookies` | OK（per-env 隔离） | `COOKIE_AFTER_DEFAULT_SET ... default=Some(1) private=Some(0) ...`；`COOKIE_NAMES_FINAL default=["ehone_public"] private=["ehone_private"]` |
| `MoveFocus(PROGRAMMATIC)` / 焦点 | main_is_focused: false → true；foreground=main | `FOCUS_BEFORE_CONTENT_MOVEFOCUS main_is_focused=Ok(false)` → `FOCUS_AFTER... main_is_focused=Ok(true) ... foreground_is_main=true` |
| z-order（child HWND 列举） | child[0]=我们的 Static container，child[1]=WRY_WEBVIEW → container 在顶层 | `CHILD[0] hwnd=0x2313B0 class="Static" rect=(159,241,1909,1238)`；`CHILD[1] hwnd=0xB182A class="WRY_WEBVIEW" ...` |
| overlay WS_POPUP + own controller | OK；WS_EX_TOPMOST 在 content 之上（截图） | `OVERLAY_CREATED hwnd=0x2D1E32 pos=(450, 305) size=640x240`、`OVERLAY_IS_TOPMOST_WINDOW yes` |
| private UDF 退出删除 | `remove_dir_all` ok，exists_after=false | `PRIVATE_UDF_DELETE_ATTEMPT ok=true exists_after=false` |

## 3. DownloadStarting 细节（实测）

1. 页面 `spike-page.html` load 后 600ms 自动点击 `<a download>`（blob:）。
2. `DownloadStarting` 事件触发（在 `ICoreWebView2_4` 上；`content_wv.cast::<ICoreWebView2_4>()` 成功后才 `add_DownloadStarting`）。
   日志原文：`EVENT DownloadStarting: default_result_file_path="D:\\NDM_Down\\ehone-s0-spike-download.txt"`
3. 处理：`SetResultFilePath("D:\Code\ehone-browser-3\spikes\wv2-spike\run\downloads\ehone-s0-spike-download.txt")`、`SetHandled(true)`、`SetCancel(false)`。三项 ok=true。
4. `DownloadOperation.add_StateChanged` / `add_BytesReceivedChanged` 均订阅成功（ok=true）。
5. `EVENT DownloadOperation.StateChanged: state=2 (COMPLETED) bytes=49 total=49` → `DOWNLOAD_COMPLETED_FILE_EXISTS=true ... bytes=49`。
   落盘校验：`downloads/ehone-s0-spike-download.txt` 49 bytes，内容 = `EHONE S0 WebView2 DownloadStarting spike payload\n`。
6. 结论：`SetResultFilePath` 生效（不被默认下载路径 `D:\NDM_Down` 抢走），`SetHandled(true)` 能压掉 WebView2 自带下载 UI（本 spike 未画 UI，只记录状态），StateChanged 在 runtime 159 上正常触发。

## 4. PermissionRequested deferral 细节（实测）

1. 页面 load 后 1400ms 调 `navigator.geolocation.getCurrentPosition(...)`。
2. 事件：`EVENT PermissionRequested: kind=3 uri="file:///"`（kind 3 = GEOLOCATION）。
3. 处理：`args.GetDeferral()` 成功（`GetDeferral OK -> handler returns WITHOUT answering (deferred)`）；把 args+deferral 存到 pending；
   **未立即 SetState**（测试真实 deferral）。`args.cast::<ICoreWebView2PermissionRequestedEventArgs2>().SetHandled(true)` / `EventArgs3.SetSavesInProfile(false)` 可用。
4. 1500ms 后（由 `AppHandle::run_on_main_thread` 回主线程执行）：
   `EVENT PermissionRequested: deferred answer after 1500ms -> SetState(ALLOW) ok=true SetHandled(true) ok=true Deferral.Complete() ok=true`
5. 结果：`EVENT DocumentTitleChanged: "S0-GEO-ALLOWED"`（页面 JS 的 success 回调执行 → 证明 SetState(ALLOW)+Complete 生效）；截图 02 的 `geo: SUCCESS 26.09...`。
6. 注：因为 setup 阶段还在做其它同步工作，真正的回答发生在事件后 ~6s 才回到 loop（`[+6281ms]` 事件 → `[+12229ms]` 回答）；这证明 deferral 可以跨事件循环持有，代码路径正确。生产实现须保证回答前不阻塞 UI，见 §7。

## 5. Private UDF 细节（实测）

- 两个 `CoreWebView2Environment`：`default-udf`（content/overlay 用）与 `private-udf-5008`（`private-udf-<pid>`，独立路径）。
- `UDF_STATS default_files=120 default_bytes=2681836 private_files=75 private_bytes=1623460` → 两个 UDF 均由 WebView2 真实创建（EBWebView）。
- Cookie 隔离（ICoreWebView2_2 CookieManager）：
  - 初始 default=0 private=0
  - 只在 default 设 `ehone_public` → default=1，private=0，`default_names=["ehone_public"] private_names=[]`
  - 再在 private 设 `ehone_private` → `COOKIE_NAMES_FINAL default=["ehone_public"] private=["ehone_private"]`
  - `COOKIE_ISOLATION_VERDICT default_has_private_cookie=false private_has_public_cookie=false`（互不可见 = 隔离成功）
- 关闭 private controller + drop env 后 `PRIVATE_UDF_DELETE_ATTEMPT ok=true exists_after=false` → 退出删 UDF 可行。

## 6. 三重 z-order / 焦点 / resize 真实见证

- 截图 01（`s0-spike-01-ready.png`）：Tauri 白色 chrome 顶部（主 Tauri webview）+ 深蓝 content（controller #1 覆盖内容区）+ 橙色 OVERLAY POPUP（WS_POPUP 窗口）压在 content 上；overlay 完全在 content 之上（没被 content controller 遮住）。
- 截图 02：`geo: SUCCESS ...`（permission ALLOW 后 JS 回调结果）。
- `CHILD[0]` 是 container，`CHILD[1]` 是 WRY_WEBVIEW（说明容器在 z 序顶，成功盖住内容区，而 top 128px 未被盖 → chrome 可见）。详见 §2。
- 焦点：`FOCUS_BEFORE_CONTENT_MOVEFOCUS main_is_focused=Ok(false)` → `content_ctrl.MoveFocus(PROGRAMMATIC)` → `FOCUS_AFTER... main_is_focused=Ok(true) foreground_hwnd=0xD31ACA foreground_is_main=true class="Tauri Window"`。
- DPI：本机 100%，`MAIN_CLIENT 1750x1125`（窗口配置 1400x900 → 实际被系统 DPI 缩放？记录原值）。125/150% 未测（S1 再收敛）→ 见 §8。
- 边界：container 的 rect 坐标来自 `GetClientRect`（物理像素），窗口 resize 时需重算（S1）。

## 7. 在 spike 里观察到的坑（必须带进 S1）

1. Tauri `setup` 内 `wait_for_async_operation` 会自泵消息（GetMessageA/DispatchMessageA）；但长时间阻塞会让之后事件排队，本次 deferred 回答被拖到 setup 结束才执行。生产上所有异步回调链只走事件循环，不要在 setup 里长阻塞。
2. `ICoreWebView2::add_DownloadStarting` 不在 base 接口上：要 `cast::<ICoreWebView2_4>()`；`CookieManager` 要 `cast::<ICoreWebView2_2>()`；`SetHandled` 在 `ICoreWebView2PermissionRequestedEventArgs2`，`SetSavesInProfile` 在 `...EventArgs3`。这就是 RuntimeCaps「能 QueryInterface 就 try」的实际。
3. `ICoreWebView2Settings` 没有 `SetUserAgent` → 需要 `cast::<ICoreWebView2Settings2>()`。
4. `tauri-build` 需要 `icons/icon.ico` 才过（用 `D:\Code\Python\py浏览器\icon.ico` 的副本）。
5. `GetFocus` 不在 windows 0.62 的启用 feature（wildcard 无此函数）→ 用 `GetForegroundWindow` + `Tauri is_focused`; 若需要准确 subclass，S1 用 `GetGUIThreadInfo`。
6. 事件回调里不要 `borrow_mut` 跨 COM 调用；本次用 thread_local + 立即 take 处理。
7. `tracing` 在主线程的 `run_on_main_thread` 在 Tauri 2.13 可用于把 deferred answer 拉回 UI 线程（本 spike 实际用了）。

## 8. 最低 Runtime（S0 结论）

- 本机实测版本：**WebView2 Runtime 159.0.4402.72**（`GetAvailableCoreWebView2BrowserVersionString`）。
- 官方文档（Release notes for the WebView2 Runtime）：要加载 WebView2，最低 Edge/WebView2 Runtime = **86.0.616.0**。
- 官方 API 文档：`ICoreWebView2_4`（`add_DownloadStarting`）Introduced WebView2 Win32 **1.0.902.49**；同版 SDK 发行说明写明「此 SDK 发行版需要 WebView2 运行时 92.0.902.49 或更高版本」。
  → **S0 的 API 集合要求 Runtime ≥ 92.0.902.49**。本 gate 把 min Runtime 定为 92.0.902.49；启动门禁用 `GetAvailableCoreWebView2BrowserVersionString` 比较，之后每个新 API 仍用 QueryInterface（RuntimeCaps）门控，不按版本号硬编码（指南 §4.11）。
- 限制（必须标为未验证）：本机只装了 159.0.4402.72，**没有** 92.x 实机回测。该 floor 来自官方文档的 API 引入 build 推论，不是实测；S1 需找低版本机复测，否则以 RuntimeCaps 为准。
- 参考链接：https://learn.microsoft.com/microsoft-edge/webview2/reference/win32/icorewebview2_4 , https://learn.microsoft.com/microsoft-edge/webview2/release-notes/runtime/ , https://learn.microsoft.com/microsoft-edge/webview2/release-notes/sdk/1-0-902-49

## 9. 明确不在本 S0 范围（留给 S1+）

NewWindowRequested、ProcessFailed/crash、ServerCertificateErrorDetected、ContextMenuRequested、AcceleratorKeyPressed、ClearBrowsingDataAsync、CapturePreviewAsync/PrintToPdfAsync、TrySuspendAsync、WebResourceRequested —— 未在本轮 spike 测（不在 S0 gate 的枚举内），不能当“已验证”。

## 10. 复现

```powershell
cd D:\Code\ehone-browser-3
cargo build -p wv2-spike    # 已缓存，dev 构建 ~5s（首次全依赖编译 ~45s）
pwsh -NoProfile -File .\spikes\wv2-spike\run\run-spike.ps1
Get-Content .\spikes\wv2-spike\run\logs\spike.log
```

exit code 0（driver 记录 `driver: exited=True code=0 total=32591ms`）。
