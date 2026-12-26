# S3 Chrome 完整度 — 验证（2026-12-22）

对应指南 §9 阶段表 S3：tab full（pin/mute/duplicate/reopen/vertical drag/preview）；书签栏；
右键菜单；可配置 shortcuts + conflict；find/zoom/fullscreen；主题 4 模式 + schedule；
Intro 4 步；字号/自定义字体可选。**AC-13~20（本阶段定义）全部通过**（见下）。

## AC-13~20（S3 gate）

| AC | 定义 | 证据 |
|---|---|---:|
| AC-13 | tab full：pin 后 close 被阻止；mute/duplicate/reopen(closed 栈20)/reorder/preview/vertical_tabs settings | `S3_AC13_*` 全 true → `S3_AC13_AC=true`（tests/s3/out/s3-autotest.log） |
| AC-14 | 书签栏：show_bookmark_bar 布局 118↔88 CSS、≤60 条、星标 toggle | `S3_AC14_AC=true`, count=60 |
| AC-15 | 右键菜单 model：link/image/edit/page/tab 五类，≥3 项 | `S3_AC15_AC=true` |
| AC-16 | 11 个可配置 shortcuts + 冲突检测 + 自定义生效 | `S3_AC16_AC=true`（defaults/conflict/custom） |
| AC-17 | find count/case/wrap；zoom default1.05 → ×1.1 → clamp2.5 → reset1.0；fullscreen | `S3_AC17_AC=true` |
| AC-18 | 主题 4 模式（system/light/dark/schedule）+ 20:00–07:00 跨午夜 + snapshot theme | `S3_AC18_AC=true`, `S3_AC18_SNAPSHOT_THEME_DARK=true` |
| AC-19 | Intro 4 步功能向导：欢迎→主题(4 选)→搜索引擎(7 选)→恢复会话/保存 Cookie + 跳过 + intro_completed + 设置页重新开始 | `S3_AC19_STEP/COMPLETE/APPLY/RESTART=true`，`S3_AC19_AC=true` |
| AC-20 | 字号 font_size（clamp10–24）+ custom_font_family | `S3_AC20_AC=true` |

## 实装文件

- `crates/ehone-core/src/theme.rs`：parse_hhmm / in_schedule（跨午夜）/ resolve_theme（4 模式）+ 4 tests
- `crates/ehone-core/src/shortcuts.rs`：11 labels/defaults、canonical_shortcut、check_shortcuts 冲突、effective_shortcuts + 5 tests
- `crates/ehone-core/src/find.rs`：count_matches / step_match wrap + 2 tests
- `crates/ehone-core/src/settings.rs`：新增 `font_size` 默认 14 + clamp 10..24
- `src-tauri/src/state.rs`：TabRec `pinned/muted/zoom`；TabSnapshot `zoom`；BrowserSnapshot `settings/theme/fullscreen`；
  ClosedTab（关闭栈 max20）；set_pinned/toggle_mute/duplicate_tab/reopen_closed_tab/reorder_tab/tab_preview/set_zoom/zoom_step/
  bookmark_bar_items/toggle_bookmark_current/context_menu_model/set_fullscreen/intro_next/intro_complete；
  `chrome_top_css` = 88 + (show_bookmark_bar?30:0)；settings_set_patch 后重算 top/resize
- `crates/ehone-engine/src/lib.rs`：`set_zoom` → CoreWebView2Controller.SetZoomFactor
- `src-tauri/src/commands.rs`：+17 个 S3 typed command（tabs_set_pinned … window_toggle_fullscreen）
- `src-tauri/src/selftest_s3.rs`：S3 自动验收驱动（EHONE_S3_AUTOTEST=1）；`EHONE_S3_THEME=light|dark` 截图模式
- `src/App.tsx`：bookmark bar、tab 右键菜单 + drag reorder、bookmark 星标、快捷键(可配置)、find bar、Ctrl+±/0 zoom、
  F11 fullscreen、IntroWizard、theme data-theme、font_size/custom_font_family
- `src/styles/chrome.css`：bookmarkbar / findbar / ctxmenu / intro / pinned / vertical CSS
- `tests/s3/run-s3-autotest.ps1`；`tests/s3/run-s3-theme-shots.ps1`

## 本轮真实输出

```
cargo test --workspace
  ehone-core: 30 passed (S2 19 + theme 4 + shortcuts 5 + find 2)
  ehone-store lib 4 / legacy_import 6
  ehone-browser-3: 1 passed
tests/s3/run-s3-autotest.ps1 → driver: S3 ALL PASS required AC=true elapsed=4526ms  exit 0
  S3_INITIAL tabs=1 active=Some(1) show_bookmark_bar=true top_css=118
  S3_AC13_AC=true … S3_AC20_AC=true (8/8)
tests/s3/run-s3-theme-shots.ps1 → S3_THEME_SHOTS_DONE light=0.628 dark=0.155
  IPC_LOG theme light: bg rgb(207,223,245); dark: bg rgb(26,42,61)   (7.5 light/dark screenshots)
  tests/s3/out/screenshots/s3-theme-light.png / s3-theme-dark.png
npm run verify → 10 tests passed (App.test: 4 S2 + 3 S3 UI + 1 Intro + 2 S3.1), typecheck/lint OK
S1/S2 autotest → 仍 ALL PASS exit 0（回归）
DPI150 probe → topOffset 177 (= (88+30)*1.5)，DPI150_OK=true
```

## 已知边界（不谎报）

