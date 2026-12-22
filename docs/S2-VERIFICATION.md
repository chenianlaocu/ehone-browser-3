# S2 验证记录（数据底座）

- 日期：2026-12-22
- Gate：S2 —— SQLite 全套 migration；legacy JSON 只读导入；bookmarks/history/downloads 表；autocomplete+拼音；session 保存/恢复；InternalPage 路由 v1：NewTab/Settings/History/Bookmarks/Downloads/Version
- Exit criteria：重启恢复非 private session；导入 fixtures 全部正确；AC-06~12；1000 history 输入 <50ms（基准）

## 落地

- `crates/ehone-store/src/lib.rs` — rusqlite bundled；`PRAGMA user_version=1` migration：meta/settings/bookmarks/history/history_visits/downloads/site_permissions/sessions（指南 §5.2 全表）+ bookmarks/history(session) CRUD + `import_legacy_dir`（只读、report、meta.import_v2）。
- `crates/ehone-core/src/settings.rs` — default_settings + normalize（clamp/布尔宽容/legacy theme migration/未知键保留）。
- `crates/ehone-core/src/autocomplete.rs` — 打分公式照 ProjectBrim L8525-8590；`_COMMON_PINYIN` 183 对（从 ProjectBrim AST 原样生成 pinyin_table.rs）；AutocompleteIndex：前缀命中→去重→max12→模糊 fallback。
- `src-tauri/src/state.rs` — Store 接入：db `%USERPROFILE%\.EhoneBrowser\v3\ehone.db`（env EHONE_DATA_DIR 可覆盖）；settings load/save；每次事件后 session_save；LoadingCompleted 记录 history 并 refresh_autocomplete；InternalPage 类型 + open_internal + internal_snapshot；settings_set_patch；legacy_import。
- 新 commands：internal_snapshot / omnibox_query / settings_set_patch / legacy_import / bookmark_add / bookmark_delete / history_delete / history_clear / open_internal。
- React：`src/pages/InternalPage.tsx`（settings/history/bookmarks/downloads/version/pages 六页）+ `src/styles/internal.css`；工具栏 4 按钮 + NewTab 底部链接打开内部页。
- `src-tauri/src/selftest_s2.rs` + `tests/s2/run-s2-autotest.ps1`（phase1 同 EHONE_DATA_DIR → phase2 重启）。

## 验证命令与真实输出

### 1) 单测（cargo test --workspace）

```
ehone_core      : 16 passed; 0 failed
ehone_store lib : 4 passed; 0 failed
legacy_import   : 1 passed; 0 failed
其余            : 0 tests (ok)
```
单测覆盖：schema_v1_creates_all_tables / bookmark_add_upsert_and_delete / history_merge_and_cap / session_roundtrip / legacy_import_counts_and_readonly / settings tests / autocomplete tests.

### 2) 1000 history 基准

```
$ cargo test -p ehone-core benchmark -- --nocapture
BENCH_1000_HISTORY per_query_ms=0.089
test result: ok. 1 passed; 0 failed; ...
```
（阈值 50ms，实测 0.089ms）

### 3) S2 autotest（phase1 → phase2 同 EHONE_DATA_DIR）

```
driver: phase 1 started pid=26244
driver: phase 1 done-seen=True elapsed=3843ms
driver: phase 2 started pid=23956
driver: phase 2 done-seen=True elapsed=3138ms
driver: done
```
`tests/s2/out/s2-autotest.log` 关键行：
```
S2_SETTINGS_SET=true
S2_SEARCH_ENGINE_USED=true
S2_OPEN_INTERNAL_SETTINGS=true
S2_INTERNAL_PAGES_COUNT=6
S2_BOOKMARK_ADD_COMMAND=true
S2_AUTOCOMPLETE_AFTER_BOOKMARK=true
AC11_INTERNAL_PAGES_IPC=true
S2P1_FINAL tabs=8 active=Some(9) ...
AC10_SESSION_RESTORE_PREP=true n=1 internal=6 web=1 active_web=true
S2_AUTOTEST_DONE_1
S2P2_RESTORED tabs=8 active=Some(8) ...
AC10_SESSION_RESTORE=true tabs=8 n=1 internal=6 web=1 active_web=true
AC10_SETTINGS_PERSISTED=true
AC12_AC_MATCH=true
S2_AUTOTEST_DONE_2
```

## AC-06~12（S2 gate 用）

| AC | 定义 | 证据 |
|---|---|---:|
| AC-06 | SQLite migration：user_version=1，8 张表全在 | `cargo test -p ehone-store schema_v1_creates_all_tables` ok |
| AC-07 | legacy fixtures 全部正确（bookmarks2/history2/downloads1/settings3/session_tabs2, private skipped, 源文件不变） | `cargo test -p ehone-store --test legacy_import` ok |
| AC-08 | bookmarks upsert/delete + history merge/cap 1000 | unit tests ok |
| AC-09 | autocomplete 打分/去重/max12 + 拼音 lsjl | unit tests ok |
| AC-10 | 重启恢复非 private session：8 tabs = 1 initial NewTab + 6 internal (settings/history/bookmarks/downloads/version/pages) + 1 web(p1)，active=web p1 | S2 autotest `AC10_SESSION_RESTORE=true tabs=8 n=1 internal=6 web=1 active_web=true` |
| AC-11 | InternalPage 路由 v1：6 页都能打开（state）+ 通过真实 Tauri IPC `internal_snapshot` 六页 | `S2_INTERNAL_PAGES_COUNT=6`; `AC11_INTERNAL_PAGES_IPC=true` |
| AC-12 | 1000 history 输入 <50ms | `BENCH_1000_HISTORY per_query_ms=0.089` |
## 2026-12-22 remaining-fixes 补充（#3 #4 #5）

- #3 `AC11_INTERNAL_PAGES_IPC` 改为解析 `IPC_LOG` 的 ipc6 JSON，六个页面 `settings/history/bookmarks/downloads/version/pages` 必须全为 true（`ipc6_all_ok`）；六页逐一 `-IpcFault` → phase1 FAIL exit1（`tests/s2/out/s2-ipc-fault-results.txt`）。
- #4 legacy 部分导入：`LegacyReport.session_imported` 控制 suppress_persist；`tests/s2/run-s2-legacy-partial.ps1` → legacy PASS + legacy2 PASS，`S2_LEGACY_PARTIAL_OK=true`、`S2_LEGACY_RESTORE_OK=true`。
- #5 legacy 书签单条 SQL 失败进 `rep.errors` 且 `import_v2=partial`（trigger 注入单测）。
- 总表：docs/S1-S2-REMAINING-FIX-COMPLETION.md