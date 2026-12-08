# AGENTS.md —— AI 协作入口（薄索引）

> 本文件只做**导航与一轮工作流程**，禁止记录状态、进度、阶段指针或任何流水账。
> AI 的"当前状态"唯一来源：`.agents/CONTEXT.md`（第一站，先读它）。
> 进度看板唯一在 `docs/design/roadmap/00-roadmap.md`；进展流水唯一在 `CHANGELOG.md`。
> 硬约束不在本文件堆禁令：规则细节按需加载（下表索引），执行靠机制在流程必经处自动触发
> （门禁 / 脚本 / 看板结构 / 疏导通道）——跟着流程走自然不偏。
> **治理级别：T2（标准）· 模板版本：v2.1** —— 规范总览见 [standards/00](docs/design/standards/00-governance-index.md)；
> 下一级升级（T3 发布）：由用户级治理套件（技能 `govern`）的 `upgrade` 命令驱动——铺 tier3 增量包后机械执行其 UPGRADE.md。

## 文档索引（按需进入）

| 你要做什么 | 去哪里 |
|---|---|
| 了解项目 / 对外介绍 | [README.md](README.md)（访客入口；T3 起双语） |
| 接手工作 / 看当前状态 | [.agents/CONTEXT.md](.agents/CONTEXT.md) → 交接规则见 [.agents/README.md](.agents/README.md) |
| 看进度 / 阶段规划 | [docs/design/roadmap/00-roadmap.md](docs/design/roadmap/00-roadmap.md)（唯一看板：Phase/Q 任务 / backlog / 决策日志 / 风险簿）+ 当前 phase 文档 |
| 治理规则（总览与规范索引） | [standards/00](docs/design/standards/00-governance-index.md)——治理总览与 00~10 规范索引 |
| 查"为什么这么设计" | [docs/design/adr/](docs/design/adr/README.md)——先读其 INDEX（编号/状态/一行结论）；**立项门槛**见 `adr/README.md` |
| 查系统设计与约束 | [docs/architecture/](docs/architecture/)（对外直属） |
| 查做事规则 / 规范复查 | [docs/README.md](docs/README.md)（文档地图）→ [docs/design/standards/](docs/design/standards/00-governance-index.md)（复查与进化见 [standards/09](docs/design/standards/09-standards-review.md)） |
| 开发过程区（design/ 里有什么） | [docs/design/README.md](docs/design/README.md)——roadmap / standards / plans / specs / ui / adr / research |
| 文档受众与分区 | [docs/AGENTS.md](docs/AGENTS.md)（受众宪法：谁读什么、放哪里、怎么登记） |
| 做 UI / 改界面 | [standards/10](docs/design/standards/10-ui-delivery.md)（完成度分级与交付循环）+ [docs/design/ui/visual-baseline.md](docs/design/ui/visual-baseline.md)（视觉基准，开工先读） |
| 写码纪律（写代码时的默认工作方式） | [.agents/skills/ponytail/](.agents/skills/ponytail/SKILL.md)——最小完整改动（MIT，vendored，语言无关） |
| 查术语 | [docs/glossary.md](docs/glossary.md) |
| 升级治理级别（T2→T3） | 用户级治理套件（技能 `govern`）的 `upgrade` 命令——铺增量包后机械执行 UPGRADE.md（技能不随项目分发） |
| 查参考实现的源码 | `local/paths.md`（本机路径表，不入库）——提到已登记的参考项目时**先查这里**，不要重新问路径 |
| 读所有者的参考/建议材料 | [briefs/](briefs/README.md)——本地输入区（不入库）；对齐后结论必须沉淀进 `docs/` 对应区域 |

## 仓库地图（区域路由）

<!-- 每个可改动区域一行，入口指向该区域的 AGENTS.md（存在时）或最合适的文档锚点。
     本表是 Agent 找区域规则的唯一索引——新区域必须在这里登记，删区域必须同步移除。 -->

