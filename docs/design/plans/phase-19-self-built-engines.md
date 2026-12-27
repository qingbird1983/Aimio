# Phase 19：后续引擎完善与 CLI/Agent 扩展（基于现有 Apache-2.0 适配代码）

- 状态：顺延/待排期·定稿（2026-12-23 所有者最终口径：**取消**重写/换库/去依赖计划；保留现状依赖与
  plinth 旧 Apache-2.0 快照适配代码；后续在现有适配代码上改进覆盖与观感；CLI 化归 Phase-18，本阶段
  扩展域命令；Agent 接入另立项设计。非本轮强制，待所有者排期）
- 日期：2026-12-23
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3 ·
  [设计 01](../specs/phase-18/01-self-built-engines-and-deps.md) ·
  [设计 00](../specs/phase-18/00-core-extraction-and-portability.md) ·
  [设计 02](../specs/phase-18/02-core-cli-and-agent-groundwork.md) ·
  [调研 29](../research/29-core-boundary-dependency-audit.md) ·
  [调研 30](../research/30-plinth-markdown-research.md) ·
  [ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) ·
  [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md)（提议，2026-12-23 最终口径） ·
  [standards/02](../standards/02-coding.md) · [standards/03](../standards/03-security.md)
- 何时读：所有者排期"基于现有 plinth 适配代码改进高亮/公式/Mermaid，扩 CLI 域命令"时；**不是**重写/
  换解析库/去依赖的开工依据。

## 1. 目标

在 Phase-18 下沉后的、与 UI 无关的后端内核上做增量完善：

- **基于现有 Apache-2.0 适配代码改进**高亮、公式（TeX 子集）、Mermaid（解析/布局/视觉）的覆盖、质量与
  观感；保留现有文件头/`licenses/plinth`/`THIRD-PARTY-NOTICES.md`。
- **保留现状依赖**：不换 `markdown-rs`、不评估换 `pulldown-cmark`、不删除 `gif`/`roxmltree`/Fluent/
  `sha2`/`trash`/`unicode-segmentation` 等依赖；不设"依赖数量最少"指标。
- **CLI/Agent 后续扩展**：在 Phase-18 `aimio-core` v1 基础上扩展 `edit`/`batch`/workspace/translate/export
  等域命令与 JSONL 批处理；Agent 接入（权限/会话/工具 schema）另立设计，不在本阶段直接实现。

## 2. 范围

### 做（按需排期）

- **W1 Mermaid 改进（最高优先）**：在现有解析/布局文件上补覆盖（flowchart 子图/样式、sequence 帧/激活、
  class/state 复合/ER/饼图等按需扩图）与 `DiagramTheme` 视觉 token；可参考调研 30 的高层思路自行改
  本地代码；输出 `VectorAsset`；视觉 L2 精修经所有者走查（设计 01 §3）。
- **W2 公式改进**：在现有 TeX 解析/布局上扩命令/环境覆盖、错误呈现（未知命令原地提示/回退）、度量与
  缓存优化；保持 `VectorAsset` 输出与 `TextEngine` 端口。
- **W3 高亮改进**：在现有 `LangSpec`/词法器/语言表上扩语言（参考 plinth 68 种覆盖面路线）与规则修正；
  保持公开 API 与增量缓存语义。
- **W4 测试护栏**：现有回归作基线；新增真实文档语料与极端结构无 panic/性能退化测试、几何断言与
  `shot` 走查样例（覆盖 Mermaid/公式/高亮）。
- **W5 CLI 与 Agent 铺垫扩展**：按设计 02 扩展 `edit`/`batch`/workspace/translate/export 命令与 schema
  版本；更新 `capabilities`；Agent 接入设计/文档另立（不预建空壳）。
- **W6 来源与许可复核**：保留旧快照适配声明；确认无当前 GPL-3.0-or-later 上游代码流入；`standards/02`
  附录 A / `THIRD-PARTY-NOTICES.md` 与真实依赖一致（不删保留依赖条目）。

### 不做

- 不 clean-room 重写高亮/公式/Mermaid；不重写引擎；不删除/替换现状依赖；不自研 CommonMark/GFM/YAML/
  Unicode/位图/XML/Fluent/SHA-256/回收站/HTTP/UI 框架。
- 不从当前 plinth（GPL-3.0-or-later，自 v0.1.0 起）复制/翻译/结构性照搬任何代码/补丁；只可阅读高层思路；
  改进写在本仓 Apache-2.0 适配文件或自研新文件中。
