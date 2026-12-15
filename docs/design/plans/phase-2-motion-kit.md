# Phase 2:动效标准库组件化与布局过渡 pilot

- 状态:定稿(2026-12-15 所有者确认)
- 日期:2026-12-15
- 关联:[00-roadmap.md](../roadmap/00-roadmap.md) §1 · [architecture/03-motion-library](../../architecture/03-motion-library.md) · [architecture/02-app-modules](../../architecture/02-app-modules.md) · [gallery-cards](../ui/gallery-cards.md) · [pages.md](../ui/pages.md) · ADR-0001 · ADR-0002 · [standards/10](../standards/10-ui-delivery.md) · [phase-1 合同](phase-1-ui-rebuild.md)
- 何时读:接手 Phase-2 工作、开工任一工作单元前、改动动效/转场/宫格重排时

## 1. 目标

按 [architecture/03-motion-library](../../architecture/03-motion-library.md) 的迁移顺序,把动效实现收成三层标准库
(驱动原语 → 预设 → 场景),补上布局过渡能力,并为第二场景(项目仓库管理)完成卡片按钮参数化与转场骨架解耦。

- 给谁用:后续所有界面动效(含第二宫格场景)的开发者;直接受益用户 = 宫格卡片数量/列数变化时获得平滑重排、
  需要「减少动效」的用户可在设置里一键关闭全部动画。
- 解决什么问题:现在不存在统一的动效规格与 `Presence` 原语(侧栏/目录手拼 `fold + reveal`),宫格弹簧常数
  混在通用 `motion.rs`,宫格弹簧不受 `theme.motion` 影响;第二场景要复用卡片与转场时会被写死宫格栈与
  `render_grid` 的骨架卡住;卡片数量变化(2×2↔3×3 等)目前静态跳变。

## 2. 范围

### 做

| # | 工作单元 | 内容(依据 architecture/03 迁移顺序 2~7) | 完成判据 |
|---|---|---|---|
| W1 | 动效标准库组件化 | `ui/motion/` 拆 `mod.rs`(时长规格表 + 预设 `fold`/`hover`/`reveal`)/`spring.rs`(一维 `Spring` + `spring_curve`,并按 W3 需要支持多轴)/`presence.rs`(`Presence` 状态机,支持中途反向);宫格弹簧常数与 `CardSpring` 归 `gallery/motion.rs`;侧栏、目录面板改用 `Presence` 并删手拼逻辑;新增配置项 `reduce_motion`,外观页加可见开关,全链路生效(时长类 `theme.motion = 0`,弹簧 / Presence / 转场直接到终态) | 拆分后结构符合 03 目标态;规格表唯一真源;侧栏/目录无手拼;原语单测(含 Presence 中途反向)与既有手感守门测试全绿;开关保存/重启保持,开/关行为单测 + 所有者目测 |
| W2 | 第二场景前置 | `gallery/card` 的 `card_view` 悬停按钮动作集合参数化(可为空/可配置);`transition.rs` 按「视图键 + 快照渲染函数」解耦,骨架只做位图合成与降级,宫格仅作为调用者提供视图键与快照来源 | 按钮集合为空时卡片可正常渲染/点击;转场集成测试(press → 捕获 → 位图动画 → 恢复)与布局测试全绿;Enter 360 / Exit 340 / Switch 280 参数与连点/降级路径零回归 |
| W3 | 布局过渡 pilot | ① `examples/motion_lab.rs`:cpui 独立窗口 + 简化卡(前 3 张文件夹/其余文档),与真实宫格同套列数几何(固定 9 卡,窗口宽度决定列数/卡宽,过阈值 2↔3↔4 列重排 + 滞后带);**无限画布式槽位模型**:槽位按 `(col,row)` 存活,既有槽位整体回缩/放大、新槽位右侧滑入、旧槽位右侧滑出;内容固定字号直排、排序瞬切、文件夹↔文档交叉淡化(0.18s);含第二调用者、窗口拉伸调参;k/c/滞后带可调;② 所有者实机目测、定稿弹簧参数(k=300 / c=40 / 滞后带 24px);③ `ui/motion/layout.rs`(LayoutSpec / hysteresis_cols / Slide 通用原语) + `gallery/layout.rs`(槽位状态机、网格尺寸弹簧、窗口化、类型淡化) + 单测/离屏布局测试(不做 `appearance` 卡片飞行;不做整卡内容缩放);④ 宫格接入:`gallery/mod.rs` 绝对定位槽位渲染、滞后带、内容直排瞬切、类型淡化、总高度变化与滚动协同 | 原型先经所有者目测定参并登记规格;`motion_lab` 换第二组数据无需改 `layout.rs` 内部;宫格 2↔3↔4 列 / 窗口拉伸 / 新槽位滑入旧槽位滑出 / 滚动锚定正常;既有宫格布局测试与弹簧守门测试全绿;所有者实机目测通过 |
| W4 | 债务小批次(Q 轨) | Q-115 i18n app 侧归一(`Provider*` 4 key / `preset_name()` 平行、语言/主题下拉硬编码走 i18n);Q-116 删除 `aimio-md` 的 `node_at` / `block_at` 及仅测试用途并同步 README;Q-117 免费源(google/microsoft)4xx body 透出(对齐 Q-111 状态原因口径) | 各自复现/回归测试 + 门禁全绿;独立提交,不阻塞 W1~W3 |

