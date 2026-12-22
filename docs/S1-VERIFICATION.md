# S1 验证记录（最小可用壳）

- 日期：2026-12-21
- Gate：S1（指南 §9）：“主窗口；React Chrome 骨架（Lframe tokens）；tabs snapshot/命令；单普通过 profile；导航；地址输入 & 7 引擎；新标签 React；无内部页权限弹窗”
- Exit criteria：可开 5 个标签 / 前进后退 / 刷新；地址栏可搜；单测通过；AC-01~05
- 状态：**通过（等 review）**

## 交付物（S1）

| 文件 | 说明 |
|---|---|
| `crates/ehone-core/src/url_input.rs` | `ensure_url`（ProjectBrim 逐字 port，含 legacy 小坑）、`parse_engine_override`、`resolve`（地址栏入口）+ 7 tests |
| `crates/ehone-core/src/search.rs` | 7 搜索引擎表（key/name/template/aliases 原样）+ 3 tests |
| `crates/ehone-engine/src/lib.rs` | TabEngine（S1）：`Engine::new(main_hwnd, 88, sink)` → child-HWND container + CoreWebView2Environment(default UDF) + per-tab controller；TabEvent 回传；`new_tab/navigate/set_active/go_back/go_forward/reload/stop/close_tab/history_state` |
| `src-tauri/src/state.rs` | Rust 唯一状态源：`AppState{tabs,active,next_id,engine,runtime_version}`；snapshot；事件泵；`create_tab/activate_tab/close_tab/omnibox_commit/nav_*` |
| `src-tauri/src/commands.rs` | 10 个 typed Tauri commands：`browser_snapshot`、`tabs_create`、`tabs_activate`、`tabs_close`、`omnibox_commit`、`nav_back`、`nav_forward`、`nav_reload`、`nav_stop`、`nav_home` |
| `src-tauri/src/selftest.rs` | 仅 `EHONE_S1_AUTOTEST=1` 时启用的验收驱动（20 步日志） |
| `src/App.tsx` `src/pages/NewTab.tsx` `src/ipc/*` `src/styles/*` | React Chrome 骨架 + NewTab（Lframe v3.1.0 tokens：`src/styles/lframe-v3.1.0.css` 原样 + `tokens.css` 派生层） |
| `tests/s1/p1.html` `p2.html` `tests/s1/run-s1-autotest.ps1` `tests/s1/out/*` | S1 验收 fixture / 驱动 / 截图 / log |

## 验证命令与真实输出

### 1) 单测

```powershell
cd D:\Code\ehone-browser-3
cargo test --workspace
```
```
Running unittests src\lib.rs (target\debug\deps\ehone_core-....exe)
running 7 tests
test search::tests::alias_resolution ... ok
test search::tests::build_search_url_uses_template ... ok
test search::tests::seven_engines_and_templates ... ok
test url_input::tests::engine_override_cases ... ok
test url_input::tests::ensure_url_legacy_cases ... ok
test url_input::tests::resolve_guide_10_1_cases ... ok
test url_input::tests::defaults_and_quoting ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
其它 crate 0 tests（ok）。`cargo check -p ehone-browser-3` 通过。

### 2) 前端 build

```powershell
npm install    # added 69 packages in 43s
npm run build  # tsc --noEmit && vite build
```
```
vite v5.4.21 building for production...
✓ 38 modules transformed.
dist/index.html                   0.41 kB │ gzip:  0.28 kB
dist/assets/index-BoXbBrle.css    7.92 kB │ gzip:  2.22 kB
dist/assets/index-BuAEoijY.js   149.34 kB │ gzip: 48.58 kB
✓ built in 406ms
```

### 3) S1 autotest（真实）

```powershell
pwsh -NoProfile -File D:\Code\ehone-browser-3\tests\s1\run-s1-autotest.ps1
```
```
driver: started pid=13900
driver: shot s1-01-five-tabs.png at 5286ms
driver: shot s1-02-omnibox-search.png at 6260ms
driver: shot s1-03-page1.png at 8461ms
driver: shot s1-04-page2.png at 9602ms
driver: done seen=True elapsed=12650ms exited=False
driver: exit
```

`tests/s1/out/s1-autotest.log` 摘录（真实）：

```
STEP0_INITIAL tabs=1 active=Some(1) [id=1 kind=newtab loading=false ...]
STEP1_CREATE4_RESULT ids=Some([2, 3, 4, 5])
STEP1_AFTER_5TABS tabs=5 active=Some(1) ... [id=5 kind=newtab ...]
AC01_FIVE_TABS=true
STEP2_OMNIBOX_SEARCH result=Some(Ok(()))
STEP2_AFTER_SEARCH ... [id=1 kind=web loading=true ... url="https://www.bing.com/search?q=hello+world" ...]
AC03_ADDRESS_SEARCH=true
STEP3_AFTER_P1 ... url="file:///D:/Code/ehone-browser-3/tests/s1/p1.html" title="S1 TEST PAGE ONE" back=true
STEP4_AFTER_P2 ... url=".../p2.html" title="S1 TEST PAGE TWO"
AC04_BACK_TO_P1=true
AC04_FORWARD_TO_P2=true
AC04_RELOAD_OK=true
STEP8_ACTIVE_IS_2=true
AC01_AFTER_CLOSE_COUNT=4
S1_AUTOTEST_DONE
```

### 4) 截图

- `tests/s1/out/screenshots/s1-01-five-tabs.png` — 5 个 tab 的新标签页（含 WebView2 159.0.4402.72 运行时显示）
- `s1-02-omnibox-search.png` — omnibox = `https://www.bing.com/search?q=hello+world`
- `s1-03-page1.png` / `s1-04-page2.png` — content controller 的 file:// p1/p2（注意截图是瞬时帧，状态切页瞬间可能存在一帧错位，以 autotest log 为准）
- `s1-05-final.png` — 最终（4 tab）

