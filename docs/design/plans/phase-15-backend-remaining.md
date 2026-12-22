# Phase 15：后端域下沉 P2~P4——`aimio-editor` / 翻译扩展 / `aimio-gallery` / `aimio-platform`

- 状态：已完成并验收（2026-12-22 所有者验收通过；P2/P3/P4 已落地并分提交，[阶段报告](../specs/phase-15/report.md)）
- 日期：2026-12-22
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3 ·
  [ADR-0016 UI 层零纯逻辑](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../standards/11-backend-first.md) ·
  [03 app 可独立后端清单](../specs/phase-12/03-app-backend-extraction-inventory.md) ·
  [Phase-14 方案](phase-14-workspace-backend.md) ·
  [Phase-15 设计稿](../specs/phase-15/00-backend-remaining.md)
- 何时读：确认 ADR-0016 收口范围、实施/验收 P2~P4 后端域下沉或修改编辑/翻译/宫格/平台入口前。

## 1. 目标

按 ADR-0016 与 [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md)，完成 Phase-14 之后的
全部剩余批次，使 `aimio-app` 只留 UI 适配/覆盖层/语句编排：

- **P2 `aimio-editor`**：新建零 UI crate，承接源码编辑器模型/行布局/高亮、查找替换状态与命令计划、
  富文本源码框纯计算、富文本查找状态。
- **P3 扩展 `aimio-translate`**：承接翻译窗口/目标选择、导出/缓存清理判定、翻译会话线程调度、
  提供商探测/models.dev 目录拉取与缓存、文档解析成翻译单元；`aimio-config`/`aimio-update` 维持既有职责。
- **P4 `aimio-gallery` + `aimio-platform`**：新建两个零 UI crate，分别承接宫格卡片数据/目录装配/
  缩略任务预算规划/缩放规格，以及单实例互斥/命名管道 IPC/路径转发。

**不改变任何用户可见行为。**

## 2. 范围

### 做

- **P2（`aimio-editor`）**
  - 迁移 `editor/model`、`editor/layout`、`editor/highlight` 与测试；查找状态/命中重算/步进/
    全部替换编辑计划；选区包裹/链接命令计划与选区载荷类型；富文本源码框上下文与插入/退格/
    删除/剪切纯计算；富文本查找状态与替换后下一命中定位。
  - App 只留 `EditorCommand` 门控/执行、输入/IME/绘制/剪贴板事件适配与事务应用；`preview/highlight`
    收窄为只重导出 `Token`/`TokenKind`。
- **P3（扩展 `aimio-translate`）**
  - 翻译窗口/目标选择与可见源块；导出目标与缓存目录清理判定；`TranslateEvent`/`UnitResult`/
    `spawn_session`（N worker + panic 兜底 + 注入唤醒端口）与缓存落盘节流判定；
    探测请求（模型列表/连接测试/免费源/指定模型测试）与 models.dev 目录缓存/刷新；
    文档 → `Parsed`（`RichDoc` + 翻译单元 + 大纲块范围）。
  - App 保留 `EngineFingerprint`、`settings_probe` 事件循环/线程适配、错误文案映射与设置页/翻译视图。
- **P4（`aimio-gallery` + `aimio-platform`）**
  - `aimio-gallery`：卡片模型/扫描树查找/目录条目装配/文件夹前纸与层数、缩略预算常量与估算、
    任务规划（根文档→文件卡前纸、去重、预算截断）、缩放比例/内容宽纯计算。
  - `aimio-platform`：单实例互斥（`CreateMutexW`）、命名管道监听/发送与重试、转发路径队列、
    可注入唤醒端口；非 Windows 桩。
  - App 保留 `ThumbStore`/预取线程与 `ui.waker()` 调度/渲染会话、`MessageBoxW`、路径落工作区与入口编排。
- **结构守卫**：新 crate 各自 `tests/dependency_guard.rs`（零 `cpui`/`aimio-app`）；新增
  `crates/aimio-app/tests/phase15_structure_guard.rs` 禁止 app 回潮 P2~P4 纯逻辑实现与 OS IPC FFI，
  断言 app 经各后端公开入口调用（与既有 `structure_guard.rs` 合计 7 条）。
- **收尾**：文档同步、全门禁、行为回归、性能/截图自检、阶段报告、所有者验收。

### 不做（明确排除）

- 不改变用户可见行为、界面布局/文案/主题/动效、配置格式、缓存路径与译文写盘口径。
- 不新增外部依赖（不新增 `windows`/`winapi` 等 crate，平台 FFI 沿用 std + `#[link]` 声明）。
- 不新增 ADR（沿用 ADR-0016）；不退役 `aimio-md`/`aimio-richtext` 门面；不改 `third_party/cpui`；
  Winc 只读不抄。
- 不把 `ThumbStore` 渲染会话/`LayoutCache` 句柄与预取线程搬进 gallery（依赖 UI 渲染会话，留 app 适配并登记边界）；
  不顺手做清单外逻辑。