> 实施顺序:W1 → W2 → W3 → W4(W4 可穿插独立提交)。每单元完成后过门禁并按其完成判据自验,
> W1 设置开关与 W3 宫格动效过 standards/10 交付循环(所有者目测);W3 在原型调参后先停一次等所有者定参。

### 不做(明确排除;纳入须先修订本合同并经所有者确认,架构级影响另按 adr/README 立 ADR)

- 项目仓库管理场景本身(仓库卡、Git 集成、网络、新依赖)——本轮仅做前置解耦,仓库场景实现时另立 ADR。
- 读取 Windows 系统「减少动画」偏好(`SPI_GETCLIENTAREAANIMATION`)——记 backlog,本轮只做应用内配置开关。
- 发布准备(Inno 安装包、`.md` 文件关联、应用内更新 UI)与 Q-098 更新通道——外部条件未定,继续顺延。
- 渲染升级(KaTeX / Mermaid / HTML 白名单 / 远程图片缓存 / 语法高亮 / 富编辑器)。
- 分屏滚动同步等其余 backlog 条目;Phase-1 已定决策与已验收行为变更(回归零容忍)。
- 接管 cpui 内建动效(对话框、浮层、toast、树、分段);不预建 `repo/` 组。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 迁移顺序取全量 2~7 一次做完 | W1 标准库 → W2 第二场景前置 → W3 布局过渡 pilot | architecture/03 的 2~7 是一整套:第二场景前置与 pilot 互为验证,拆开要回头改卡片/转场 |
| 手感先原型后归一 | `examples/motion_lab.rs` 调参 → 所有者目测定稿 → 写进 `ui/motion/layout.rs` → 接宫格 | 手感是所有者裁决项(宫格弹簧已走同一流程);先原型避免真实宫格反复调参返工 |
| 组件化跑通用第二调用者验证 | `motion_lab` 提供另一组简化卡数据,不改 `layout.rs` 内部 | 对应 03 验证标准:第二调用者不改内部,接口抽象才成立;仓库场景未实现前用原型占位 |
| 动效开关做成应用内可见配置 | 配置项 `reduce_motion` + 外观页开关 + 标准库统一判断 | 补齐「宫格弹簧不受 `theme.motion` 影响」的缺口;系统偏好读取留 backlog,先给用户可用出口 |
| 第二场景只做前置 | 卡片按钮动作集合参数化(可为空)+ 转场骨架按「视图键 + 快照渲染函数」解耦 | 仓库管理涉及 Git / 网络 / 新依赖,须另立 ADR;前置完成即可让第二场景只提供数据 |
| 债务走独立 Q 轨 | Q-115~Q-117 各一行任务单,穿插提交 | 属快迭代小项;不混入 Phase-2 合同范围,失败/顺延不阻塞动效主线 |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Phase-2 合同 | 本文件(W1~W3 动效工作单元) | 各单元门禁 + 完成判据 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-115 | i18n app 侧归一(Provider* / preset_name / 语言主题下拉) | 单测 + 门禁全绿 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-116 | 删除 `node_at` / `block_at` 并同步 md README | 编译 + 测试 + 门禁全绿 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-117 | 免费源 4xx body 透出 | 复现测试 + 门禁全绿 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

> 逐条可执行;验收结果如实记录(passed / failed / skipped / not run,不混用)。
> 阶段报告写 `docs/design/specs/phase-2/report.md`。

- [ ] A1（一票否决）门禁:`cargo fmt --check` / `clippy --workspace -- -D warnings` /
      `cargo check --all-targets` / `cargo test --workspace --locked` / `bash scripts/check-size` /
      `bash scripts/check-secrets` 全绿。
