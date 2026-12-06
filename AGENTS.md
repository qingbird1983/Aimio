# AGENTS.md —— AI 协作入口（薄索引）

> 本文件只做**导航与一轮工作流程**，禁止记录状态、进度、阶段指针或任何流水账。
> AI 的"当前状态"唯一来源：`.agents/CONTEXT.md`（第一站，先读它）。
> 进度看板唯一在 `docs/design/roadmap/00-roadmap.md`；进展流水唯一在 `CHANGELOG.md`。
> 硬约束不在本文件堆禁令：规则细节按需加载（下表索引），执行靠机制在流程必经处自动触发
> （脚本 / 看板结构 / 疏导通道）——跟着流程走自然不偏。
> **治理级别：T1（轻量）· 模板版本：v2.1** —— 升级触发信号见 [standards/00 §4](docs/design/standards/00-lite-governance.md)；
> 升级由用户级治理套件（技能 `govern`）的 `upgrade` 命令驱动：铺增量包后机械执行其 UPGRADE.md（T2 标准 / T3 发布）。

## 文档索引（按需进入）

| 你要做什么 | 去哪里 |
|---|---|
| 接手工作 / 看当前状态 | [.agents/CONTEXT.md](.agents/CONTEXT.md) → 交接规则见 [.agents/README.md](.agents/README.md) |
| 看进度 / 领任务 | [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md)（唯一看板：Q 任务 / backlog / 决策日志 / 风险簿） |
| 治理规则（流程/底线/执行器/升级自检） | [standards/00](docs/design/standards/00-lite-governance.md)——轻量治理一页纸 |
| 受众分离 / 仓库结构与命名 / 文档元数据 | [standards/01](docs/design/standards/01-repo-structure.md)（含 docs 双层结构与 local/ 要求） |
| 写码与依赖 | [standards/02](docs/design/standards/02-coding.md)（精简版） |
| 安全红线 | [standards/03](docs/design/standards/03-security.md)（执行器：`scripts/check-secrets`） |
| 体量预算 | [standards/04](docs/design/standards/04-size-control.md)（精简版；执行器：`scripts/check-size`、`scripts/clean-cache`） |
| 开发过程区（design/ 里有什么） | [docs/design/README.md](docs/design/README.md)——roadmap / standards 等一切开发阶段产物 |
| 写码纪律（写代码时的默认工作方式） | [.agents/skills/ponytail/](.agents/skills/ponytail/SKILL.md)——最小完整改动（MIT，vendored，语言无关） |
| 视觉基准（字体 / 字号 / 字重 / 圆角 / 图片 / Mermaid） | [docs/design/ui/visual-baseline.md](docs/design/ui/visual-baseline.md)——视觉类任务开工先读，按实物逐项对照 |
| 升级治理级别（T1→T2→T3） | 用户级治理套件（技能 `govern`）的 `upgrade` 命令——铺增量包后机械执行 UPGRADE.md（技能不随项目分发） |
| 查参考实现的源码 | `local/paths.md`（本机路径表，不入库）——提到已登记的参考项目时**先查这里**，不要重新问路径 |
| 读所有者的参考/建议材料 | [briefs/](briefs/README.md)——本地输入区（不入库）；对齐后结论必须沉淀 |

## 一轮工作（按流程走；细则与"为什么"见 [standards/00](docs/design/standards/00-lite-governance.md)）

- **开工**：先清点债务（backlog + CONTEXT 未决 + 上轮移交），能收的收、不能收的移交并注明去向；
  然后任务先行——在看板建 Q 行（目标 / 交付形态 / 自验方式，缺一不成行）。
- **干活**：设计有变更先改文档再改代码；修 bug 先写复现测试；超出任务单的事记 backlog（疏导通道），不顺手做。
  **视觉 / 交互类**（字体、配色、间距、圆角、图片、图表）：先读
  [visual-baseline](docs/design/ui/visual-baseline.md)，按参考实物与基准图逐项对照——
  不照参考实现的 CSS 字面值，也不以"能渲染"为完成。
- **验收**：按 Q 行声明的交付形态验证——检查绿 ≠ 完成，行为类交付按真实使用方式跑一遍。
- **收尾**：重写 CONTEXT、沉淀 pitfalls/skills（教训当轮提取）、跑 `bash scripts/check-size` 与
  `bash scripts/check-secrets`；交接报告按证据分级：`passed / failed / skipped / blocked / not run`，
  不混用（构建通过、mock 通过、真实环境通过是不同等级的证据）。
- **安全一行**：密钥与个人路径不入仓库，唯一例外 `local/`——校验器在收尾自动拦（`scripts/check-secrets`）。
- **授权边界**：**提交**在自测合格（门禁三连 + check-size + check-secrets）后主动执行，不必逐次询问
  （所有者 2026-12-04 授权）；建分支、推送、开 PR、发布、改仓库设置仍须所有者明确要求该操作；
  工具权限 ≠ 授权。

> 每条规则都挂执行器（机制 / 流程位置 / 疏导通道 / 显式纪律类）——见 standards/00 §2 逐条标注。
> 语言约定：文档与对用户的沟通用中文；代码、标识符、commit message 用英文。
> 可调整：按项目所有者习惯修订本行，修订视为规范级变更