### 5) S1 gate 逐项

| 项 | 证据 |
|---|---|
| 主窗口 | Tauri window "Ehone Browser 3.0" 1200x800（s1 截图） |
| React Chrome 骨架（Lframe tokens） | App.tsx；tokens.css 复制自 v3.1.0 变量；tabstrip 40 + toolbar 48 |
| tabs snapshot / 命令 | `browser_snapshot` 返回 BrowserSnapshot（画面 `WebView2 159.0.4402.72` 来自 snapshot.runtimeVersion）；10 commands |
| 单普通过 profile | default UDF `%LOCALAPPDATA%\EhoneBrowser\WebView2\Default`；无 private env（S1） |
| 导航 | p1→p2、Title/Url/Source 事件更新；s1 log |
| 地址输入 & 7 引擎 | `url_input` tests + `AC03_ADDRESS_SEARCH=true` |
| 新标签 React | `src/pages/NewTab.tsx`；s1-01 |
| 无内部页权限弹窗 | S1 未做内部页/权限条；Chrome 占位 button disabled |
| 可开 5 标签 | `AC01_FIVE_TABS=true`（tabs=5） |
| 前进后退刷新 | `AC04_*` 3 条 true |
| 地址栏可搜 | `AC03_ADDRESS_SEARCH=true` |
| 单测通过 | `cargo test --workspace` 7 passed；`npm run build` |

## 已知 / 遗留（S1 未做不谎报）

- 与旧版 ensure_url 的差异：Python `urlparse("localhost:8000")` 把 localhost 当 scheme → 旧函数原样返回；指南 §10.1 明确要求 "localhost:8000"→http，所以 `resolve` 显式做 localhost/127.* → http 修正（`ensure_url` 保留旧行为，legacy 测试有记录）。

- 未做：内部页（Settings/History/...）、autocomplete、会话、SQLite、favicon、快捷键、主题模式切换、右键菜单、真实网络网页仅 fixture 验证（bing 搜索 URL 与 file:// 页面）。
- 已知限制：selftest 用 `EHONE_S1_AUTOTEST=1` 直接调用状态机（同一套 Rust 函数，非 UI 点击）；UI 通过 browser_snapshot invoke 已验证（截图 runtimeVersion 显示）。
- 低版本 Runtime 仍只文档依据（S0 §8）；125% DPI 实测发现并修复了 content top 未乘 scale_factor（页面盖住地址栏）；150% DPI 见文末 2026-12-22 补充。


## 实机 UI 交互回归（2026-12-21，cua 真窗口操作）

通过 cua 对运行中的窗口做真实点击/输入（不是状态直调）时发现并修复 3 个 S1 bug：

