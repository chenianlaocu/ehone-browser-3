# Ehone Browser 3.0 — Tauri 2 + WebView2

Remote: https://github.com/chenianlaocu/ehone-browser-3 (private)

状态：**S3（Chrome 完整度）— 已达成（2026-12-22）**。S0/S1/S2 已达成。

S0 结论（详见 docs/S0-SPIKE-REPORT.md）：
- ADR-001 接受 **方案 B：Tauri 窗口壳 + 直接 WebView2 COM**（每个 tab 一个 CoreWebView2Controller；Tauri `unstable` child webview 不用）。
- 目标机实测 WebView2 Runtime **159.0.4402.72**；Gate 的 min Runtime 定为 **92.0.902.49**（官方 API 引入 build 推论，低版本未实机回测）。
- Spike 已过：主 Tauri window + 1 content controller (child HWND container) + 1 overlay popup (WS_POPUP)。
  private UDF（独立 env，cookie 互不可见，退出删除 ok）、DownloadStarting（SetResultFilePath/SetHandled → COMPLETED 49B）、PermissionRequested deferral（1500ms 后 SetState(ALLOW) → 页面 S0-GEO-ALLOWED）。
- 下一阶段入口 = **S1**（最小可用壳）；前置：读完 docs/ADR-001-tab-engine.md + docs/S0-SPIKE-REPORT.md 的 §7 坑清单。

只读基线（未改动）：
- `D:\Documents\Playground\ehone-browser\docs\TAURI2_WEBVIEW2_REWRITE_GUIDE.md` — 唯一施工规范
- `D:\Code\Python\py浏览器\ProjectBrim.py` — 行为圣经（2.0.2）
- `D:\NDM_Down\Lframe.css` — Lframe v3.1.0，唯一设计基线（指南 §7.2 的 v3.0.3 token 已过时，禁止照抄）

## 布局（S0）

| path | 内容 |
|---|---|
| `docs/ADR-001-tab-engine.md` | ADR-001：Tauri child webview (A) vs 直接 WebView2 COM (B) → 选 B |
| `docs/S0-SPIKE-REPORT.md` | S0 WebView2 能力 spike 报告（runtime 版本 + 每个 API 的日志/截图 + min Runtime + z-order/focus） |
| `docs/S0-VERIFICATION.md` | 验证命令与真实输出、失败与复现步骤 |
| `docs/LFRAME_v3.1.0.css` | 唯一设计基线（原样副本） |
| `docs/LFRAME_NG_v3.0.3.css` `docs/EHONE_PAGES_v2.0.2.css` `docs/EHONE_NEWTAB_v2.0.2.css` | 从 ProjectBrim.py 提取的 3 个 CSS（历史参考） |
| `docs/S0-CSS-EXTRACTION.md` / `docs/SHA256SUMS.txt` | 提取与 hash 记录 |
| `crates/ehone-core/` | 纯 domain（S0 空壳，无 Tauri/Windows 依赖） |
| `crates/ehone-engine/` | WebView2 adapter（S0 空壳，安全边界） |
| `src-tauri/` | Tauri 主应用壳（S0 空壳） |
| `src/` | React 前端（S0 空壳） |
| `spikes/wv2-spike/` | S0 WebView2 能力 spike 的可运行 Rust/Tauri 程序与证据 |

## 跑 S0 spike

```powershell
cd D:\Code\ehone-browser-3
cargo build -p wv2-spike
D:\Code\ehone-browser-3\spikes\wv2-spike\run\spike.ps1        # 见 docs/S0-VERIFICATION.md
```

证据：`spikes/wv2-spike/run/logs/spike.log`、`spikes/wv2-spike/run/screenshots/*.png`。


## S1（当前）

- React Chrome 骨架 + NewTab：src/（
pm run build → dist/）
- Rust: crates/ehone-core（url_input/search + 7 tests）、crates/ehone-engine（S1 TabEngine）、src-tauri/src/{state,commands,selftest}.rs`n- 验收：docs/S1-VERIFICATION.md、docs/ACCEPTANCE.md；驱动 	ests/s1/run-s1-autotest.ps1`n

## S2（当前）

- `crates/ehone-store`（rusqlite）：SQLite migration v1 + 全套表 + legacy 只读导入 + session
- `crates/ehone-core`：settings normalize + autocomplete（打分/拼音表）
- `src-tauri`：store 接入、InternalPage v1、omnibox_query、settings_set_patch、bookmark/history 命令
- `src/pages/InternalPage.tsx`：Settings/History/Bookmarks/Downloads/Version/Pages
- 验收：docs/S2-VERIFICATION.md（AC-06~12）；驱动 tests/s2/run-s2-autotest.ps1

## 2026-12-22 S1–S2 remaining fixes
- 7 项全修（含 150% DPI、npm run verify）→ docs/S1-S2-REMAINING-FIX-COMPLETION.md
- 前端入口：npm run typecheck | npm run lint | npm run test | npm run verify

## S3（Chrome 完整度，2026-12-22）
- tab full（pin/mute/duplicate/reopen/reorder/preview/vertical）；书签栏；context_menu_model；shortcuts+conflict；find/zoom/fullscreen；theme 4+schedule；Intro 4步；font_size/custom_font_family
- 验收：docs/S3-VERIFICATION.md（AC-13~20）；驱动 tests/s3/run-s3-autotest.ps1；主题截图 tests/s3/out/screenshots/s3-theme-{light,dark}.png
