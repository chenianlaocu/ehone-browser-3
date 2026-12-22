# S1–S2 Remaining-Fixes 修复对照（2026-12-22）

对应外部审查 `ehone-remaining-fixes-report.md`（7 项），基线 main `ad2aedba1b284bf8e933138f0d115493cba155df`。
本轮按建议顺序修复全部 7 项（含 2 个 P3）。

| # | 项 | 结果 | 证据 |
|---|---|---|---:|
| 1 | 显式搜索对常见 TLD 仍按 URL 处理（P2） | 已修 | `resolve()` 的 `@alias` 分支改走 `search::build_search_url`；`build_search_url` 始终 `quote_plus` 填模板，不走 URL 启发式。新测试 `explicit_search_override_never_url_heuristic` + `build_search_url_never_uses_url_heuristic`；`cargo test -p ehone-core` 19 passed |
| 2 | S1 驱动 required 没含 AC-05（P1） | 已修 | `run-s1-autotest.ps1` required 加 `AC05_NEWWINDOW_AS_TAB`，并要求日志里该行恰好 1 条；`-Simulate ac05_missing` / `ac05_false` → exit 1；正常 → exit 0 |
| 3 | S2 六页 IPC 只查首个子串（P2） | 已修 | `selftest_s2::ipc6_all_ok` 解析 `IPC_LOG` JSON，`settings/history/bookmarks/downloads/version/pages` 六项均须为 true，缺字段/解析失败判 false。六页逐一 `-IpcFault <page>`（`EHONE_S2_IPC_FAULT`）→ phase1 FAIL exit 1；正常 AC11=true；新 1 个单测含 6×false/6×missing |
| 4 | 部分 legacy 导入时 session 仍被旧内存覆盖（P1） | 已修 | `LegacyReport.session_imported`（session.json 解析并写入才 true）；`state::legacy_import` 只看它决定 `suppress_persist`，不再看任意 errors。新 `run-s2-legacy-partial.ps1`：valid session + corrupt history → 报告含 history.json error，store session=2、重启恢复 2 tabs active=2，exit 0；legacy_import.rs 新单测 |
| 5 | Legacy 书签单条写失败被吞（P2） | 已修 | 书签循环改 `match tx.execute(...)`：失败 push 到 `rep.errors`（含 `bookmarks[i]`+url），不再静默；整体 `import_v2=partial`。新单测用 SQLite trigger 注入一条失败：bookmarks=1、errors 可定位、partial；去掉 trigger 重跑=2 |
| 6 | 150% DPI 回归未做（P3） | 已做 | 新 `tests/s1/run-s1-dpi150-probe.ps1`（DisplayConfigSetDeviceInfo scale rel=2 → GetScaleFactorForMonitor=150、GetDpiForWindow=144）：S3 后 bookmark bar 默认显示：start 1800x1200 client / child 1800x1023 / topOffset 177；resize 1200x800→client1178x744 child1178x567 top 177；resize 1000x700→client978x644 child978x467 top 177；`DPI150_OK=true`；截图 screenshots/s1-dpi150-probe.png；log s1-dpi150-probe.log；finally 恢复原 scale（scaleFactor=125） |
| 7 | 前端无独立 test/lint 入口（P3） | 已做 | package.json 加 `typecheck`=`tsc --noEmit`、`lint`=`eslint .`、`test`=`vitest run`、`verify` 三连（任一失败非零）；新增 `vitest.config.ts`、`eslint.config.js`、`src/__tests__/app.test.tsx` 4 tests：listen 先于 browserSnapshot、事件优先于旧首快照、IPC reject → error-bar、地址栏 Enter → omnibox_commit；`npm ci` → `npm run verify` exit 0（4 passed） |

## 顺带修的一个真问题（#3 的 fault 跑出来）

`drain_deferred` 在持有 `STATE` RefCell 借用时调用 `Engine::new_tab`（内部 wait_with_pump 会泵 WebView2 消息）→ 重入的 `internal_snapshot` Tauri command 调 `state::with_state` → `RefCell already borrowed` panic（0xC0000409，进程崩）。
修：`drain_deferred` 先把 AppState `take()` 出来、调用完放回；`with_state` 改 `try_borrow_mut()`（拿不到返回 None 不 panic）；selftest JS 失败页 200ms 重试一次。修后 6 个 IPC fault 都干净 `missing or false AC11_INTERNAL_PAGES_IPC` exit1（无崩溃）。

## 本轮验证（真实输出）

- `cargo test --workspace`: ehone-core 19 / ehone-store lib 4 / legacy_import 6 / ehone-browser-3 1 = 30 passed
- `tests/s1/run-s1-autotest.ps1` → `driver: ALL PASS required AC=true elapsed≈15.0s` exit 0；`AC05_NEWWINDOW_AS_TAB=true`
- `tests/s1/run-s1-autotest.ps1 -Simulate ac05_missing|ac05_false` → exit 1（`missing or false AC05_NEWWINDOW_AS_TAB`）
- `tests/s2/run-s2-autotest.ps1` → phase1 PASS / phase2 PASS / ALL PASS exit 0
- `tests/s2/run-s2-autotest.ps1 -IpcFault <6 pages>` → 6/6 exit 1 → `tests/s2/out/s2-ipc-fault-results.txt`
- `tests/s2/run-s2-legacy-partial.ps1` → `driver: LEGACY PARTIAL ALL PASS` exit 0
- `tests/s1/run-s1-dpi150-probe.ps1` → DPI150_OK=true exit 0
- `npm run verify` → typecheck + lint + vitest 4 passed exit 0
- `npm run build` → 通过

## 文件
- 代码：crates/ehone-core/src/{url_input,search}.rs；crates/ehone-store/src/lib.rs；crates/ehone-store/tests/legacy_import.rs；src-tauri/src/{state,commands,selftest_s2}.rs
- 驱动：tests/s1/run-s1-autotest.ps1；tests/s1/run-s1-dpi150-probe.ps1；tests/s2/run-s2-autotest.ps1；tests/s2/run-s2-legacy-partial.ps1
- 前端：package.json、package-lock.json、vitest.config.ts、eslint.config.js、src/__tests__/app.test.tsx