- [ ] A2 W1 结构:`ui/motion/` 为 `mod.rs` + `spring.rs` + `presence.rs`;规格表唯一真源;
      宫格弹簧常数与 `CardSpring` 在 `gallery/motion.rs`;侧栏与目录面板走 `Presence`,无手拼
      `fold + reveal`;既有动效行为零回归。
- [ ] A3 W1 开关:外观页「减少动效」可开关、保存后重启保持;开启后时长类直接到终态、
      弹簧 / Presence / 转场即时到终态;关闭恢复;单测 + 所有者目测。
- [ ] A4 W2 前置:`card_view` 悬停按钮动作集合为空 / 可配置时正常渲染;转场骨架按「视图键 +
      快照渲染函数」工作;Enter/Exit/Switch 参数、连点与降级路径零回归(集成测试 + 布局测试)。
- [x] A5 W3 原型:`examples/motion_lab.rs` 可运行(窗口拉宽触发 2↔3↔4 列槽位重排/新槽位滑入/旧槽位滑出、滞后带回退、文件夹↔文档交叉淡化、第二调用者切换);
      所有者实机目测并记录定稿的弹簧参数与缩放策略到规格文档。
      —— 2026-12-15 所有者实机确认「感觉对了」并定稿 `k=300 / c=40 / 滞后带=24px`、内容固定字号直排（不做整卡缩放）；已登记 architecture/03。
- [ ] A6（一票否决）W3 宫格接入:列数 2↔3↔4、窗口拉伸连续过渡、反向、滚动锚定正常;
      槽位模型(既有槽位回缩/放大、新槽位侧滑进入、旧槽位滑出);内容固定字号直排、排序瞬切、
      文件夹↔文档类型切换淡入淡出;
      `motion_lab` 第二调用者不改 `layout.rs` 内部即可切换;既有宫格布局测试与弹簧守门测试全绿;
      所有者实机目测通过。
      —— 实现已完成（`ui/motion/layout.rs` + `gallery/layout.rs` + 宫格绝对定位接入；单测 4 例 +
      真实宫格 4→2→4 列离屏集成测试 + 既有布局/转场测试全绿），**待所有者实机目测勾选**。
- [ ] A7 W4 债务:Q-115 / Q-116 / Q-117 各自完成并有对应测试,未完成项注明去向不静默跳过。
- [ ] A8（一票否决）回归:既有宫格动效手感(Q-087/Q-088 已验收)、设置 / 翻译 / 文件链路零回归;
      Phase-1 验收清单由所有者继续并行勾选(不阻塞本轮,亦不以本轮门禁代替)。
- [ ] A9 文档同步:architecture/03 实现状态、architecture/02 目录树、pages.md 设置页外观行、
      CHANGELOG、CONTEXT、阶段报告 `specs/phase-2/report.md`。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 布局过渡缩放策略与弹簧参数需实机目测定稿 | 已定(2026-12-15) | 所有者实机确认 `k=300 / c=40 / 滞后带=24px`、槽位模型与内容固定字号直排;参数与规格已登记 architecture/03;真实宫格接入后待实机目测(若跳动再调显式滚动锚定) |
| 卡片排序 / 增删动画不自然(所有者 2026-12-15 反馈) | 已定 | 去除排序与增删动画:内容瞬时切换,只保留布局矩形过渡(见 architecture/03 布局过渡 §3) |
| Presence 与 cpui `animate_with` 两套进度源可能不同步 | 风险 | 以 `ui.elapsed` 为准;出现抖动再统一,记录到 architecture/03 |
| `Spring` 泛化多轴影响既有卡片一维用法 | 风险 | 保持一维 API/行为兼容(特例或默认泛型参数),既有弹簧单测与手感守门测试锁回归 |
| 宫格重排每帧多轴弹簧 + 窗口拉伸连续重排可能抬高帧耗时 | 风险 | 用既有布局测试 + perf 基准/离屏测量核对预算;必要时限制重排计算范围(仅可见卡片) |
| W3 手感目测是串行依赖 | 风险 | 原型独立于真实宫格先行,所有者定参后再接宫格;W4 债务批次穿插执行不空等 |
| Phase-1 验收并行可能产生失败项 | 风险 | 失败项在看板另开 Q 行修复,不混入本合同;发布 / Q-098 继续顺延 |
| 系统「减少动画」偏好读取 | 待定(后续) | 已记 backlog(触发条件:本轮应用内开关验收后评估) |
