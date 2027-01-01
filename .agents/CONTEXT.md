# 工作上下文交接卡

- 更新：2027-01-01（会话主题：Phase-30 Markdown 笔记方言规划立项 + v0.1.5 发布收尾）

## 当前状态（对照 roadmap 看板）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.5（已发布，Release workflow 成功）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- 分支：当前 `phase-30-markdown-dialects`（自 `main` `8a8f921` 新开，尚无代码提交）；`main` 已含 Phase-29 + Q-252 + Phase-30 规划文档 + v0.1.5 发布提交。
- `main` CI：`53097830045` 首次 FAIL 于 `aimio-platform` 既有命名管道测试 `a_path_sent_over_the_pipe_reaches_the_listener_and_survives_empty_connections`（CI runner 上 `rx.recv_timeout(2s)` 超时，本地全量通过）；rerun success；最新 CI `53099813637` success（main `a12018d`）。判定既有测试偶发超时（Flaky），已登记 backlog。
- 当前安装版（本地）：`dist/aimio-0.1.5-setup.exe` 8,850,397 B（2027-01-01 13:59:23，sha256 `c70bf18650c77d01a631aa1bcee9da36aecbc796b870510b8d8ac03704443553`）；`target/release/aimio.exe` 24,346,112 B（13:58:54）。GitHub Release v0.1.5 资产为 CI 构建：`aimio-0.1.5-setup.exe` 8,847,314 B（digest `sha256:ea9bdea042c4b1d8f28e1362e55418338f054f70cad46d4447fc5515d81f053b`）。

## 本轮完成了什么（2027-01-01）

1. **Phase-30 规划落盘（所有者三轮 grilling 定稿，确认）**：
   - 方案 `docs/design/plans/phase-30-markdown-dialects.md`、设计稿 `docs/design/specs/phase-30/00-markdown-dialects.md`（提交 `fdbd013`）。
   - 范围：B4 WikiLink（工作区内解析、Ctrl+单击、缺失态提示不新建）、B5 Obsidian 图片嵌入（仅图片含宽度）、B6 行内标签（仅样式）、B2 `[TOC]`（独占段落任意位置、点击滚动）；CJK 定界符补 A3（A2 已 Q-241 落地）；完整闭环（阅读/编辑/导出/交互）；Phase 轨。
   - 不做/顺延：B3 定义列表、B8 Emoji 短码、`![[文档]]` 文档嵌入；B7 上下标已 Q-241 实现。
   - 语法覆盖矩阵台账行已加（`specs/phase-12/02-syntax-coverage-matrix.md` §2/§3/§4/§5，状态「待实现（Phase-30）」）；roadmap §1/§3/§4 已更新（Phase-30 进行中、backlog 更正、决策日志）。
   - 现状实测（2027-01-01 探针）：A2 `**《女人啊》**MV` 已实现、B7 `H~2~O mc^2^` 已实现；A3 跨组合并仍缺口；B2/B4/B5/B6 字面输出。
2. **v0.1.5 发布**：合并 `phase-29-unified-source-truth` 到 `main`（ff）；版本 0.1.4→0.1.5（`Cargo.toml` / `Cargo.lock` 14 包）；发布日志 `.github/release-notes/v0.1.5.md`；本地全量 `cargo test --workspace --locked` 1578 passed / 0 failed / 1 ignored，fmt、clippy `-D warnings`、check-size、check-secrets、govern verify 通过；release 构建 4m11s；ISCC 安装版 4.375s；push `main`（`8a8f921`）+ tag `v0.1.5`；Release workflow `53097852316` 成功，GitHub Release [Aimio v0.1.5](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.5) 已创建（正式版，body 为手写发布日志）。

## 下一步（按优先级）

1. （低优先）修 `aimio-platform` 命名管道测试在 CI runner 上偶发超时：加长/重试 `recv_timeout(2s)` 或先等监听就绪（已登记 backlog）。
2. **Phase-30 实现（分支 `phase-30-markdown-dialects`，从 M1 开工）**：
   - M1 语义归一与台账：parse/L1 新节点（`WikiLink`/`WikiEmbed`/`InlineTag`/`Toc`）、document 模型与导出往返、SourceMap/marker 范围、等价归一/几何单测；落点见设计稿 §2/§3。
   - M2 工作区解析（`aimio-workspace::links` 新增 `resolve_wiki_link` 等 + 缺失判定 + TOC 大纲条目）。
   - M3 排版场景与导出；M4 App 交互与编辑同源；M5 CJK A3 小实验 + 等价矩阵全量回归；M6 总验收 + 阶段报告 `specs/phase-30/report.md` + 安装版（0.1.5 不升）。
3. 每个里程碑后小步提交；验收走所有者实机走查。

## 未决问题

- 无（CJK A3 若小实验破坏等价矩阵不可接受 → 回退并报所有者，设计稿已定）。

## 关键提醒

- 调研 44 有两条过时：B7 上下标、A2 CJK 补充强调已由 Q-241 F1/F2 在 `parse/dialect.rs::split_dialect` 落地；本轮只余 A3；backlog 已更正。
- Phase-30 矩阵台账行在 `specs/phase-12/02-syntax-coverage-matrix.md`（实现后更新状态/证据）。设计稿定 WikiLink 为独立 `InlineNode::WikiLink`；缺失态由布局输入解析结果表注入（不拆第二套排版）。
- 验证证据（本轮）：govern verify、fmt、clippy、全量测试 1578/0/1、check-size（1 项既存活文档软上限提醒）、check-secrets、Release workflow、main CI（`53097830045` 重跑 + `53099813637`）= passed；首次 CI 失败为既有 `aimio-platform` 命名管道测试偶发超时（Flaky，非本轮引入）。
