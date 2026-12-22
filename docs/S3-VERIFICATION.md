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
