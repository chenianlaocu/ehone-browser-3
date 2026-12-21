# Ehone Browser 3.0 — Tauri 2 + WebView2

状态：**S0（决策与 spike）**。S0 gate 通过前不写业务功能（S1 起才做壳/导航/数据）。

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
