# Ehone Browser 3.0 — S3 P2 可行性评估与范围决策

基准：S3 P1 完成后的 `afb1bf4`（2026-12-26）。本文把《Ehone Browser S3：Chrome 风格功能补充建议》的 P2 7 项逐项做成可审阅的决策记录。P2 原文的验收形式是“先做可行性评估和范围决策”，**不是承诺把 Chrome 所有功能实现**。

| P2 项 | 决策 | 理由 / 风险 | 后续入口条件 |
|---|---|---|---|
| 浏览器数据导入 | **限定支持**：已支持 Netscape Bookmarks HTML（`src/lib/bookmarkHtml.ts` 导入/导出 + `bookmark_import_items`）与既有 Ehone legacy_import。Chrome/Edge 完整配置不导入 | Chrome/Edge 的 History/Login Data 为锁定 SQLite 且可能加密，跨浏览器 schema 漂移；密码导入应单独威胁建模，禁止明文落盘 | 新版前先做导出格式兼容矩阵、preview+confirm、事务回滚；密码不进入 S3 |
| 多配置文件与访客模式 | **暂不支持（评估后延后）** | 需要每个 profile 独立 `CoreWebView2Environment` + UDF、启动选择和清理策略；误用会用错 Cookie/登录态。当前只有 default + 私密 UDF 两套 | 先写 ADR：profile id/存储目录/默认启动/清理；单独阶段实现，先无 UI 入口 |
| 密码管理与自动填充 | **不做** | 必须 OS 凭据保护、主密码/锁定、自动填充授权与泄露响应；不能存 SQLite/普通配置明文。没有可靠系统凭据设计前不引入 | 先做安全评审与 DPAPI/Credential Manager spike；不暴露半成品输入框 |
| 扩展兼容 | **不支持** | WebView2 没有 Chrome 扩展商店/Manifest V3 API 完整等价；承诺兼容属虚假宣传。只可后续做 API 子集 spike | 目标扩展清单、API 覆盖率、权限模型、更新机制评审后再定 |
| 跨设备同步 | **不支持** | 无可靠服务端/加密/账号恢复/冲突合并/隐私政策；不得把用户数据发往未定义服务 | 先本地 backup/restore；若做需独立服务安全评估 |
| 页面翻译与阅读模式 | **暂不做**（不放入口） | 翻译会把页面文本发外部服务，需明示数据范围与关闭自动；阅读模式可后续本地实现。未做前不提供假开关 | 先完成本地 Reader 的独立模块与可关闭设计；翻译另做数据出境评审 |
| 侧边栏与网页应用 | **暂不做**（不放入口） | 需定义固定网页/窗口边界、协议处理与卸载行为；PWA 安装是后续评估项 | 先做 UX/交互边界 ADR，不在 S3 留半成品按钮 |

## 结论

P2 全部 7 项已按文档要求完成**决策/范围**，其中“浏览器数据导入”仅落地了已有、无安全风险的 Bookmarks HTML + legacy import。其余 6 项明确“不支持/延后”，不创建半成品 UI 入口；能力边界以本文件为准。