- 不升级版本号、不重建安装版（用户可见行为不变；如需重建由所有者决定）；不推送/不打 tag。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| `aimio-editor` / `aimio-gallery` / `aimio-platform` 逻辑 crate 与公开入口 | 功能完成 | 纯逻辑单测 + 依赖守卫；零 UI |
| `aimio-translate` 扩展模块与公开入口 | 功能完成 | 会话/窗口/导出/探测/解析单测与既有集成测试全绿 |
| `aimio-app` 接线与旧实现删除 | 功能完成 | 用户可见行为零回归；Harness 行为测试与自检通过 |
| 结构守卫扩展 | 功能完成 | 依赖方向与 app 禁逻辑规则固化 |
| 文档与阶段报告 | 定稿 | 架构/规范/看板/变更记录/报告同步 |

> 本阶段无 UI 交付物，不涉及 standards/10 完成度分级；UI 零变化本身是验收项。

## 4. 开工前置条件

- Phase-14（P1）已验收；本方案与 [设计稿](../specs/phase-15/00-backend-remaining.md) 经所有者确认。
- 既有门禁全绿；依赖图确认：新 crate 不依赖 `cpui`/`aimio-app`，与现有逻辑 crate 无环。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | `crates/aimio-editor`（P2，含 README/依赖守卫）、`crates/aimio-translate/src/{window,export,session,probe,parse}.rs`（P3）、`crates/aimio-gallery`、`crates/aimio-platform`（P4，各含 README/依赖守卫）；`aimio-app` 接线与旧实现删除；`crates/aimio-app/tests/phase15_structure_guard.rs`；根 `Cargo.toml`/`Cargo.lock`、`crates/aimio-app/Cargo.toml`、`crates/aimio-translate/Cargo.toml` |
| 文档 | [设计稿](../specs/phase-15/00-backend-remaining.md)、`docs/design/specs/phase-15/report.md`、`crates/aimio-editor/README.md`、`crates/aimio-gallery/README.md`、`crates/aimio-platform/README.md`、`architecture/02-app-modules.md`、根 `AGENTS.md`、`standards/01 §2`、03 清单、roadmap、CHANGELOG、CONTEXT |
| 其他 | 无新外部依赖、无 cpui 改动、无安装版要求 |

## 6. 验收场景（逐条可执行；结果记入 report.md）

- [ ] **A1（一票否决）门禁**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、
  `bash scripts/check-size`、`bash scripts/check-secrets` 全绿。
- [ ] **A2 crate 边界**：`cargo tree -p aimio-editor`/`aimio-gallery`/`aimio-platform`/`aimio-translate`
  无 `cpui`/`aimio-app`；各 `dependency_guard` 通过；app 只经公开入口调用。
- [ ] **A3 P2 等价**：源码编辑器模型/布局/高亮/查找/命令计划、源码框输入纯计算、富文本查找状态
  单测随迁/重建通过；app 编辑交互与既有 Harness 测试全绿。
- [ ] **A4 P3 等价**：翻译窗口/目标选择、导出与缓存清理、会话线程调度与缓存节流、探测与目录缓存、
  文档解析成单元测试通过；既有翻译/设置行为测试全绿。
- [ ] **A5 P4 等价**：宫格卡片模型/目录装配/前纸/路径归一、缩略预算与任务规划、缩放规格、单实例
  互斥/管道转发测试通过；既有宫格/缩略/单实例行为测试与 `cargo xtask selfcheck --perf --shots` 通过。
- [ ] **A6 结构守卫**：app 不再出现 P2~P4 纯逻辑实现（编辑核心/翻译窗口导出探测会话/宫格预算与
  卡片装配/OS IPC FFI）；守卫测试可复现失败。
- [ ] **A7 文档同步**：架构模块文档、根 `AGENTS.md` 仓库地图、`standards/01 §2` crate 表、03 清单、
  roadmap、CHANGELOG、crate README、阶段报告全部更新且无孤儿/断链；无新 ADR（沿用 ADR-0016）。
- [ ] **A8 所有者验收**：真实使用路径走查（编辑器输入/查找替换/源码框、翻译启动/流式/取消/导出、
  设置探测、宫格缩略/进入目录、单实例转发）与迁移前一致。

## 7. 依赖与风险

- 依赖：ADR-0016 原则与 03 清单 P2~P4；既有逻辑 crate 公开 API（`aimio-markdown`、`aimio-workspace`、
  `aimio-config`、`aimio-i18n`、`aimio-update`）；`aimio-translate` 新增 `aimio-markdown` 直接依赖
  （解析翻译单元/导入 `RichDoc`）。
- 风险 1：P2 编辑交互与渲染耦合，拆缝易变成第二套逻辑。对策：只迁纯模型/几何/查找/命令计划，
  App 保留事件与事务应用；结构守卫按实现符号检查。
- 风险 2：P3 会话线程与 UI waker 深绑。对策：`spawn_session` 注入唤醒端口；App 只提供 `ui.waker()`
  并转发事件；缓存节流判定纯函数化。
- 风险 3：P4 宫格缩略缓存与渲染会话耦合。对策：先迁可独立的数据装配/预算/规划/缩放；渲染会话与
  预取线程留 app 并在设计稿/README 登记边界，不复制第二套逻辑。
- 风险 4：平台 FFI 安全。对策：沿用既有 `#[link]` 声明与 SAFETY 注释，只搬互斥/管道协议，
  `MessageBoxW` 留 app；Windows 单测覆盖互斥与坏客户端存活。