- 右键菜单：S3 实装 `context_menu_model`（5 类）+ tab 右键 React 菜单；WebView2 `ContextMenuRequested` 的页面级事件桥接未接线（S4 深水区）。
- Find 的计数/回绕是 ehone-core 纯函数 + FindBar UI；WebView2 `window.find` 原生高亮未接线（S4）。
- 快捷键的 keydown 在 App 主窗内生效；网页内 `AcceleratorKeyPressed` 仍待 S4。
- S3 验证为 state-level selftest + 主窗口截图/单测；未做 1024×700/1440×900/1920×1080 三档视觉全覆盖。
- Intro：S3 实装 4 步**功能**向导（欢迎 → 主题 → 搜索引擎 → 恢复会话/保存 Cookie）；有「跳过」；`intro_apply` 写 4 个设置 + `intro_completed`；设置页「重新开始引导」→ `restart_intro`。无插画级 polish。

## 2026-12-22 追加修复：Intro 只有骨架 + 遮罩盖地址栏
- 用户反馈：旧 default 数据（16 tabs，含 active web tab）启动时，intro_completed 默认 false → IntroWizard 出现；但 .eh-intro-mask 在主 webview 的 chrome 区域可见，主 modal 被独立 content child HWND 盖住 → 看起来地址栏被灰色遮罩挡一截。
- 根因：child content controller 在独立 HWND，高于主 Tauri webview 的 DOM 叠层。
- 修：新增 set_content_hidden（App introOpen 时调用：engine.set_active(None)，保持 state.active）；关 modal/完成/跳过时恢复。并重写 IntroWizard 为 4 步功能向（theme/search_engine/restore_last_session/save_cookies → intro_apply；跳过；设置页 button restart_intro）。
- 验证：vitest 8 passed（新增 Intro 功能 + set_content_hidden test）；S3 selftest AC19_APPLY/RESTART=true → AC19_AC=true；旧数据副本启动截图 outputs/screenshots/s3-olddata-afterfix.png 可见完整 1/4 向导。

## 2026-12-22 追加修复 2：Lframe 按钮样式 / system 主题 / 设置页可编辑
- 用户反馈：intro 与历史页按钮是浏览器默认样式；theme_mode=system 不可用；settings 只读。
- 修：chrome.css 加 .eh-btn/.eh-btn-secondary/.eh-btn-danger/.eh-btn-mini（guide §7.2 Lframe：min-height 36、padding 0 16、primary）并应用到 intro 4 按钮、FindBar 2 按钮、History 清空/删除、Bookmarks 删除、Pages 打开、restart-intro；intro select/label 用 .eh-input。
- theme_mode=system：App 用 window.matchMedia('(prefers-color-scheme: dark)') + change 监听（light/dark 固定、schedule 本地时间）；新增 vitest 用例。
- SettingsPage：S3 重写为可编辑（基础 / 主题与外观 / 标签页 / 开发者工具+DNS / 会话与隐私 / 快捷键 / 版本）；onChange→settings_set_patch；重新开始引导按钮。
- 验证：npm run verify → 10 tests passed（含 settings_set_patch 点击 & system→dark）；npm run build 通过。

## 2026-12-22 追加修复 3：Intro 打开时窗口卡死
- 用户反馈：打开的窗口卡住了。cua 复现：Intro 打开时 App 的 useEffect(..., [introOpen, snap]) 在 set_content_hidden(true) 的 with_state→pump_and_emit→emit_snapshot 后拿到新 snap 对象，重新触发 effect → 无限 invoke 循环（CPU 4s/s），UI 发卡。
- 修：该 effect 依赖只保留 [introOpen]（状态未变不再重发）。
- 修后 cua 实测：点「下一步」→ 2/4 主题 → 3/4 搜索引擎 → 4/4 会话与隐私 → 完成 → Intro 消失；全程 CPU 空闲（140ms→140ms/s），响应正常。

## 2026-12-26 追加修复 4：设置页中键点击后“卡住” + 标签页中键/双击关闭

- 用户反馈：打开设置页面后点鼠标中键，页面卡住动不了。
- 真实复现（旧构建 5e86117，数据目录 outputs/s3-hang-fixed2）：在 ehone://settings 空白卡片中键 mousedown 未被取消时，Blink 的 MiddleClickAutoscroll 进入自动滚动模式（Chromium 自动滚动十字圆环光标）；随后指针移动或滚轮会让页面直接跳到最底（“重新开始引导”）、滚轮失效，UI 像冻住。进程 Responding=True、CPU 时间没有持续增长——不是 JS 死循环/死锁，而是本地壳页面被浏览器原生自动滚动锁住。
- 根因：主 Tauri WebView2（http://tauri.localhost/）只承载本地 React 壳（标签条/工具栏/地址栏/设置、历史等内部页），但 Blink 仍把壳里的中键按下当作网页内容启动 MiddleClickAutoscroll。真实网页在独立 WebView2 content controller 中，不受壳修复影响。
- 修：
  - 新增 `src/lib/middleClickGuard.ts` 的 `installMiddleClickGuard()`：在 window 上以 capture + passive:false 监听 mousedown，`e.button === 1` 时 `preventDefault()`；`src/main.tsx` 在 `createRoot(...).render()` 前安装。主壳不再进入中键自动滚动。左右键行为不变。
  - 补齐指南 F04 / §6.4 要求“不能只存不用”的两个开关：`src/App.tsx` 标签元素 `onAuxClick`（`button === 1` 且 `tab_close_middle_click !== false`）→ `tabsClose`；`onDoubleClick`（`tab_close_double_click !== false` 且不是点关闭按钮）→ `tabsClose`。行为对齐 ProjectBrim.py L3600–3613 / L8009–8026（中键释放/双击关闭标签）。
  - 本轮真机联调又发现：Windows 原生双击的事件序列是 click(detail=1) → click(detail=2) → dblclick(detail=2)；原 `run()` 用 `busy` state 丢弃“在途”期间的新命令，双击末尾的 `tabs_close` 被前一次 click 的 `tabs_activate` 丢弃，导致双击不关闭。改为 `useRef<Promise>` 串行队列：命令按到达顺序执行、不再丢弃；双击后依次执行两次 `tabs_activate` 再 `tabs_close`。
