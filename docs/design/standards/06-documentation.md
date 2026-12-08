# 规范 06：文档规范（文档先行）

- 状态：定稿
- 日期：2026-12-08
- 关联：[standards/01](01-repo-structure.md) · [standards/04](04-size-control.md) · [standards/09](09-standards-review.md)
- 何时读：开阶段、写设计稿、新增文档分区或修订文档前

## 1. 文档先行流程（硬规则）

1. 阶段开工前置：该阶段 phase 文档 + 其引用的设计文档状态 = **定稿**。
2. "定稿"判定：内容完整、验收场景可执行、遗留问题逐条列出或有归属。
3. 所有者不审技术细节，但拥有**知情权与叫停权**：阶段开工/收尾必须反映在 roadmap 看板与 CHANGELOG。
4. 实现中发现设计有误：先改文档/ADR（说明为什么错、改成什么），再改代码；禁止"代码先行为主"。

## 2. 文档头与状态

每篇文档头部包含：

```markdown
- 状态：草稿 | 评审中 | 定稿
- 日期：YYYY-MM-DD（最近定稿/更新日）
- 关联：相关 ADR / 文档链接
- 何时读：一句话说明什么情况下需要打开本篇（披露协议，standards/01 §6）
```

- 状态变更同步 CHANGELOG（进度类变更同日更新 roadmap 看板）；`docs/README.md` 只登记文档**存在**与新区域，不记状态。
- 定稿文档可修订：小修直接改并更新日期；语义级变更须在文内注明"YYYY-MM-DD 修订：……"，不可逆项另写 ADR。

## 3. 文档类型与归属（docs 双层结构，standards/01 §5）

| 类型 | 目录 | 层 | 规则 |
|---|---|---|---|
| 决策记录 ADR | `docs/design/adr/` | 过程区·账本 | **账本类**（只增）；编号递增、只增不改；**立项门槛与 INDEX 索引见 adr/README**；推翻旧决策写新篇并注明取代关系 |
| 路线图（看板） | `docs/design/roadmap/` | 过程区 | 活文档；`00-roadmap.md` 是唯一进度看板（Q 任务/backlog/决策日志/风险簿），面对非程序员 |
| 实施计划 | `docs/design/plans/` | 过程区 | Phase 范围合同（`phase-N-短主题.md`）：做/不做清单与验收场景，定稿即约束实现 |
| 规范 | `docs/design/standards/` | 过程区 | 活文档；违反规范要么改正、要么先改规范（走 ADR）；规范自身的复查与进化走 standards/09 |
| 调研 | `docs/design/research/` | 过程区·账本 | **账本类**（新调查追加新篇，不改旧篇结论，可加"更新"节） |
| 阶段详细设计 | `docs/design/specs/phase-N/` | 过程区 | 活文档；每阶段实现前定稿（phase 合同"交付物"列出清单） |
| 阶段进度报告 | `docs/design/specs/phase-N/report.md` | 过程区 | 每阶段收尾产出（模板见 `specs/_report-template.md`） |
| UI 清单与视觉基准 | `docs/design/ui/` | 过程区 | 活文档；页面完成度（`pages.md`）与视觉基准（`visual-baseline.md`） |
| 架构设计 | `docs/architecture/` | **对外直属** | 活文档；描述"系统是什么、约束是什么"（源码读者）；与实现偏差即修订 |
| 对外正文分区 | `docs/start` · `guides` · `reference` · `internals` | **对外直属** | **随软件进度渐进建立**（standards/01 §5），不预建骨架；出现即登记三处（README 表 / docs/AGENTS.md / docs/README.md） |

> **账本类 vs 活文档类**的预算差异见 [standards/04 §2](04-size-control.md)：账本类不计篇数上限，靠索引与单篇限额管理。

> 另有 `briefs/`（仓库根，gitignore 不入库）存放所有者的参考与建议：它**不是正式文档**，不承担事实来源职责；
> 与 AI 对齐后的结论必须沉淀进上表对应区域才算数。规则见 `briefs/README.md`。

## 4. 写作要求

- 语言：中文（代码块、标识符、路径除外）；面向所有者的文档（README/CHANGELOG/进度报告）避免未解释的行话，术语链接 `docs/glossary.md`。
- **流水账禁令**：`docs/` 内禁止一切追加式日志（会话记录、每日进展）；唯一流水账是根目录 `CHANGELOG.md`。过程笔记进 `.agents/`，预算见 `.agents/README.md` §3。
- 图：架构与流程用 mermaid 内嵌。
- 新增文档区必须登记 `docs/README.md`（存在性登记，不写状态）；禁止孤儿文档；每阶段收尾核对清单与实际文件一致。

## 5. 附录：《阶段进度报告》要点（全模板见 `specs/_report-template.md`）

完成成果（非技术语言）/ 验收场景逐条结果 / **UI 走查**（启用 standards/10 的项目，L3 交付必附）/
架构接缝核对 / 体量核对（standards/04）/ 规范复查（standards/09 四问）/ 已知问题与风险 / 对下阶段的影响 / 文档更新清单。
