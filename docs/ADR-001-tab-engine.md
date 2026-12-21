# ADR-001 — Tab 内容层承载：Tauri child webview (A) vs 直接 WebView2 COM (B)

- 编号：ADR-001
- 日期：2026-12-21
- 状态：**Accepted（S0 gate）**
- 作者：Ehone Browser 3.0 主程
- 依据：`TAURI2_WEBVIEW2_REWRITE_GUIDE.md` §3.3（内容层两种路线）、§3.2（线程模型）、§4（WebView2 深度集成）、§9 S0
- 证据：`docs/S0-SPIKE-REPORT.md`、`spikes/wv2-spike/run/logs/spike.log`、`spikes/wv2-spike/run/screenshots/*.png`

## 背景

Tauri 2 的“主 WebView2”只应承载本地打包的 chrome/内部页（唯一可信 UI 上下文）。每个网页标签必须有独立的 WebView2 controller。
在开始写任何业务功能前（S0），需要先决定「内容层的 tab 用什么承载」，这是全项目最大的架构风险（指南 §3.3 原话）。

## 候选

### 方案 A — Tauri `unstable` child webview

`tauri = { features=["unstable"] }`，`Window::add_child(WebviewBuilder, pos, size)`，每 tab 一个 child。

- 优点：集成快，原型在用；Tauri 帮忙创建/销毁。
- 致命缺点（逐条对照指南 §3.3 / §4）：
  - API 标 unstable；
  - **拿不到独立的 `CoreWebView2Environment`** → 无法做真私密 UDF（F25）；
  - DownloadStarting / PermissionRequested deferral / NewWindowRequested / ProcessFailed 等事件要在 `with_webview` 下沉，能力不完整；
  - z-order 与 native overlay 不好控；
  - 跨平台行为不同（macOS WKWebView / Linux WebKitGTK）。

### 方案 B — Tauri 窗口壳 + 直接 WebView2 COM

取 Tauri 窗口 `HWND`；在内容区建子 HWND 容器（STATIC, WS_CHILD|WS_CLIPCHILDREN|WS_VISIBLE）；
`CreateCoreWebView2EnvironmentWithOptions` + `CreateCoreWebView2Controller` 每 tab 一个；`SetBounds` / `SetIsVisible`。

- 优点：拿到全部 CoreWebView2 API（独立 Environment/Profile/Cookie/权限/下载/DevTools/脚本注入/挂起）；可做独立私密 UDF。
- 代价：`webview2-com` + `windows` unsafe 代码集中；自己做 controller 生命周期；COM STA 线程纪律。

## 决策

**采用方案 B（生产路线）。** `TabEngine` 做成 trait（指南 §3.3 的骨架），生产实现是 `ehone-engine` 里的 WebView2 COM adapter。

- `crates/ehone-engine/` 是**唯一** unsafe 边界（`#![deny(unsafe_op_in_unsafe_fn)]`）。
- 方案 A 仅保留为“可弃用的早期原型”，**不把业务逻辑写死在 Tauri `Webview` 上**；不在生产 crate 开 `tauri/unstable`。
- 主 Tauri webview 只加载本地打包 React（chrome/内部页/overlay）；每个网页 tab 是独立的 `CoreWebView2Controller`；**远程网页永远没有 Tauri IPC**（capabilities 只给 `main`）。
- 结构与 z-order 三层：Chrome 层（Tauri 主 webview）→ Content 层（child-HWND container + controller）→ Overlay 层（独立无边框 WS_POPUP 窗口 + 自己的 controller）。

## 理由（与 S0 实测对应）

1. **私密模式必须独立 UDF → 只有 B 有独立 Environment。** S0 已用 `CreateCoreWebView2EnvironmentWithOptions` 建了两个环境（default-udf / private-udf-5008），CookieManager 互不可见；关闭 controller 后 `remove_dir_all` 成功，目录不存在。见 S0-SPIKE-REPORT §6。
2. **Downloads 需要 `DownloadStarting`。** 该事件在 `ICoreWebView2_4`（B 直接 QueryInterface 得到；A 要 `with_webview` 下沉，不完整）。S0 已跑通：改 `ResultFilePath`、`SetHandled(true)`、StateChanged → state=2 COMPLETED 49 bytes。
3. **PermissionRequested 是异步 deferral。** 必须拿 `ICoreWebView2Deferral` 保存到 `pending_requests`，UI 回答后在同一 UI 线程 SetState + SetHandled + Complete。S0 已跑通：geolocation (kind=3)，deferral 挂起后在主线程回答，页面 `S0-GEO-ALLOWED`。
4. **z-order/焦点**：S0 实测 child GW_CHILD 序 `CHILD[0]=Static container` 在 `CHILD[1]=WRY_WEBVIEW` 之上（content 覆盖 chrome 内容区时 chrome 顶部仍可见）；overlay WS_POPUP 独立窗 + WS_EX_TOPMOST 盖在 content 之上（截图 01/02）；`content_ctrl.MoveFocus(PROGRAMMATIC)` 后 main window `is_focused` 由 false → true，前台窗口是 Tauri Window。
5. **RuntimeCaps 原则**：所有新增接口用 QueryInterface (`cast::<ICoreWebView2_4>()` 等) 判定，不只看版本号硬编码（指南 §4.11）；S0 实测 `cast::<ICoreWebView2_4>()` 成功才订阅 DownloadStarting。

## 后果

- 必须按指南 §3.2 执行单线程纪律：所有 COM 只在 Tauri 主线程（STA）；事件回调只拷贝即可序列化数据 → 更新内存 model → `app.emit`；绝不在持锁时调 COM；每个 tab 带 generation 丢弃旧事件。
- `ehone-engine` 必须显式 `#![deny(unsafe_op_in_unsafe_fn)]` + safety 注释；生命周期由 Rust 管理（Close 前 remove_* token）。
- Overlay 用独立无边框窗口（WS_POPUP + WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE + WS_EX_TOPMOST）承载自己的 CoreWebView2Controller，不能指望主 webview 的 position:fixed。
- 已知风险（保留）：主 Tauri webview 与 child container 共存要按 Windows 版本 + DPI 125/150 回归；本机 100% DPI 的 S0 已通过，窗口 resize 后的 bounds 重算留给 S1。
- 未验证：低版本 Runtime 的实测（本机只有 159.0.4402.72）→ 见 S0-SPIKE-REPORT §8 的 min Runtime 结论与限制。