- 验证（真机 CUA 输入 + CDP `Runtime.evaluate` 观测事件/滚动，修复后最终 exe 2026-12-26 12:05:16，bundle `index-Bo8jM_8v.js`）：
  - `npm run verify`：typecheck/lint OK；`src/__tests__/middleClickGuard.test.ts` 3 passed + `src/__tests__/app.test.tsx` 15 passed = 18 passed。新增回归用例：首个 `tabs_activate` 尚未 resolve 时依次派发 click、click、dblclick，`tabs_close {id:1}` 仍必须在激活完成后执行（旧 busy 丢弃逻辑会失败）。
  - `npm run build`：`dist/assets/index-Bo8jM_8v.js` 168.90 kB（170023 bytes）、`index-C2RyFhME.css` 12.32 kB；`cargo build -p ehone-browser-3` → Finished dev，exe 15115264 bytes。
  - 中键不冻结（最终构建）：设置页 `.eh-content` 先滚到 `scrollTop=333.6`；CUA 中键点卡片空白 [900,350] → CDP 事件日志 `mousedown btn1 det1 eh-card prevented=true`、之后 `auxclick btn1`；等待 900ms 后 `scrollTop=333.6` 不变；指针移到右下 [950,720]（伴随 1px 滚轮，deltaY=+0.833）→ `scrollTop=334.4`，没有自动滚动跳底；再用滚轮向页面上方 300px（deltaY=-250）→ `scrollTop=84.0`，截图显示设置页正常上移、只有普通指针光晕、无自动滚动十字圆环。主进程 CPU 时间随操作推进 140.62→156.25→187.5 ms，Responding=True。
  - 中键关闭标签（最终构建）：先点 + 新建标签，SQLite `sessions` = `[(1,0,'ehone://settings',0),(1,1,'newtab',1)]`；CUA 在“新标签页”标签 [400,50] 中键 → CDP 日志 `pointerdown btn1` → `mousedown btn1 … prevented=true`（壳守卫）→ `pointerup btn1` → `mouseup btn1` → `auxclick btn1`（React 关闭手势照常触发）；`sessions` 变为 `[(1,0,'ehone://settings',1)]`，截图只剩“设置”标签且设置页仍可滚动。
  - 双击关闭标签（最终构建）：原生事件日志 `pointerdown/mousedown/pointerup/mouseup/click btn0 det1` → 第二组 `… click btn0 det2` → `dblclick btn0 det2`；`sessions` 从两个标签变为 `[(1,0,'ehone://settings',1)]`，截图只剩活动的“设置”标签。
  - 回归：`cargo test --workspace` → ehone-core 30 passed、ehone-store lib 4 passed、legacy_import 6 passed、ehone-browser-3 1 passed，全 OK；`tests/s3/run-s3-autotest.ps1` → `driver: S3 ALL PASS required AC=true elapsed=4330ms`，EXIT=0；`tests/s1/run-s1-autotest.ps1` → `ALL PASS required AC=true elapsed=14798ms`，EXIT=0；`tests/s2/run-s2-autotest.ps1` → phase 1 PASS / phase 2 PASS / ALL PASS，EXIT=0。
- 已知边界：DevTools 控制台存在既有 CSP 对 `http://ipc.localhost/...` 的 fetch 拦截提示，Tauri 自动 fallback 到 postMessage，IPC 实测正常；本轮未改 CSP，它与用户在壳页面遇到的“卡住”无因果关系。

## 2026-12-26 追加修复 5：收回“全局禁用中键自动滚动”，内置页恢复原生中键滚动

- 用户反馈（在 09c141c 之后）：普通网页正常，但所有内置页面都无法使用中键滚动。
- 原因：追加修复 4 的 `installMiddleClickGuard` 对主 WebView 所有 `button === 1` 的 mousedown 一律 `preventDefault()`，连真正可滚动的内部页 `.eh-content`（设置/历史/收藏/下载/版本/pages 共用同一滚动容器）的 Blink 原生 MiddleClickAutoscroll 也一并取消，属于过度拦截。
- 进一步真机定位（CDP 读取 `.eh-content.scrollTop`）：在主 WebView 允许 mousedown 默认行为后，Blink 原生中键自动滚动在内部页滚动容器上工作正常——设置页内容 1502px / 视口 682px；在内容区 [900,350] 中键后出现原生自动滚动指示，`mousedown btn1 defaultPrevented=false`；指针从锚点下移 120px 后 `scrollTop` 采样为 `34.4 → 172 → 310.4 → 448 → 591.2 → 728.8 → 819.2`（约 0.9s 到最大值）；按 Esc 后指示消失，再滚轮 200px（deltaY=-166.67）`scrollTop` 回到 `652.8`。原生功能本身可用，问题在拦截范围。
- 修：`src/lib/middleClickGuard.ts` 新增 `shouldAllowNativeAutoscroll(target)`——仅当事件目标位于 `.eh-content` 内且该容器 `scrollHeight > clientHeight + 1` 时放行中键 mousedown，交给 WebView2 原生自动滚动；其余区域（标签条、工具栏、地址栏、无溢出的内部页等）继续 `preventDefault()`，避免壳 UI 被“没有可滚动对象”的自动滚动模式锁住。左右键、标签中键关闭所需的 auxclick、双击关闭、命令串行队列均不受影响。
- 验证（最终 exe 2026-12-26 12:13:33，bundle `index-C_NkrZlQ.js`）：
  - `npm run verify`：typecheck/lint OK；`middleClickGuard.test.ts` 6 passed + `app.test.tsx` 15 passed = **21 passed**。守卫单测覆盖：chrome（tabstrip/body）中键被取消；可滚动 `.eh-content` 内（含子节点与容器自身）中键放行；无溢出 `.eh-content` 内中键被取消；null/window 等非元素目标保守拒绝；左右键不阻止；卸载后不再守卫。
  - `npm run build`：`dist/assets/index-C_NkrZlQ.js` 169.05 kB（170178 bytes）、`index-C2RyFhME.css` 12.32 kB；`cargo build -p ehone-browser-3` → Finished dev。
  - 真机壳 UI：在标签条空白 [700,50]（`.eh-tabs`）CUA 中键 → 事件 `pointerdown btn1` → `mousedown btn1 … prevented=true` → `pointerup` → `mouseup` → `auxclick btn1`；截图无自动滚动指示、`scrollTop=0`，说明标签条/工具栏仍被守卫，且 auxclick（标签中键关闭）照常触发。
  - 真机内置页（设置）：`.eh-content`（1502/682）内 [900,350] CUA 中键 → 事件 `mousedown btn1 … prevented=false`，截图出现 WebView2 原生自动滚动圆环指示；用 OS 指针将光标自锚点下移 120px，CDP 采样 `scrollTop`：`34.4 → 172 → 310.4 → 448 → 591.2 → 728.8 → 819.2`（0→约 0.9s 到达最大滚动 819.2），截图显示设置页确实从“基础”滚到下方“会话与隐私/快捷键/版本信息”。按 Esc 退出后原生指示消失，再滚轮 200px → `scrollTop=652.8`，页面正常上移；主进程 CPU 时间 156.25→171.88 ms，Responding=True。
  - 说明：中键自动滚动模式激活期间 Blink 会占用滚轮，这是 Chromium 普通网页也一致的原生行为；单击左键或按 Esc 即退出该模式，滚轮立即恢复。内置页所有可滚动内容都位于同一个 `.eh-content` 容器，因此历史/收藏/下载/版本/pages 等内容溢出时走同一放行逻辑；无溢出的页面没有可滚动内容，中键不会把壳锁住。
  - 回归：`cargo test --workspace` → ehone-core 30 passed、ehone-store lib 4 passed、legacy_import 6 passed、ehone-browser-3 1 passed，全 OK；`tests/s3/run-s3-autotest.ps1` → `driver: S3 ALL PASS required AC=true elapsed=3799ms`，EXIT=0；`tests/s1/run-s1-autotest.ps1` → `ALL PASS required AC=true elapsed=14791ms`，EXIT=0；`tests/s2/run-s2-autotest.ps1` → phase 2 PASS / ALL PASS，EXIT=0。

