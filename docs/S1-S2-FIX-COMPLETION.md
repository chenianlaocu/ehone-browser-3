# S1–S2 Fix Report 修复对照（2026-12-22）

对应外部审查 `ehone-s1-s2-fix-report.md`（14 项）。本轮按建议顺序修复 P1×4 + P2×8；P3×2 未做（见尾部）。

| # | 项 | 结果 | 证据 |
|---|---|---|---:|
| 1 | 自动验收失败/超时要非零退出 | 已修 | 两驱动 fail-closed + `-Simulate false_ac/missing_done/early_exit` 实测 exit 1、正常 exit 0 |
| 2 | legacy 导入 session 被旧内存覆盖 | 已修 | 导入成功后 `suppress_persist`（pump_and_emit 跳过 persist 一次） |
| 3 | legacy 导入事务化/错误分类 | 已修 | `unchecked_transaction` 单事务；`LegacyReport.errors`（缺失不报错/读取失败/JSON 坏）; 3 新测试 |
| 4 | private 过滤后 active 索引 | 已修 | 原索引→新索引映射 + fallback first non-private; 4 case 测试 |
| 5 | 带点号词误判为网址 | 已修 | `looks_like_url`；`foo.bar`→搜索, example.com→URL; 新测试 |
| 6 | 标签/导航 IPC 错误统一显示 | 已修 | App.tsx `run()` 统一 busy+setErr；所有 handler 接入 |
| 7 | 首次 snapshot/监听竞态 | 已修 | 先 register listen 再 browserSnapshot，`gotEvent` 时不让旧初始值覆盖 |
| 8 | 地址栏读 settings.search_engine | 已修 | `omnibox_commit` 读设值（无效回退 bing）；`S2_SEARCH_ENGINE_USED=true` |
| 9 | settings_set_patch 写失败保持原状态 | 已修 | `Store::settings_replace_all` transaction; 失败 return Err 不改内存 |
| 10 | 书签/历史后刷新 autocomplete | 已修 | bookmark_add/delete/history_delete/clear 成功即 refresh; `S2_AUTOCOMPLETE_AFTER_BOOKMARK=true` |
| 11 | 持久化最新 URL + restore_last_session | 已修 | UrlChanged/LoadingCompleted 事件后 persist；init 按 restore_last_session |
| 12 | 强化 S2 selftest 与 AC 对齐 | 已修 | 完整 tab set (1 newtab+6 internal+1 web=8)/active/URL/settings persist; IPC 六页 via eval; AC10..12 新断言 |
| 13 | 150% DPI 与真实窗口回归 | 未做 | P3，留待后续 |
| 14 | 测试入口与文档质量 | 部分 | 文档更新本文件/ S2-VERIFICATION 数字修正；未加 npm test 入口 |

## 验证（真实）

- 正常：`tests/s1/run-s1-autotest.ps1` → `driver: ALL PASS required AC=true ... exit 0`
- 正常：`tests/s2/run-s2-autotest.ps1` → phase1 PASS/phase2 PASS/ALL PASS exit 0
- 失败模拟（各三）：`-Simulate false_ac|missing_done|early_exit` → exit 1（S1/S2 都）
- `cargo test -p ehone-store`: 4 unit + 4 legacy_import = 8 passed
- `cargo test -p ehone-core`: 17 passed
- **新日志 token**: `S2_SEARCH_ENGINE_USED=true`, `S2_BOOKMARK_ADD_COMMAND=true`, `S2_AUTOCOMPLETE_AFTER_BOOKMARK=true`, `AC11_INTERNAL_PAGES_IPC=true`, `AC10_SESSION_RESTORE_PREP=true n=1 internal=6 web=1 active_web=true`, `AC10_SETTINGS_PERSISTED=true`, `AC12_AC_MATCH=true`

## 仍存（P3）
- 150% DPI 未测；无 npm test/lint 脚本。

2026-12-22: remaining-fixes-report 7 项已修 → docs/S1-S2-REMAINING-FIX-COMPLETION.md
