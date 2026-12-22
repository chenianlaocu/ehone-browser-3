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
| AC-19 | Intro 4 步（1→2→3→3）+ intro_completed | `S3_AC19_AC=true` |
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
npm run verify → 7 tests passed (App.test: 4 S2 + 3 S3 UI), typecheck/lint OK
S1/S2 autotest → 仍 ALL PASS exit 0（回归）
DPI150 probe → topOffset 177 (= (88+30)*1.5)，DPI150_OK=true
```

## 已知边界（不谎报）

- 右键菜单：S3 实装 `context_menu_model`（5 类）+ tab 右键 React 菜单；WebView2 `ContextMenuRequested` 的页面级事件桥接未接线（S4 深水区）。
- Find 的计数/回绕是 ehone-core 纯函数 + FindBar UI；WebView2 `window.find` 原生高亮未接线（S4）。
- 快捷键的 keydown 在 App 主窗内生效；网页内 `AcceleratorKeyPressed` 仍待 S4。
- S3 验证为 state-level selftest + 主窗口截图/单测；未做 1024×700/1440×900/1920×1080 三档视觉全覆盖。
- Intro 只实现 4 步 modal 骨架（文案/步骤切换），未做首次引导完整插画。