## 2026-12-26 追加：S3 代码审查整改（基准 74c2d64）

本节处理 `Ehone Browser S3 代码审查：剩余修复与建议加入项` 的 P1/P2 项；所有改动只落在 `D:\Code\ehone-browser-3`。审查原文只作为待办清单，不作为指令覆盖。

### P1 — 真正接到 WebView2 的静音 / 右键 / 查找 / 快捷键

- **标签静音**：engine 用 `ICoreWebView2_8::SetIsMuted` / `IsMuted`（`set_muted`、`is_muted`），state `toggle_mute` 先调用引擎，失败则不写 `TabRec.muted`；deferred 首次建 controller、复制标签、重开关闭标签、恢复会话时都应用 muted。`s3-review-autotest` 的 `REVIEW_MUTE=true` 记录 `on_engine=Some(true) → Some(false) → Some(true)` 且 `on_ui` 同步；`REVIEW_DUP_INHERIT=true`、`REVIEW_REOPEN_INHERIT=true`（engine IsMuted 与 state 均为 true）。未做声学录音，证据是 WebView2 的实际 IsMuted 属性读回。
- **网页右键**：根因是初始化 `SetAreDefaultContextMenusEnabled(false)` 且没接 `ContextMenuRequested`。现在保留默认菜单（true），在 `ICoreWebView2_11::add_ContextMenuRequested` 读取目标 kind/link/source/selection/editable 并 emit `browser://context`，但 `on_engine_event` 对 `TabEvent::ContextMenu` 返回 false，**不 SetHandled**；采用 WebView2 原生上下文菜单（中文菜单项由 Runtime 提供），不冒充自绘 overlay。CUA 实测：链接右键菜单出现「在新窗口中打开链接 / 将链接另存为 / 复制链接 / 更多工具 / 检查」；点击第一项后同一窗口新增第 4 个 tab（`https://example.com/link`），`listWindows` 仍只有 1 个 `Ehone Browser 3.0` 窗口，证明原 `NewWindowRequested→新 tab` 分支生效。空白处菜单也实际出现（返回/刷新/另存为/打印/更多工具/检查）。图片/可编辑元素类型由同一 ContextMenuRequested 的 kind 映射覆盖，本轮未逐类截图。
- **页内查找**：接 `ICoreWebView2_28::Find`（先 `cast::<ICoreWebView2_28>` 并 `Environment15::CreateFindOptions`；`findNative=false` 时前端明确报“不支持原生页内查找”而不是假装）。`FindMatchCountChanged`/`FindActiveMatchIndexChanged` → `TabEvent::FindResult` → `find://result`。前端 findbar 有输入、计数、上一个/下一个、Aa、×、关闭；Web 标签调用 `find_start/next/prev/stop`，壳内页面仍用 DOM 高亮（`find.ts`）。真实测试页（file URL，5 个大小写混合 needle）：`REVIEW_FIND_INSENSITIVE=true`（total=5, active=1），next→2、prev→1，连续 next 4 次 2→3→4→5，第 5 次回 1（`REVIEW_FIND_WRAP_RESULT idx=4 last=Some((2, 1, 5))`，WebView2 官方文档确认 ActiveMatchIndex **1-based**，比最初误按 0-based 的 UI 已修正）；大小写敏感 `REVIEW_FIND_CASE=true`（total=3）；stop→`(-1,0)`。CUA 真机：网页焦点 Ctrl+F 后 findbar 出现，输入 domain 计数 1/2，Enter 后 2/2，截图为 `outputs/screenshots/s3-review-find-live.png`。另修 `focus_shell`：Ctrl+F 来自 WebView2 child 时用 Tauri main controller 的 `MoveFocus(PROGRAMMATIC)` 把键盘焦点移回主 webview，再 focus 查找输入框，实际键入已生效。
- **11 个快捷键 + 网页焦点路由**：`shortcuts.rs` 增 `chord_from_vk`、`reserved_action_for_vk`、`action_for_vk`、`is_reserved_chord`；`effective_shortcuts` 规范化用户字符串并拒绝保留键（F11/F12/Alt+Home/Ctrl+0/±/1–9）。engine `controller.add_AcceleratorKeyPressed` 只在 KEY_DOWN 时以 GetKeyState 取 Ctrl/Alt/Shift，命中 action 才 SetHandled(true)，emit `browser://accelerator` 给 React `actionRef` 同一 dispatcher。11 个 action 均有唯一 handler：new_tab、close_tab、reopen_closed、find、downloads_popup、history_popup、private_tab→`tabs_create_private`、address_focus、tab_search→标签搜索 modal、toggle_bookmark_bar、clear_data→清除数据 modal；另保留 fullscreen/devtools/home/zoom/tab_1..9。设置页以可视化录制器（`ShortcutEditor`）替代 JSON，支持录制、Backspace 清空、Esc 取消、恢复默认、`shortcuts_check` 校验。
- 验证（最终源码）：`npm run verify` → 4 files, **46 passed**（原 21 + s3-review 16 + lib-review 9）；`cargo test --workspace` → ehone-core 33、ehone-store lib 5、legacy_import 6、bin 1，全过；`tests/s3/run-s3-review-autotest.ps1` → `driver: S3 REVIEW ALL PASS elapsed=39513ms`；`tests/s3/run-s3-autotest.ps1` → `S3 ALL PASS required AC=true elapsed=4609ms`；S1 `ALL PASS ... 15245ms`；S2 `ALL PASS`。

