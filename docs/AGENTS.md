# docs 受众宪法

- 状态：定稿
- 日期：2026-12-08
- 关联：[docs/README.md](README.md) · [standards/01 §5](design/standards/01-repo-structure.md) · [standards/06](design/standards/06-documentation.md) · [standards/09](design/standards/09-standards-review.md)
- 何时读：向 `docs/` 新增文档、新建或调整文档分区、以及调整对外/过程边界前

本文件的规则适用于 `docs/` 的所有变更，叠加在根 `AGENTS.md` 之上；受众分离与双层结构原理见
[standards/01 §5](design/standards/01-repo-structure.md)。规则改动 = 治理改动，按规范修订流程处理
（[standards/09](design/standards/09-standards-review.md)）。

## 双层结构：受众只有两类，别多

每个页面必须落在以下两层之一；两层都不服务的页面不属于 `docs/`：

- **对外正文（`docs/` 直属）**——受众是访客（用产品的人 / 读源码的人）：
  `start`（安装/上手）/ `guides`（一页一能力）/ `reference`（精确事实）/ `internals`·`architecture`（原理与贡献）
  + 导航层（本文件、`docs/README.md` 文档地图、`docs/glossary.md`）。不假设读者读过本项目的过程文档。
  对外正文分区骨架由治理套件 `govern` 的 `feature docs <分区>` 取件——格式按模板，不自创。
- **开发过程区（`docs/design/`）**——受众是协作者（人与 AI）：
  `roadmap/`（看板、backlog、决策日志、风险簿）、`standards/`（做事规则）、`plans/`、`specs/`、`ui/`、`adr/`、`research/`。

**阶段过程产物不是对外文档**：runbook、验证记录、提案草稿 → `docs/design/` 按阶段/日期命名；
其中长期有效、面向源码读者的部分沉淀进 `internals/` 或 `architecture/`，其余过期即删。对外正文分区
**随软件进度渐进建立**，不预建骨架——空壳分区比没有分区更糟（[standards/01 §5](design/standards/01-repo-structure.md)）。

## 分区与登记

- 每个分区必须有入口页（`index.md` 或 `README.md`）——`docs/design/` 必须有区入口 `README.md`；
  访客从 README「更多文档」表进来，第一跳必须能落地。
- **三处登记点**（新增/删除分区必须同步）：根 `README.md`「更多文档」表 / 本文件分区表 / `docs/README.md` 文档地图。
- 每篇文档头部带 `- 何时读：…`（[standards/01 §6](design/standards/01-repo-structure.md)）与状态标记
  （[standards/06 §2](design/standards/06-documentation.md)）；新文档登记进所属区的入口页，禁止孤儿文档。
- 文件名即路径：改名先全文检索引用方并更新；被外部引用的路径视为冻结路径，移动前先确认引用方。

## 一致性义务

- 操作类文档（安装/发布/接入）必须与实际脚本/工作流一致；改流程必须同步文档，反之亦然。
- 引用其他文档用相对路径 + 锚点；被引用章节标题变更时全文检索引用方。
- 参考页（`reference/`）与实现同一批变更内同步修订。
- 空壳分区比没有分区更糟：宁可小而真；文档过期即删（版本历史留存，[standards/04 §2](design/standards/04-size-control.md)）。

## 本文件分区表

<!-- 项目实际启用的分区在此登记；新增/删除分区时同步三处登记点 -->

| 分区 | 层 | 受众 | 内容 |
|---|---|---|---|
| `design/`（`roadmap` · `standards` · `plans` · `specs` · `ui` · `adr` · `research`） | 过程区 | 协作者 | 开发过程：看板 / 规范 / 实施计划 / 设计稿与报告 / 界面与视觉基准 / 决策 / 调研 |
| `architecture/` · `glossary.md` · `README.md` · 本文件 | 对外 + 导航 | 访客 | 架构（源码读者）/ 术语 / 文档地图 / 受众宪法 |
| 对外正文分区（`start/` · `guides/` · `reference/` · `internals/`） | 对外正文 | 访客 | 暂未启用；随软件进度渐进建立并登记三处 |
