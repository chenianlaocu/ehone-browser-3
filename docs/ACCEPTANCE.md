# ACCEPTANCE — Ehone Browser 3.0 验收映射（v0.1，2026-12-21；S2 更新 2026-12-22；S3 更新 2026-12-22）

S2 已完成（见 docs/S2-VERIFICATION.md）；S3 已完成（见 docs/S3-VERIFICATION.md）

> 指南 §10.4 要求：按 F01–F43 每行：旧功能 → 新测试 → 状态（未开始/通过/不适用）。
> 当前只到 S1（最小可用壳）。**未开始 = 未实现/未验证，不得当作通过。**
> S1 的 AC-01~05 在 `docs/S1-VERIFICATION.md` §AC 定义。

| ID | 旧功能（ProjectBrim 2.0.2） | 新测试 / 证据 | 状态 |
|---|---|---|---:|
| F01 | 主窗口 + 多标签 | `tests/s1/out/s1-autotest.log` STEP1（5 tabs）+ screenshot s1-01 | 通过（S1） |
| F02 | 顶部工具栏 | React Chrome 骨架：back/forward/reload/home + omnibox 截图；其余按钮占位 S2+ | 通过（S1 骨架） |
| F03 | 底部状态栏 + 加载进度 | — | 未开始 |
| F04 | 标签操作（拖动/预览/垂直/固定/静音/重复/reopen） | S3: `S3_AC13_AC=true`（pin/mute/duplicate/reopen/reorder/preview/vertical_tabs） | 通过（S3） |
| F05 | 标签关闭保护（pinned、关最后自动新标签） | S3: pin 后 close 被阻止 `S3_AC13_PIN=true`；空表 newtab（S1） | 通过（S3） |
| F06 | 新窗口/多窗口 | — | 未开始 |
| F07 | 会话保存/恢复 | S2: session save/load + autotest AC10 | 通过（S2） |
| F08 | 启动 warmer | — | 未开始 |
| F09 | 全屏/Alt+Home/Ctrl1..9 | S3: F11→window_toggle_fullscreen + state.fullscreen（`S3_AC17_FULLSCREEN=true`） | 部分（S3 全屏） |
| F10 | ensure_url | `cargo test -p ehone-core url_input::tests::resolve_guide_10_1_cases` / `ensure_url_legacy_cases` | 通过（S1） |
| F11 | 7 搜索引擎 + aliases + @override | `cargo test -p ehone-core search::tests::*`、`url_input::tests::engine_override_cases` | 通过（S1） |
| F12 | 地址栏自动补全 | S2: autocomplete.rs tests + omnibox_query command | 通过（S2 后端 v1） |
| F13 | ehone:// 内部命令 | — | 未开始（S2） |
| F14 | 新标签页 NewTab | screenshot s1-01 / `newtab-page` React 页（时钟/问候/搜索/6 磁贴） | 通过（S1） |
| F15 | 页内查找/缩放/全屏 | S3: `S3_AC17_FIND/ZOOM/FULLSCREEN=true`；find.rs/zoom_step/FindBar | 通过（S3 state+core） |
| F16 | 书签 | S2 data + S3 bookmark bar/star: `S3_AC14_AC=true` | 通过（S2+S3 书签栏） |
| F17 | 历史 | S2: history table + InternalPage | 通过（S2 数据层 v1） |
| F18 | 下载（表） | S2: downloads table + downloads page v1 | 通过（S2 表）/未开始（S4 下载） |
| F19 | 下载安全 | — | 未开始 |
| F20 | 下载动作 | — | 未开始 |
| F21 | 下载页派生字段 | — | 未开始 |
| F22 | 权限请求条 | — | 未开始（S4） |
| F23 | 外部协议 | — | 未开始 |
| F24 | 导航安全 | — | 未开始 |
| F25 | 私密标签（独立 UDF） | S0 spike 已证 UDF 能力（见 S0-SPIKE-REPORT），S1 未接 | 未开始（S4） |
| F26 | 安全指示 | 仅 omnibox 用 https 锁/警告 icon（S1），证书未做 | 未开始 |
| F27 | 清除浏览数据 | — | 未开始 |
| F28 | Cookie | 默认 UDF = `%LOCALAPPDATA%\EhoneBrowser\WebView2\Default`（S1 单 profile） | 未开始 |
| F29 | 加密（真） | — | 未开始 |
| F30 | 阅读模式 | — | 未开始 |
| F31 | 翻译 | — | 未开始 |
| F32 | 页面工具 | — | 未开始 |
| F33 | 右键菜单 | S3: context_menu_model 5 类 + tab 右键菜单 `S3_AC15_AC=true` | 部分（S3 model/UI；WebView2 事件 S4） |
| F34 | 媒体播放器 | — | 未开始 |
| F35 | 开发者工具 | Settings AreDevToolsEnabled=true（S1），无入口 | 未开始 |
| F36 | 性能仪表盘 | — | 未开始 |
| F37 | 主题 4 模式 | S3: theme.rs 4 模式+schedule `S3_AC18_AC=true`；light/dark shots | 通过（S3） |
| F38 | 自定义字体 | S3: font_size/custom_font_family settings + CSS var `S3_AC20_AC=true` | 部分（S3 settings） |
| F39 | 设置页 | S3: 可编辑 settings 全分组（基础/主题/标签/开发者/DNS/隐私/快捷键/版本） | 通过（S3） |
| F40 | 快捷键 | S3: shortcuts.rs 11 defaults + conflict `S3_AC16_AC=true` | 通过（S3 core） |
| F41 | 首次引导 | S3: 4步功能向导 + intro_apply/restart `S3_AC19_AC=true` | 通过（S3 功能） |
| F42 | 检查更新 | — | 未开始 |
| F43 | 其他 | — | 未开始 |

## S1 定义的 AC-01~05（本轮 gate 用）

- **AC-01 五标签**：初始 1 个 NewTab；`tabs_create` ×4 → tabs=5，全部 newtab；`tabs_close(2)` 后 4。→ `AC01_FIVE_TABS=true` / `AC01_AFTER_CLOSE_COUNT=4`
- **AC-02 标签切换**：`tabs_activate(2)` 后 snapshot.active=2，再切回 1。→ `STEP8_ACTIVE_IS_2=true`
- **AC-03 地址栏可搜**：`omnibox_commit("hello world")` → url `https://www.bing.com/search?q=hello+world`。→ `AC03_ADDRESS_SEARCH=true`
- **AC-04 前进/后退/刷新**：p1→p2 后 nav_back→p1、nav_forward→p2、nav_reload→p2 (loading=false)。→ `AC04_BACK_TO_P1=true` `AC04_FORWARD_TO_P2=true` `AC04_RELOAD_OK=true`
- **AC-05 单测**：`cargo test --workspace` 7 passed（ehone-core）+ `npm run build` (tsc) pass。→ 见 S1-VERIFICATION