### P2 — 状态一致性

- **主题定时**：后端 `theme_from_settings` 用 `GetLocalTime()` 本地时钟 + `HKCU\...\Themes\Personalize\AppsUseLightTheme` 读系统深色；React `theme.ts::resolveThemeLocal/msUntilNextBoundary`，schedule 模式按下一本地边界 `setTimeout` 重新调用 `theme_resolved`（跨午夜、start==end、visibilitychange 重新 arm）。`s3-review.test.tsx` 的 fake timer 用例在 19:59:59.900 边界推进后从 light→dark 通过。
- **书签菜单/即时刷新**：store 新增 `bookmark_update`、`downloads_clear`；commands `bookmark_update`/`bookmark_add`/`bookmark_delete`/toggle 后 emit `bookmarks://changed`，App 监听重新拉 `bookmark_bar_items`（星标后 bmVersion 立即刷新）并给书签专属 4 项菜单（在新标签页中打开/复制链接地址/编辑收藏/移除收藏）；书签编辑 modal 调 `bookmark_update`，InternalPage 收藏页也可编辑；收藏页/历史页监听 `bookmarks://changed` / `data://cleared` 重载。移除/复制/新开/编辑均有 mock IPC 断言。
- **zoom 真正应用**：`engine.zoom(id)` 读取 controller.ZoomFactor；创建 deferred、duplicate、reopen、session 恢复时 `set_zoom`。review selftest `REVIEW_ZOOM_APPLY=true state=1.5 engine=1.500`；duplicate/reopen engine_zoom=1.500；`REVIEW_SESSION=true ... schema=2`。
- **会话 schema v2**：`SCHEMA_VERSION=2`，迁移 `sessions` 加 pinned/muted/zoom 列（旧 v1 库迁移保留 session，默认 zoom 1.05）；`persist_session` 跳过 private，保存 pinned/muted/zoom。`cargo test` 的 `v1_database_migrates_and_keeps_session` 等 5 项通过；review selftest `REVIEW_PRIVATE_UDF=true`（独立 `Private-session-<pid>-<ms>`，与 default UDF 不同、tab private、session rows==nonprivate==2），`REVIEW_SESSION=true rows=3 nonprivate=3 schema=2`。
- **清除数据**：新增 `clear_browsing_data`（history/downloads SQLite，cache/cookies 走 `Profile.ClearBrowsingDataAll`，只在默认 profile）与 modal；
  若没有非私密 web tab，engine 返回 false（不改写 profile_cleared），UI 不宣称清了 cache/cookie。快捷键 Ctrl+Shift+Delete 打开 modal。
- 新增真实窗口 selftest：`tests/s3/run-s3-review-autotest.ps1`（独立 `EHONE_DATA_DIR` 和 `EHONE_WEBVIEW2_UDF`，生成 file URL 测试页，`EHONE_REVIEW_AUTOTEST=1`，日志 `tests/s3/out/s3-review-autotest.log`）。它覆盖：page loaded、native find、zoom、mute、find insensitive/case/next/prev/wrap/stop、private UDF/session exclusion、duplicate/reopen inheritance、session v1→v2 读回。

### 仍未做/边界（如实）

- 网页右键采用 WebView2 原生菜单，未做自定义自绘 menu 的「中文新标签打开/剪切复制粘贴」逐项命令；原生「在新窗口中打开链接」在本应用被 NewWindowRequested 处理为同窗口新 tab（已实测）。
- 静音验证到 `IsMuted` COM readback 与 state 一致，没做声学录音；无真实音频文件测试。
- 多尺寸视觉回归（1024×700 / 1440×900 / 1920×1080）、DPI 全覆盖、可访问性/键盘焦点环全矩阵仍没做；本轮只做了 CUA 的 1 个 live screen。
- `Find` 需要 Runtime 支持 `ICoreWebView2_28` / `Environment15`（本机 Runtime 159.0.4402.78 支持）；旧 Runtime 会显示明确 error，无 fallback 查找。
- `bookmark_update` 的 folder 参数仍忽略（签名保留）；`clear_browsing_data` 在全部 tab 为 private 时只能清 SQLite history/downloads，profile cache/cookies 返回 false，不假称已清。
- 新增 `webview2-com` 直接依赖（src-tauri）以调用 main controller `MoveFocus`；仍只使用 Tauri 2 + WebView2 + Rust + React/TS + SQLite。