| 区域 | 入口 |
|---|---|
| `aimio/`：Windows 桌面可执行入口、图标/版本资源、安装包联动 | [aimio/README.md](aimio/README.md) |
| `crates/aimio-app/`：GPUI 应用层（侧栏/宫格/预览编辑/译文/设置/目录/菜单/快捷键） | [crates/aimio-app/AGENTS.md](crates/aimio-app/AGENTS.md) |
| `crates/aimio-md/`：Markdown 解析（CommonMark+GFM → AST + 原文偏移 + 目录树） | [crates/aimio-md/README.md](crates/aimio-md/README.md) |
| `crates/aimio-translate/`：译文块切分、内容哈希缓存与作用域、LLM/免费翻译源 | [crates/aimio-translate/README.md](crates/aimio-translate/README.md) |
| `crates/aimio-update/`：应用内更新通道（GitHub Releases 查询、版本比较、安装包下载校验，ADR-0012） | [crates/aimio-update/README.md](crates/aimio-update/README.md) |
| `crates/aimio-config/`：配置结构（v1→v6 迁移）、路径与缓存目录 | [crates/aimio-config/README.md](crates/aimio-config/README.md) |
| `crates/aimio-i18n/`：零依赖类型安全中英文文案表 | [crates/aimio-i18n/README.md](crates/aimio-i18n/README.md) |
| `xtask/`：本地样本文档生成与性能基准（`samples` / `bench` / `gallery-bench`） | [xtask/README.md](xtask/README.md) |
| `docs/`：对外与开发过程双层文档体系（受众分离与登记义务） | [docs/AGENTS.md](docs/AGENTS.md) |

- 改动某目录前，先读该目录的 `AGENTS.md`（或入口 README）及其**祖先链**（根 → … → 目录）；任务需要时再加载其他文档。

## 一轮工作（按流程走；细则见 [standards/08](docs/design/standards/08-ai-collaboration.md) 与各规范）

- **开工**：先清点债务（backlog + CONTEXT 未决 + 上轮移交），能收的收、不能收的移交并注明去向
  （[standards/08 §2](docs/design/standards/08-ai-collaboration.md)）；
  然后任务先行——按双轨判定（roadmap §2）在看板建 Q 行或认领 Phase 工作单元（目标 / 交付形态 / 自验方式，缺一不成行）。
- **干活**：设计有变更先改文档再改代码（[standards/06](docs/design/standards/06-documentation.md)）；
  新功能遵循「产品流程先行」（[standards/08 §3](docs/design/standards/08-ai-collaboration.md)）；
  满足 ADR 立项门槛的决策先写 ADR（门槛见 [adr/README.md](docs/design/adr/README.md)）；
  修 bug 先写复现测试（[standards/07](docs/design/standards/07-testing.md)）；超出任务单的事记 backlog（疏导通道），不顺手做。
  **视觉 / 交互类**（字体、配色、间距、圆角、图片、图表）：先读
  [visual-baseline](docs/design/ui/visual-baseline.md)，按参考实物与基准图逐项对照——
  不照参考实现的 CSS 字面值，也不以"能渲染"为完成。
- **验收**：按声明交付形态验证——检查绿 ≠ 完成；行为类交付按真实使用方式跑一遍；
  UI 类交付按 [standards/10](docs/design/standards/10-ui-delivery.md) 交付循环（所有者目测）。
- **收尾**：重写 CONTEXT、沉淀 pitfalls/skills（教训当轮提取）、跑 `bash scripts/check-size` 与
  `bash scripts/check-secrets`；交接报告按证据分级：`passed / failed / skipped / blocked / not run`，
  不混用（构建通过、mock 通过、真实环境通过是不同等级的证据）。
- **安全一行**：密钥与个人路径不入仓库，唯一例外 `local/`——校验器在收尾自动拦（`scripts/check-secrets`）；
  外部代码按许可证纪律使用（[standards/03](docs/design/standards/03-security.md)）。
- **授权边界**：**提交**在自测合格（门禁全连 + check-size + check-secrets）后主动执行，不必逐次询问
  （所有者 2026-12-04 授权）；建分支、推送、开 PR、发布、改仓库设置仍须所有者明确要求该操作；
  工具权限 ≠ 授权。

> 每条规则都挂执行器（机制 / 流程位置 / 疏导通道 / 显式纪律类）；"为什么"在对应规范篇。
> README 不逐轮改：仅重大变更（定位/架构/重要能力增删）或明显失真时修订——日常迭代只进 CHANGELOG 与 roadmap
> （[standards/01 §4](docs/design/standards/01-repo-structure.md)）。
> 语言约定：文档与对用户的沟通用中文；代码、标识符、commit message 用英文。注释语言不作约定。
> 可调整：按项目所有者习惯修订本行，修订视为规范级变更