- 不新增图表覆盖外图类型（`gantt/journey/timeline/mindmap/gitGraph/sankey/block/requirement/C4/
  zenuml` 仍回退源码；需要时另立项）。
- 不实现 Agent、工具调用协议或对外文档空壳（另立设计）；不改配置 schema/缓存格式/文档格式与网络红线。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| Mermaid/公式/高亮改进 | 功能完成（默认） | 纯逻辑后端；回归+基线+几何+无 panic 测试锁定 |
| Mermaid 视觉主题与渲染 | **L2 精修**（UI 交付） | 覆盖矩阵 + 布局不变量 + `shot` 自查 + 所有者亮/暗/窄宽走查；不达 L2 不收尾 |
| CLI 域扩展/Agent 铺垫 | 功能完成 | v1 契约兼容扩展；schema/能力表同步；Agent 另立设计 |
| 来源/许可/文档收口 | 功能完成 | 旧 Apache-2.0 声明保留；依赖表与真实一致；文档同步 |

## 4. 开工前置条件

- Phase-18 完成并验收（引擎已下沉到 `aimio-markdown::media`/`semantic`/`render`，headless 测试/CLI/守卫就位）。
- 所有者排期确认；设计 01 定稿；ADR-0020 经所有者确认生效。
- Phase-18 回归基线与 200KB/1MB 性能基准；现有适配文件与许可声明完整。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | 在现有 `render/highlight/**`、`media::math`、`media::diagram`（Apache-2.0 适配代码）上改进；CLI 域命令扩展；保留依赖不删不换 |
| 文档 | 设计 01 修订、W1~W6 实施记录、`specs/phase-19/report.md`；`THIRD-PARTY-NOTICES.md`、`standards/02` 附录 A、crate README、架构/仓库地图、CONTEXT、CHANGELOG；Agent 接入设计（另立） |
| 其他 | 现有测试/样例基线、Mermaid 覆盖矩阵与视觉规格、真实语料与极端结构无 panic 测试、`shot` 样例 |

## 6. 验收场景（逐条可执行；结果记入 report.md）

- [ ] **A1 依赖与来源保持**：`markdown-rs` 及 `gif`/`roxmltree`/`fluent-*`/`sha2`/`trash`/`unicode-segmentation`
  等现状依赖保留并登记在 `standards/02` 附录 A；逻辑 crate 仍零 `cpui`/`aimio-app`；未引入未经准入依赖。
  （一票否决）
- [ ] **A2 适配代码与许可保留**：现有 plinth 旧快照适配文件头/`licenses/plinth`/NOTICE 完整；无当前
  GPL-3.0-or-later 上游/Winc 源码复制或翻译；新增自研文件可独立声明且不夹带 GPL 内容。（一票否决）
- [ ] **A3 Mermaid 改进**：覆盖矩阵内新增/既有语法（flowchart 子图/样式、sequence 帧/激活、class/state
  复合/ER/饼图）解析与布局全绿；布局不变量与错误/限制/无 panic/语料通过；`shot` 亮/暗/窄宽样例交付，
  **所有者走查达 L2**。（一票否决）
- [ ] **A4 公式/高亮改进**：现有测试等价通过；新增语法/几何/错误/性能/语料用例通过；阅读/编辑目测无
  回归（有意改进列清单）；高亮新增语言/嵌套/无 panic 用例通过。
- [ ] **A5 CLI/Agent 铺垫扩展**：新增命令符合设计 02 envelope/schema/错误码/确定性/只读安全边界；
  `capabilities`/`schema` 更新；零 `cpui`/`aimio-app`；Agent 接入设计成文（另立项）。
- [ ] **A6 全仓门禁与产物**：fmt / clippy `-D warnings` / 全仓测试 / 200KB 与 1MB 基准 / check-size /
  check-secrets 全绿；`shot` 自查；安装版重建并经所有者验收；阶段报告、文档与 CONTEXT 同步。
- [ ] **A7 headless 与守卫**：`headless_pipeline` 仍零 cpui 全绿；结构/依赖守卫保持"引擎不回流 app"。

## 7. 依赖与风险

- 依赖：Phase-18 必须先完成（落点/类型/端口/CLI/基线/守卫）；图表视觉走查需所有者时间；Agent 接入需另立
  设计并明确权限/写盘/网络边界。
- 风险（设计 01 §6）：引擎增量改进回归与视觉主观（基线+样例+L2 走查）；许可合规（不得混入 GPL 上游
  代码；保留 Apache-2.0 声明）；保留依赖升级/安全跟踪走准入表与回归；CLI 契约版本化避免破坏调用方。