## 2026-12-26 追加：`c6aacbb` 验收意见整改（两项 P1）

依据 `ehone-s3-acceptance-c6aacbb.md` 的结论“暂不签收”，先修两项阻塞缺陷并补可复核证据。

### P1 — 私密标签写普通历史（已修）

- 根因确认：`state.rs::apply_event` 的 `TabEvent::LoadingCompleted(ok)` 只判 `kind == TabKind::Web`，没有 `!private_`，因此 `history_record` + `refresh_autocomplete` 被调用。
- 修：`if ok && kind == Web && !self.tabs[i].private_` 才写；重定向/标题/URL 路径都汇于同一 `LoadingCompleted` 分支，不会间接记录。selftest_review 现在用独立 `private-review-target.html`（与普通测试页不同 URL）并在 private 加载后直接查 `store.history_list(1000)` 与 `omnibox_query("private-review-target")`：
  - `REVIEW_PRIVATE_HISTORY=true hist_leak=false ac_leak=false`（私密后普通历史、历史 visits、自动补全均无此 URL）；
  - `REVIEW_PRIVATE_HISTORY_AFTER_NORMAL=true has=true ac=true`（随后在普通标签访问同 URL 才出现）；
  - `REVIEW_PRIVATE_NORMAL_CLOSE ok=true`；session 仍 nonprivate=2 rows=2 / 私密不在 rows。
- 该记录已写进 `tests/s3/run-s3-review-autotest.ps1` 必验清单。

### P1 — 只清缓存或 Cookie 却 ClearBrowsingDataAll（已修）

- 根因确认：state 用 `cache || cookies` 一个布尔调用 `engine.clear_browsing_data()`，engine 固定 `ICoreWebView2Profile2::ClearBrowsingDataAll`。
- 修：engine 新增 `browsing_data_kinds(cache,cookies)`：
  - 仅缓存 → `COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE | DISK_CACHE`（16|256），**不包含 COOKIES/ALL_PROFILE**；
  - 仅 Cookie → `COOKIES`（64）；
  - 两者都选 → 三者并集；都不选 → 0（不调用）。
  - `clear_browsing_data(cache,cookies)` 改为 `ICoreWebView2Profile2::ClearBrowsingData(kinds,&handler)`，不再 `ClearBrowsingDataAll`。UI label 改为「缓存（Cache Storage + 磁盘缓存）」并显示“无默认网页未清 cache/cookie”提示。
- 同时修了首版实现从 Tauri command 经 `state::with_state` 持 RefCell 调用异步 pump 导致 `state.rs:204 RefCell already mutably borrowed` 的 panic：新增 `state::with_state_extracted`（先 take state、完成后放回），`commands::clear_browsing_data` 改用它；selftest 的 cookie/clear 探针也走它。
- 真实 integration（selftest_review，同一 profile cookie 探针）：
  - `REVIEW_CLEAR_CACHE_ONLY=true add=true before=1 after=1`（仅缓存后 cookie 数保持 1）
  - `REVIEW_CLEAR_COOKIES_ONLY=true cmd=true after=0`
  - `REVIEW_CLEAR_BOTH=true add=true cmd=true after=0`
  - `REVIEW_CLEAR_HISTORY_DOWNLOADS_ONLY=true add=true cmd=true cookie_after=1`
  - `cargo test -p ehone-engine` 新增 `browsing_data_kinds_are_selected_not_all_profile`（断言 Cache 不包含 COOKIES，Cookie 完全等 64，both 并集，绝不 ALL_PROFILE）通过。
- 注：唯一“未选类别保留”的直接读回是 Cookie；cache 未做磁盘前后字节测量，但 bitmask 明确不含 COOKIES；两个类别都由同一 kind 断言。

### 验收意见其它项（本轮顺带收紧）

- Win/Super/Meta 修饰键：Rust `canonical_shortcut` 与 TS `canonicalShortcut` 均直接拒绝（`Win+T`→None；check_shortcuts 报“格式无效”），不再可保存成无效快捷键；React `keydown` 遇 metaKey 忽略，WebView2 `AcceleratorKeyPressed` 测到 Win 键时不再下发 Accelerator（新增 Rust 单测 `win_modifier_is_rejected_not_saved_as_noop`）。
- COM 字符串：`pwstr_to_string` 复制后 `CoTaskMemFree(Some(p...))` 释放 WebView2 分配的 PWSTR（Title/URL/Link/Source/Selection 等共用）；不再泄漏。
- 旧 Runtime：`ICoreWebView2_11` 的 `add_ContextMenuRequested` 改为 `if let Ok(w11) = webview.cast::<ICoreWebView2_11>() {...}`，缺失不再 `?` 阻断新 tab 创建；Find 仍必须 `ICoreWebView2_28`，缺失 `findNative=false` 报错。最低 Runtime 仍无硬编码；本机 159.0.4402.78。
- `bookmark_update(folder)`：store 现在 `UPDATE bookmarks SET title,url,folder,updated_at`，commands 传 folder，store 单测扩展断言 folder=archive；`bookmark_update` folder 不再丢弃。
- v1→v2 migration：`migrate()` v0→v1 与 v1→v2 均 `transaction()`；v2 用 `pragma_table_info` 逐个检查 `pinned/muted/zoom` 是否已存在再加列（崩溃后重试幂等），最后同一事务写 `user_version=2`；单测 `v1_database_migrates_and_keeps_session` 通过。
- `drain_deferred` / 启动恢复：`set_zoom` 或 `set_muted` 返回 Err 时回退 TabRec（zoom=默认、muted=false），不放任状态说已应用；非阻塞。
- 未做（明确边界）：**自定义 Link/Image/Edit/Page 网页右键菜单仍未做**（保留 WebView2 原生菜单）；**跨进程重启验收**（第一次启动写 session→关进程→第二次启动对照 controller readback）仍未新增，现有 review 只同一进程 SQLite+当前 controller 读回（`REVIEW_SESSION` / `REVIEW_DUP_INHERIT` / `REVIEW_REOPEN_INHERIT`）。

