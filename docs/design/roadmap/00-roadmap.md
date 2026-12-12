# 路线图:总览

- 状态:维护中(唯一进度看板)
- 日期:2026-12-12
- 关联:[ADR 索引](../adr/README.md) · [standards/08](../standards/08-ai-collaboration.md) · [CHANGELOG](../../../CHANGELOG.md)
- 何时读:接手工作、领任务、查待办 / 轻量决策 / 活跃风险时——本表是唯一进度看板

## 1. 任务看板(本表是**唯一进度看板**)

> **防流水账规则(里程碑折叠制)**:上方「当前里程碑」只保留本轮未完成与本里程碑内新完成的任务;
> **状态列只写结论与去向**,不写文件清单、命令输出、截图或逐项实测(过程证据在 git 历史与 CONTEXT,
> 用户可见变更在 [CHANGELOG](../../../CHANGELOG.md))。里程碑发布(打 tag)后,已发布批次整体折叠进 §1.2。

### 1.1 当前里程碑(`v0.1.0` / Unreleased)

| 范围 | 能力摘要 | 设计文档 | 状态 / 遗留去向 |
|---|---|---|---|
| M0~M6 基础版(5 提交) | 骨架与逻辑层五 crate 迁入、文档/文件全流程、编辑器(查找替换/选区命令)、翻译闭环(mock+免费源+并发+窗口化)、Markdown 基础渲染与对照、设置六分区、宫格基础卡 | [ADR-0001](../adr/ADR-0001-cpui-replatform.md) | ❌ **UI 侧所有者验收未过(2026-12-12,briefs/111 截图对照)**:双标题栏、预览文字重叠、整页停在 L0 默认样式、宫格不可用——UI 层判定返工;逻辑层/翻译编排/门禁资产保留。差距审计沉淀 [research/03](../research/03-ui-gap-audit-2026-12-12.md) |
| 治理对齐 | T2 治理体系装机(standards 00~10 / .agents 中枢 / ADR 制 / 看板 / 视觉基准 / 调研沉淀),工作方式立规「先设计文档后代码」 | [standards/00](../standards/00-governance-index.md) | ✅ 完成(2026-12-12) |
| **Phase-1:UI 精修重做** | W1 P0 硬 bug(单标题栏 / 多行测量)→ W1b 离屏自检工具(shot,AI 自检截图)→ W2 组件层(token+Card/SettingRow/Chip 等)→ W3~W9 逐页(窗口壳顶栏 / 预览 / 侧栏 / 宫格含真快照管线 / 设置含 provider 对话框 / 编辑器 / 对话框空态)→ W10 收尾(HUD / README / 报告);全部页面目标 L2,验收 = 逐页对照 briefs/111 所有者目测 | [phase-1-ui-rebuild.md](../plans/phase-1-ui-rebuild.md)(**定稿 2026-12-12**) | 进行中(2026-12-12):**W1 已完成**(单标题栏改 `decorations(false)`;段落行高改 `rich_text.line_height` 去手动定高;窗口标题改 `ui.set_title` 且只显示文件名;门禁绿);**W1b 已完成**(`examples/shot` 离屏出图:empty/document/preview/settings,`--page/--size/--theme/--path/--out`,自检图存 briefs/assets/phase-1);下一动作 **W2 组件层** |

状态取值:`未开始` / `进行中` / `✅ 完成(日期 + 结论)` / `❌ 未过验收(原因 + 去向)` / `⏳ 顺延(触发条件)` / `🚫 不做(理由,仅所有者明确否决时使用)`。

### 1.2 已发布里程碑摘要

- 无(项目尚未发布任何版本)。

## 2. 工作单元:双轨(判定标准,详见 [standards/08 §2](../standards/08-ai-collaboration.md))

**判定**:满足任一 → 必须 **Phase**(架构级变更 / 高风险 / 新依赖引入 / 跨阶段影响);其余所有者指派任务 → 默认 **Q**。

### 2.1 Phase 轨(重流程)

1. **文档定稿**:phase 合同(`plans/phase-N-短主题.md`,模板见 [_phase-template.md](../plans/_phase-template.md))与设计稿(`specs/`)定稿;满足 ADR 门槛的取舍写 ADR([adr/README.md](../adr/README.md))。
2. **实现**:遵守 `standards/02`、`05`、`06` 与「产品流程先行」([standards/08 §3](../standards/08-ai-collaboration.md))。
3. **验收**:逐条执行验收场景,结果写入《阶段进度报告》(`specs/phase-N/report.md`);UI 交付过 [standards/10](../standards/10-ui-delivery.md) 走查。
4. **收尾**:进度报告(含体量核对与 [standards/09](../standards/09-standards-review.md) 规范复查)→ 更新本看板 → CHANGELOG 里程碑条目 → tag(须授权)。

### 2.2 Q 轨(快迭代,轻流程)

- **建单**:在 §1.1 建行即任务单(一句话目标 + 交付形态 + 自验方式);设计有变更先改文档再改码。
- **结单**:状态格只写「✅ 日期(一句结论 / 遗留去向)」,不复述过程;收获进 CHANGELOG,教训进 pitfalls。
- **每轮开工步骤 0 = 债务清点**:过一遍 §3 Backlog + CONTEXT 未决 + 上轮移交,逐条裁决本轮收或移交去向。
- **收尾**:重写 CONTEXT、沉淀 pitfalls/skills、跑 `bash scripts/check-size` 与 `bash scripts/check-secrets`。

## 3. Backlog(现役待办唯一通道,升格架构级立项先写 ADR)

