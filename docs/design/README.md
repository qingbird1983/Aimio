# design —— 开发过程区

- 状态：定稿
- 日期：2026-12-12
- 关联：[docs/README.md](../README.md) · [docs/AGENTS.md](../AGENTS.md) · [standards/06 §3](standards/06-documentation.md)
- 何时读：协作者接手工作、查过程规则/计划/设计/决策时；对外访客通常不需要进入本区（[standards/01 §5](standards/01-repo-structure.md)）。

本区收容**一切开发阶段的产物**，按产物性质分类，受众是协作者（人与 AI）。对外文档在 `docs/` 直属分区
（随软件进度渐进建立，不预建骨架）；判据：描述"系统是什么/怎么用"→ `docs/` 直属，记录"我们怎么走到这里"→ 本区。

| 子区 | 是什么 |
|---|---|
| [roadmap/](roadmap/00-roadmap.md) | **看板（面对非程序员）**：唯一进度看板——Phase/Q 任务 / backlog / 决策日志 / 风险簿 |
| [standards/](standards/00-governance-index.md) | **治理规范**：怎么做事——治理总览（00）+ 完整规范（01~12） |
| [plans/](plans/) | **实施计划**：`phase-N-短主题.md`——Phase 范围合同（模板见 `plans/_phase-template.md`） |
| [specs/](specs/) | **设计稿与进度报告**：阶段详细设计与收尾《阶段进度报告》（`specs/phase-N/report.md`） |
| [ui/](ui/pages.md) | **界面资产**：界面清单与完成度（[pages.md](ui/pages.md)）、组件/状态/面板/颜色/悬停归一标准（[component-standards.md](ui/component-standards.md)）、动效标准（[motion-standards.md](ui/motion-standards.md)）、动作/CLI/快捷键标准（[action-standards.md](ui/action-standards.md)）、编辑功能闭环总表（[editing-flow-checklist.md](ui/editing-flow-checklist.md)）、文字/布局/图标/视觉基准 |
| [adr/](adr/README.md) | **决策账本**（只增）：满足立项门槛的架构与产品决策，INDEX 见 `adr/README.md` |
| [research/](research/) | **调研账本**（只增）：事实与数据沉淀，决策的依据（[01 架构审计 / 02 cpui 能力 / 03 UI 差距审计](research/)；[09 aimio-app 后端职责排查](research/09-app-backend-layering.md) 支撑模块分区设计；[10 全仓健康审计](research/10-ponytail-audit-2026-12-15.md)；[11 Markdown 渲染基线与升级参考](research/11-markdown-rendering-baseline.md) 支撑 Phase-3；[12 ArcMD 排版参考与 cpui 渲染适配评估](research/12-ArcMD与cpui渲染适配评估.md)；[13 全仓健康审计（第二轮复核+Phase-3 新代码）](research/13-ponytail-audit-2026-12-15.md)；[14 阅读区布局/滚动与 cpui 官方机制对齐调研](research/14-reading-layout-scroll-i18n-theme.md)；[16 全仓健康审计（Phase-7 收尾后）](research/16-ponytail-audit-2026-12-16.md)；[17 侧栏分区与文件树可行性评估](research/17-sidebar-sections-tree-eval.md)；[18 全仓健康审计（Phase-8 侧栏/预览精修期间）](research/18-ponytail-audit-2026-12-17.md)；[19 内存占用排查：图片全量解码缓存而非矢量缩略图](research/19-memory-image-audit-2026-12-17.md) 支撑 Q-154；[20 全仓健康审计（Q-158/Phase-9 之后）](research/20-ponytail-audit-2026-12-18.md)；[21 cpui 0.4.0 升级验证与优化点评估](research/21-cpui-0.4-upgrade-evaluation.md)；[22 cpui 官方优先对齐调研](research/22-cpui-official-alignment.md)；[23 全仓健康审计（Q-161/Q-162 之后）](research/23-ponytail-audit-2026-12-18.md)；[24 所见即所得编辑器参考调研（Winc/plinth/ArcMD）](research/24-wysiwyg-editor-references.md)；[25 全仓健康审计（Phase-10 W0~W7 之后）](research/25-ponytail-audit-2026-12-19.md)；[26 cpui 0.4.3 升级调研（破坏性/净收益与验证）](research/26-cpui-0.4.3-upgrade-evaluation.md)；[29 后端边界与依赖来源审计（纯逻辑残留、第三方来源、现状依赖保留与全量下沉口径）](research/29-core-boundary-dependency-audit.md)；[30 plinth 当前版本 Markdown 链路调研（自研与依赖边界、旧快照保留与可借鉴思路）](research/30-plinth-markdown-research.md)；[31 图片渲染四项问题与 SVG 引擎能力缺口调研](research/31-svg-rendering-gap.md)；[32 cpui 官方语法对齐全面排查（UI 层从头核对，待确认）](research/32-cpui-official-syntax-audit.md)；[34 UI 裸态审计 01：设置页 + 编辑页浮层](research/34-ui-audit-settings-editor-overlays.md)；[37 全仓健康审计（Q-204 验收之后）](research/37-ponytail-audit-2026-12-27.md)；[38 全仓健康审计（Q-218 修复轮验收之后）](research/38-ponytail-audit-2026-12-27.md)；[39 全仓健康审计（Q-219/220/221/205/206 之后）](research/39-ponytail-audit-2026-12-27.md)；[40 全仓健康审计（Q-222 修复轮/Phase-27/Phase-28 之后）](research/40-ponytail-audit-2026-12-29.md)；[41 全仓健康审计（Q-231~Q-234 四轮专项）](research/41-ponytail-audit-2026-12-29.md)；[42 PDF 查看评估（推荐 Windows.Data.Pdf，顺延）](research/42-pdf-viewing-evaluation.md)；[43 全仓健康审计（v0.1.3 发布之后，3 Must/17 Should/24 Nice）](research/43-ponytail-audit-2026-12-30.md)；[44 Markdown 语法覆盖盘点（自测总档实测，Q-239 之后）](research/44-syntax-coverage-inventory.md)；[45 全仓健康审计（Q-240~Q-245 之后，6 Must/12 Should/2 Nice）](research/45-ponytail-audit-2026-12-30.md)；[46 Winc 化统一编辑器重构调研对比](research/46-winc-unified-editor-refactor-evaluation.md)；[47 全仓健康审计（Phase-29 验收之后，5 Must/6 Should/3 Nice）](research/47-ponytail-audit-2027-01-01.md)；[48 cpui 0.5.0 升级调研（破坏面/性能与修复/验证）](research/48-cpui-0.5.0-upgrade-evaluation.md)） |

> 归属表与各子区规则见 [standards/06 §3](standards/06-documentation.md)；新增/删除子区时同步登记三处（根 `README.md`「更多文档」表 / `docs/AGENTS.md` / `docs/README.md`）。