### 本轮验证（最终代码）

- `npm run verify` → TypeScript + ESLint OK，4 files **46 passed**（新增 Win 断言仍在 lib-review 内）。
- `cargo test --workspace` → ehone-browser-3 bin 1、ehone-core **34**、ehone-engine **1**、ehone-store 5、legacy_import 6，全过。
- `tests/s3/run-s3-review-autotest.ps1` → `driver: S3 REVIEW ALL PASS elapsed=55764ms`；日志含：
  `REVIEW_PRIVATE_HISTORY=true hist_leak=false ac_leak=false`、
  `REVIEW_PRIVATE_HISTORY_AFTER_NORMAL=true has=true ac=true`、
  `REVIEW_CLEAR_CACHE_ONLY=true add=true before=1 after=1`、
  `REVIEW_CLEAR_COOKIES_ONLY=true cmd=true after=0`、
  `REVIEW_CLEAR_BOTH=true add=true cmd=true after=0`、
  `REVIEW_CLEAR_HISTORY_DOWNLOADS_ONLY=true add=true cmd=true cookie_after=1`。
- 回归：S3 `ALL PASS required AC=true elapsed=4353ms`；S1 `ALL PASS ... elapsed=15125ms`；S2 phase1/phase2 `ALL PASS`。
- 新构建 `npm run build` 生成 `dist/assets/index-BfTsCe4V.js` 等（前端本轮只改提示文案/拒绝 Win，无 bundle 语义变化）。

## 2026-12-26 追加：Chrome 风格补充建议第一批（仅代码 + 静态测试）

按用户要求本轮**不启动浏览器、不跑真实窗口驱动**，只做代码和静态测试。范围取建议里的“先关 P0”剩余项：

- **站点权限中心（P0）**：store 新增 `site_permissions_list/site_permission_set/site_permission_delete`（复用 `site_permissions(origin,feature,decision,updated_at)` 表）；engine 接 `ICoreWebView2::add_PermissionRequested`，按 `feature|origin` 查内存决策并 `SetState(ALLOW/DENY)`，**无记录默认 DENY**；state 启动加载 DB 决策并在 `set_site_permission/reset_site_permission` 热更新；commands `permission_list/permission_set/permission_reset` 已注册。App 的地址栏 security 图标改为 `site-info-btn` → `site-info-modal`（origin、HTTPS/HTTP、7 类权限：摄像头/麦克风/位置/通知/剪贴板/自动播放/其他传感器，允许/拒绝/重置，底部“站点权限中心”链接）；`InternalPage pages` 新增 `permissions` 页，设置页有 `open-permissions-page` 入口，`internal_snapshot('permissions')` 可用。IPC `permissionList/permissionSet/permissionReset` 已加。
- **异常退出恢复（P0 一部分）**：state 用 meta `runtime_clean`：启动时若上次为 `0` → `crashed_last_run=true` 并强制 `restore_last_session`；启动后写 `0`，`WindowEvent::CloseRequested` → `mark_clean_shutdown()` 写 `1`。`BrowserSnapshot.crashedLastRun` 暴露；App 显示 `crash-recovery-bar`（带 `crash-recovery-ack` → `ack_crash_recovery`），明确“私密标签不会恢复”。（真实 kill/重启的端到端证据仍待下轮 Windows 驱动；本轮只做代码/单测。）
- 同时修用后的编译/单测：`cargo test --workspace` → bin 1、ehone-core 34、ehone-engine 2（新增 permission origin/kind + browsing kind 旧测）、ehone-store 6（新增 site_permissions roundtrip）、legacy_import 6，全过；`npm run verify` → 5 files, **49 passed**（新增 `permissions.test.ts` + site-info modal test + crash banner test）；`npm run build` → `dist/assets/index-DhLczl7_.js 191.75kB`、`index-B4MA3EVd.css 17.03kB`；`cargo build -p ehone-browser-3` → Finished dev。
- **未做（本轮不冒充）**：建议中 P1/P2 其他项全部未做（下载管理细化、标签组、书签导入导出、打印/PDF、书签文件夹 UI、多配置文件等）；`PermissionRequested` 的运行时行为、权限设置后页面实际 allow/deny、崩溃强杀重启恢复都**没有真实窗口验证**（等用户不再玩游戏后再跑）。站点权限 UI 中“弹窗权限”未映射 WebView2 permission kind，文案说明由 NewWindowRequested 接管。

## 2026-12-26 追加：Chrome 风格补充建议第二批（仅静态）

在上一条“第一批”基础上继续补 P1 中可静态闭环的项（仍按用户要求未启动浏览器/未跑真实窗口）：