1. **content container 挡住 NewTab 点击**：child-HWND container 在 NewTab 时仍可见（top=88 覆盖 content），拦截了 React NewTab 的点击。修：`Engine::set_active(None)` → `ShowWindow(container, SW_HIDE)`；激活 web tab 才显示；`Engine::new` 初始隐藏。
2. **IPC 命令里 create controller 重入死锁**：从 Tauri command（WebView2 WebMessageReceived 回调栈）直接调 `CreateCoreWebView2Controller` 的 `wait_for_async_operation` 会卡死（日志进入无返回）。修：`create_tab(Some)` / `omnibox_commit(NewTab→Web)` → `schedule_create_engine_tab`（20ms 后 `AppHandle::run_on_main_thread` 里做 new_tab+navigate）。
3. **omnibox Enter 不提交**：加 input `onKeyDown` Enter→commit（并加 command error 显示条）。

修复后重跑 `tests/s1/run-s1-autotest.ps1` 仍全过（AC01/03/04=true）。
cua 实机点 NewTab「必应」磁贴 → 页面加载 https://cn.bing.com/（title `搜索 - Microsoft 必应`）；截图 `tests/s1/out/screenshots/s1-live-bing.png`。


## DPI 修复（125%，用户反馈）

- 现象（用户截图）：网页 content controller 向上盖住地址栏/工具栏。
- 原因：Tauri `GetClientRect` 返回物理像素；CSS 的 88px chrome 高在 125% 缩放下 = 110 物理像素，但代码直接用 88 → 少 22px。
- 修：`content_top_px = round(88 * window.scale_factor())` 传给 `state::init`；`on_window_event Resized` 用同一公式重算；`Engine::set_content_top`。
- 验证：修复后 cua 点必应磁贴，地址栏完整可见（`tests/s1/out/screenshots/s1-live-bing.png`），autotest 仍全过。


## 事件后未 emit snapshot 修复（用户反馈）

- 现象：打开网页 tab 标题先显示网址，点一下 tab 才变成 title；点主页跳到了 bing 但标题和地址栏不变。
- 原因：`on_engine_event` 只 `pump_events()` 把 TabEvent 写入 AppState，**没有 `emit_snapshot()`** → React 收不到新快照；点击 tab 触发 command → `with_state` 的 `pump_and_emit` 才把它刷出来。
- 修：`on_engine_event` 后追加 `emit_snapshot()`（src-tauri/src/state.rs）。
- 验证（cua）：点必应磁贴后不点 tab，tab item 直接显示「搜索 - Microsoft 必应」、地址栏 Value=https://cn.bing.com/；在微博页点「主页」后同样更新为必应（tab title/地址栏/DOM 一致）。


## NewWindowRequested 修复（用户反馈）

- 现象：点击 target=_blank 链接 → WebView2 默认弹自己的新窗口（不是新 tab）。
- 修：`Engine::new_tab` 订阅 `ICoreWebView2::add_NewWindowRequested`：读 `args.Uri()` → `args.SetHandled(true)` → `TabEvent::NewWindowRequested(url)` → `AppState::apply_event` 调 `create_tab(Some(url), false)`（同窗口新 tab，激活）；`NewWindow` 的 CoreWebView2 引用不使用（drop）。
- 验证：`tests/s1/new-window.html`（load 后 300ms 自动点 target=_blank）→ `tests/s1/out/s1-autotest.log`: `STEP11_AFTER_NEWWINDOW tabs=5 active=Some(6) ... id=6 ... url=.../tests/s1/p1.html title="S1 TEST PAGE ONE"`；`AC05_NEWWINDOW_AS_TAB=true`。
## 150% DPI 回归（2026-12-22 补充，remaining-fixes #6；S3 后书签栏默认显示 30px，故此表为 S3 值）

- 系统缩放：150%（`DisplayConfigSetDeviceInfo` scaleRel=2 → `GetScaleFactorForMonitor`=150，`GetDpiForWindow`=144）。测试结束 `finally` 恢复原 scale（`scaleFactor`=125）。
- 窗口：start window 外框 1822x1256，client 1800x1200，content child 1800x1023，topOffset=177；
  resize → 外框 1200x800，client 1178x744，child 1178x567，topOffset=177（= client height - 177）；
  再 resize → 外框 1000x700，client 978x644，child 978x467，topOffset=177。
- 结论：`content_top = round((88+30) × 1.5) = 177` 物理像素 = 118 CSS px；内容区起点正确，不遮挡标签栏/地址栏，resize 后持续正确。`DPI150_OK=true`，exit 0。
- 证据：`tests/s1/out/s1-dpi150-probe.log`；`tests/s1/out/screenshots/s1-dpi150-probe.png`；驱动 `tests/s1/run-s1-dpi150-probe.ps1`。