> **只保留尚未实现的条目**。**暂缓 ≠ 否决**:所有者说"以后再说"记 `⏳ 顺延`(附触发条件);仅明确否决才记 `🚫 不做`(附理由)。

| 分类 | 条目 | 状态 | 触发条件 / 说明 |
|---|---|---|---|
| 渲染 | KaTeX / Mermaid / HTML 白名单 / 远程图片缓存 | 待办 | 渲染升级阶段;参考 plinth(Apache-2.0 可复制),Winc 只读;ADR-0001 降级项 |
| 渲染 | 代码块 tree-sitter 语法高亮 | 待办 | 渲染升级阶段(基础版 mono 无高亮) |
| 编辑器 | 自定义富编辑器(高亮 + 行号)与快捷键录制 UI | 待办 | 参考 plinth-editor;cpui textarea 能力不足时立项 |
| 宫格 | 快照管线精修(预取策略 / 多页快照 / 缩放过场动效) | 待办 | 初版(首屏单页 + 哈希缓存)随 Phase-1 W6 交付(cpui-test Harness 离屏,ADR-0002);精修项待其验收后评估 |
| 宫格 | 卡片拖拽、列表视图、40+ 卡压测 | 待办 | 对齐原版 backlog 条目;宫格重做后评估 |
| 阅读 | 大纲面板(停靠/悬浮/跳转)与分屏滚动同步 | 待办 | 数据(outline)已就绪;Phase-1 UI 重做排期内 |
| 性能 | 帧耗时 HUD 与滚动预算量具 | 待办 | 替代 gpui-fps;Phase-1 收尾前建立 |
| 发布 | Inno 安装包与 `.md` 文件关联、应用内更新 UI(aimio-update 已就位) | 待办 | Phase-1 之后的发布阶段 |
| 治理 | 每包 README 补齐(crate 说明书:用途/安装/用法/测试命令/依赖边界) | 待办 | standards/01 §2;Phase-1 收尾核对 |
| 治理 | `.github/workflows/ci.yml` 触发策略确认(远端仓库就绪后) | ⏳ 顺延 | 本地门禁先行;建远端时按 ADR-0011(原工程)口径配置 |

## 4. 轻量决策日志(仅保留现行有效、未够 ADR 门槛的小决策)

> 架构级 / 难逆转决策统一在 **[ADR 索引](../adr/README.md)** 维护,本表不重复。

| 日期 | 决策 | 理由 |
|---|---|---|
| 2026-12-12 | **离屏渲染采用 cpui-test Harness**([ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md)):rune(MIT)调研确认其 GPU 栈不可移植,但 cpui 官方测试 crate 提供无窗口渲染——两项落地:W1b AI 自检工具 shot(P-001 根因的机制修复)+ W6 宫格真快照管线(ADR-0001 降级项升级);调研与设计见 [research/04](../research/04-offscreen-render.md) | 所有者指示研究 rune 的 AI 自截图能力;cpui-test 是官方 publish 常规 crate,接触面收在 aimio-app(dev-dependencies + 快照模块),逻辑层不受影响 |
| 2026-12-12 | **UI 交付失败返工,工作方式立规「先设计文档后代码」**:所有者裁定 M0~M6 的 UI 交付物不合格(差距审计见 research/03);后续 UI 工作按 Phase 轨——phase 合同 + 视觉基准对照定稿后才动代码;严禁"能跑就交"。教训入 [P-001](../../../.agents/pitfalls/P-001-复刻UI直用框架默认样式停在L0.md) | 复刻项目的验收口径是「逐项对照原版实物」,不是「功能可跑」;先文档后代码保证任意会话都能对齐(所有者 2026-12-12 指示) |
| 2026-12-12 | 治理体系 T2 装机(govern 技能装配,模板 v2.1);Aimio-MD 沿用原工程全部治理规范,工具链回填为本仓实际(cpui path 依赖 / rust 1.89 / check-size bash 版) | 所有者指示对齐原仓库治理,避免会话间重复调研(标准 08 冷启动原则) |
| 2026-12-12 | 编译门禁四件套 + check-size + check-secrets 为提交前置;UI 交付一律走 standards/10 完成度分级,页面清单逐页登记 | 原工程惯例沿用;「检查绿 ≠ 完成」立为硬规则 |

## 5. 风险登记簿(仅保留活跃风险)

| 风险 | 等级 | 对策 |
|---|---|---|
| cpui 0.x 迭代快、API 可能破坏(当前 path 依赖) | 高 | 接触面收在 `aimio-app` 一层;升级窗口化、独立提交;关键用法以官方 doctest 为准并沉淀 pitfalls |
| cpui 能力缺口(窗口模糊 / 富编辑器)影响复刻保真度 | 中 | 已在 ADR-0001 逐项登记降级形态(离屏渲染缺口已被 ADR-0002 关闭);缺口收敛条件写入 backlog 触发条件;渲染升级参考 plinth(Winc 只读) |
| UI 返工工作量(整层 L0→L2) | 中 | Phase-1 先合同后实现,按页面清单逐页推进;组件层先行避免逐页拼原子元素;每页过所有者目测再进下一页 |
| Winc GPL-3.0 传染红线 | 低 | 只读禁止复制;plinth/quiet-md 引用按许可证纪律保留声明(standards/03) |
| 逻辑层与原版漂移(双仓并行演化) | 低 | 迁入即冻结;跨仓同步走显式 diff 而非记忆;漂移处在本仓 ADR 登记 |