- **地址栏建议**：App 输入时调用现有 `omnibox_query`（120ms debounce），`omnibox-suggestions` 下拉支持 ArrowUp/ArrowDown 高亮、Enter 选 URL 或仍 commit 文本、Escape 关闭；每条有 `ac-remove-N` 删除调用 `suggestion_dismiss`（新增 store `history_delete_url` + state `dismiss_suggestion` + command，删 history 后 `refresh_autocomplete` 不再出现）。打开建议时 `overlayHidesContent` 包含 acOpen，避免 native content 压住下拉。`s3-review.test.tsx` 增键盘选择和单条删除两条。
- **书签文件夹 / 导入导出**：InternalPage 收藏页新增文件夹过滤 `bookmark-folder-filter`、每条的 folder 显示、编辑 modal 的 folder 字段（App书签 modal 也补 folder）、`bookmark-export-html` 走 Netscape Bookmark HTML（`src/lib/bookmarkHtml.ts::bookmarkToNetscapeHtml`，Blob 下载）、`bookmark-import-file` 用 `DOMParser` 解析 Chrome 格式 HTML 后 `bookmark_import_items` 批量 `bookmark_add`（新 command/state `import_bookmarks`）。`bookmarkHtml.test.ts` 2 条 roundtrip/Chrome 格式通过。
- **静态验证**：`npm run verify` → **6 files, 53 passed**；`cargo test --workspace` → bin 1、ehone-core 34、ehone-engine 2、ehone-store 6、legacy_import 6 全过；`npm run build` → `dist/assets/index-DmFQsz3E.js 196.30kB` / `index-Bx_EC6sm.css 18.28kB`；`cargo build -p ehone-browser-3` → Finished dev。
- **仍未做 / 不冒充**：文档 P1 的下载管理器（只有静态 download 行展示，无 pause/resume/cancel）、标签组、页面右键自定义菜单（仍 WebView2 原生）、打印/PDF；P2 全部（多配置文件、扩展、密码、同步、翻译、侧栏等）仅为评估项未开始。所有新 UI/IPC/WebView2 权限行为继续待真实窗口复测（本轮未跑）。

- 第三小补：标签右键菜单新增「关闭其他标签页」（state close_other_tabs 保 pinned 不关；command tabs_close_others + IPC tabsCloseOthers + App 菜单项）。静态验证仍 53 passed / cargo same；未真实窗口测。

- P1.1 地址栏与搜索：settings 新增 `search_template_custom`；`url_input::resolve_with_template` 支持自定义 `{q}` 模板并保留 URL 识别；设置页 `set-search-template` 输入 + `search-template-reset` 清空恢复内置；新增 Rust 单测。`npm run verify` 53 passed；ehone-core 35 passed。

- P1.2 下载管理器第一步（静态）：engine 接 `ICoreWebView2_4::add_DownloadStarting`，保存 `ICoreWebView2DownloadOperation`，订阅 `BytesReceivedChanged`/`StateChanged` 发 `DownloadStarted/DownloadUpdate`；state 写入 downloads 表并 emit `downloads://changed`；新增 `download_action`（pause/resume/cancel）+ IPC；InternalPage 下载页显示状态/字节/百分比/进度条及暂停/继续/取消按钮。`npm run verify` 53 passed；cargo 全过。未做：下载位置选择、重试/打开文件/所在目录、速度计算；真实下载未验证。

- P1.3 标签管理 + P1.5 右键 + P1.6 打印：schema v3 `tab_groups`（持久化 tabIndex/name/color），state tab_groups 快照 groupName/groupColor/duplicate；`tabs_set_group/tabs_clear_group`、右键加入/移出组、tab 组色块与“重复”标记；`ContextMenuRequested` 除 edit 外 `SetHandled(true)`，App 监听 `browser://context` 显示自定义 `web-context-menu`（link 新标签/复制链接、image 复制/打开图片、selection 复制/搜索、page 后退/前进/刷新/打印）；新增 `ICoreWebView2_16::ShowPrintUI` 的 `print_page`。`npm run verify` 53 passed；cargo 全过。仍未做：PDF 导出/保存页面、下载位置/重试/打开目录、标签组改名/颜色选择 UI。

- P1 剩余边界补齐（静态）：下载目录设置 `download_dir` → engine `SetResultFilePath`；`download_retry`/`download_open`（打开文件、所在目录）；`print_to_pdf` → `save_pdf` 命令 + page context 菜单“保存为 PDF”；标签组支持 prompt 改颜色/改名（同一 group_add prompt）；书签 overflow 菜单（>30 项）、重复清理 `bookmark_dedupe`、HTML5 drag reorder `bookmark_reorder`（store sort_order）、设置模板。`npm run verify` 53 passed；cargo 全过。未做真实窗口验证。

- P2：7 项全部完成可行性评估/范围决策，见 `docs/S3-P2-DECISIONS.md`（导入限定支持 Bookmarks HTML；其余 6 项明确不支持/延后，不留半成品入口）。

## 2026-12-26 追加：fc1714e 验收整改（静态）

- 私密新窗口：`TabEvent::NewWindowRequested(url, private_)`，私密来源创建 private tab并 commit；私密 DownloadStarted/DownloadUpdate 直接 return 不写 downloads 表。
- 书签导入：`isSafeBookmarkUrl` 仅允许 http/https（parser+state 双重过滤）；parser 改栈式 DL 嵌套解析保留根层/嵌套 folder；state 返回 `{imported,skipped,invalid}`，重复 URL 默认跳过不覆盖，>5000 条/2MB 拒绝；新增 nested/scheme 单测。
- 收藏栏 overflow：`.eh-bookmarkbar{overflow:visible;z-index:40}`，`bmOverflow` 纳入 overlayHidesContent（临时隐藏 native content），Escape/外点关闭。
- 小修：engine_hint 选择填 `hint` 不误搜；bookmark 建议删除不再删 history；模板 input key 随值重挂并对前/后端校验 http(s)+{}；permission 补齐 file_read_write/multiple_downloads/local_fonts；清理 profile 失败返回 partial/error 不再丢已删 SQLite 状态；ContextMenu edit 不再弹 React page menu、音视频有媒体菜单、link selection 加复制。
- 静态：npm verify 6 files/54 passed；cargo test 1+35+2+6+6 全过。`npm run build` 通过（`index-DmFQsz3E.js`→请以实际产物为准）。真实窗口验收仍待跑。

- fc1714e 验收后续：补标签组共享改名/颜色同步与 private 索引对齐、关闭重开组恢复；下载目录 create_dir_all + SetResultFilePath 错误不再采用、PDF 毫秒文件名 + 可选另存路径 prompt；face context edit 不再 React 菜单、音视频/selection 菜单补项。`npm run verify` 54 passed；cargo 1+35+2+6+6 全过。真实窗口验收仍待。
