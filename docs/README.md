# 文档地图

本目录是项目的**唯一事实来源**。任何会话、任何人都应能只靠这些文档理解项目并继续工作。

每份文档头部有状态标记：**草稿 → 评审中 → 定稿**。阶段开工的前提是相关设计文档已达「定稿」
（流程见 [standards/06](design/standards/06-documentation.md)）。
每篇文档头部另带 `- 何时读：…` 一行（披露协议，standards/01 §6）——只读头部即可判定相关性；
受众与分区规则见 [docs/AGENTS.md](AGENTS.md)（受众宪法）。

## 阅读顺序建议

| 你是谁 | 读什么 |
|---|---|
| 项目所有者（不读代码） | [README](../README.md) → [design/roadmap/00-roadmap.md](design/roadmap/00-roadmap.md)（看板）→ CHANGELOG → `design/adr/` INDEX（感兴趣时） |
| 新加入的 AI 会话 | `.agents/CONTEXT.md` → [AGENTS.md](../AGENTS.md) → 本页 → 当前任务文档（phase 合同 / Q 任务单）→ `design/standards/` 相关篇 → 相关架构文档 |
| 未来的人类协作者 | 同 AI 会话路径 |

## 目录结构

```
.agents/                AI 知识库与交接中枢（仓库根；预算权威见其 README §3）
docs/
├── README.md            本页：文档地图
├── AGENTS.md            受众宪法（docs/ 规则入口）
├── glossary.md          术语表（面向非技术读者）
├── architecture/        架构设计（对外直属：系统是什么样、关键约束；[overview](architecture/overview.md) 总览 / [app-modules](architecture/02-app-modules.md) 模块分区 / [motion-library](architecture/03-motion-library.md) 动效标准库）
├── design/              开发过程区（协作者受众；区入口 README 必备）：
│   ├── roadmap/           看板（面对非程序员：Q 任务 / backlog / 决策日志 / 风险簿）
│   ├── standards/         仓库规范（怎么做事的规则）
│   ├── plans/             实施计划（Phase 范围合同；Phase 轨启用时建立）
│   ├── specs/             设计稿与阶段进度报告（specs/phase-N/）
│   ├── adr/               决策记录【账本：编号递增、只增不改；INDEX 见 adr/README】
│   └── research/          调研沉淀【账本：新调查新开篇，结论冻结】
├── 【对外正文分区：start/ guides/ reference/ internals/——随软件进度渐进建立，不预建骨架】
└── 仓库根另有：briefs/（所有者本地输入区）、local/（本机路径表）、tmp/（临时产物）——均不入库
```

代码目录布局（仓库根）见 [standards/01](design/standards/01-repo-structure.md) §2，随项目初始化回填。

## 登记规则

- **新增文档区**（新目录、新入口文件）：必须登记本页目录树——防止孤儿文档。
- **单篇文档不逐条登记状态**：状态在文档头，进度唯一在 roadmap 看板，流水唯一在 CHANGELOG。
  （v1 的状态登记表已废除——同一信息多处维护必然腐烂。）
- 每阶段收尾核对：本页目录树与实际文件一致（孤儿清零，standards/04 §2.1）。
