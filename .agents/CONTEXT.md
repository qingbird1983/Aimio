# 会话交接接口

- 更新：2026-12-30 · 会话主题：**43 号全仓健康审计完成（只读，报告已落盘并提交 `6ee82b2`）** · 分支 `main`
- 下一轮首项：**收审计 43 的 3 条 Must**（[research/43](../docs/design/research/43-ponytail-audit-2026-12-30.md)；等所有者裁决后建 Q 行，三条可合一 Q 或分立）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **43 号全仓审计（2026-12-30，只读不改码）**：5 路分区并行（translate+update / workspace+platform / markdown 核心 / app UI / 周边与工程层），关键发现二遍独立取证，2 个疑点临时测试实证后删除。结论 **3 Must / 17 Should / 24 Nice**，报告 [research/43](../docs/design/research/43-ponytail-audit-2026-12-30.md)（198 行，含缺测试汇总、负结论面、Not checked）。40/41 号共 8 条发现已全部核实收口（本轮逐条对代码确认）。
- **3 条 Must（先修）**：① `resolve_link` 零路径防线（UNC→NTLM 外泄/盘符绝对路径/`..` 逃逸；`aimio-workspace/src/links.rs:219-268`，消费端 `app/workspace/links.rs:56`）；② 表格 cell 对象含 `|` 重序列化不转义 → 塌表丢内容（实证；`aimio-markdown/src/document/inline.rs:442-537`，`write_code_span:479` 已转义证明遗漏）；③ TeX `^`/`_`/`'` 长链栈溢出进程崩溃（实证 5000 个 `^`；`media/math/tex/parser.rs:346-367`，`MAX_DEPTH` 不覆盖 `^` 链）。
- 既有封存：Q-238（验收通过）、Q-237、调研 42 PDF（延期立项）；v0.1.3 发布记录见下。
- 测试基线 **1412**（本轮审计未改代码，基线不变）。

## 关键实现事实（下一轮排查/续作用）

- 审计 43 速查：`resolve_local_file` 有完整拒绝矩阵可参照（`links.rs:183-217`）；表格 `|` 修复参照 `write_code_span` 的 `writer.table_cell` 分支；TeX `^` 修在 `attach`/`merge`（base 已是 Scripts 时平铺并入）；IPC 无读超时（`platform/src/lib.rs:288-346` 阻塞 ReadFile）与管道名全局命名空间（`:76`）是两条独立 Should。
- 死代码批（Nice，约 -330 行）：`aimio_gallery` 旧 scan-树管线（`index.rs` 的 `entries_under` 链 + `entries_from` + `workspace_view.rs` 两函数 + `From<&Entry>`）、`aimio-editor::Highlights::sync`（`highlight.rs:50-52`）、`aimio_workspace::create_document`（`files.rs:83-90`）、`aimio-update` 三 API（`verify_file_sha256`/`is_installer`/`fetch_latest` 前两个）、`RichDoc::edit_block`/`replace_block`（`export.rs:353-460`）。
- 工程层 Should：check-secrets 补 `rs iss` 扩展名与盘符泛化（`scripts/check-secrets:41`）；release.yml 加 tag↔exe 版本比对；`lenient_enum` 对非字符串回 Default（`aimio-config/src/lenient.rs:18`）。
- 既有速查：Q-238 公式浮层/预览复制/宽表外框速查仍有效（见 research/41 与其方案）；`cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`；`aimio-workspace` 路径别名用例须系统 temp 单跑；**不要**自动启动 Aimio GUI 或桌面 bat。
- 描述守卫缺口的文档措辞会字面命中 check-secrets 模式（本轮 43 号报告 107 行曾命中，已改写为非字面描述）——写此类安全文档时样例路径用文字描述不用字面形态。

## 自验（2026-12-30，43 号审计轮）

- **passed**：`scripts/check-secrets`（408 文件 × 8+2 模式，报告措辞修复后通过）；`scripts/check-size`（通过，1 项既有软上限提醒 162>150 非本轮引入）；报告 198 行 ≤300 上限。
- **not run**：`cargo fmt/clippy/test`——本轮零代码变更（只读审计），门禁沿用同日 v0.1.3 发布自验（1412 passed 全绿，HEAD 同一代码状态）。
- 提交：`6ee82b2`（报告 + research 账本补登记 41/42/43；仅文档）。未 push（无要求）。

## 风险 / 待留意

- Must ①②③ 都是「打开恶意/极端文档即受影响」级，修复均小（同款口径已有先例），但 ②③ 需补回归测试（roundtrip 13 用例未覆盖 `|`、tex/tests 只有 `{` 链）。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性 + Everyone DENY；写 APPDATA/temp 被拒先 `icacls <仓库>` 排查。
- 发布链路依赖代理 7897；git/gh 直连 github 常 reset；既有教训 P-072 / P-073 / P-010 / P-049 / P-070 / P-074 / P-075；cpui 快照补丁 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
- 安装版构建后清理仓库 `target/` 缓存（roadmap §3.5）。
