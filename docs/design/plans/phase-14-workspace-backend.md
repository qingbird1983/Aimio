# Phase 14：后端域下沉 P1——`aimio-workspace`（工作区/文件/文档域）

- 状态：已完成并验收（2026-12-22 所有者按默认定稿：完整 P1、workspace 直接依赖 `aimio-translate` 缓存 API、默认不重建安装版、按 M1/M2 子域/M3 分提交；M1/M2/M3 已落地，所有者验收通过；[阶段报告](../specs/phase-14/report.md)）
- 日期：2026-12-22
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3 ·
  [ADR-0016 UI 层零纯逻辑](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../standards/11-backend-first.md) ·
  [03 app 可独立后端清单](../specs/phase-12/03-app-backend-extraction-inventory.md) ·
  [Phase-14 设计稿](../specs/phase-14/00-workspace-backend.md)
- 何时读：确认下一轮排期、实施/验收 `aimio-workspace` 下沉或修改工作区/文件/文档域入口前。

## 1. 目标

按 ADR-0016 与 [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md) P1 批次，
新建零 UI 逻辑 crate `aimio-workspace`，承接工作区扫描、路径规范、格式过滤、树/侧栏行模型、
面包屑、文档会话与缓存目录、文件动作、保存写盘判定、链接解析与大纲提取等纯逻辑，并暴露唯一
公开入口；`aimio-app` 只保留 UI 适配、交互覆盖层与语句编排。**不改变任何用户可见行为。**

## 2. 范围

### 做

- **M1 crate 骨架与零 UI 骨架迁移**
  - 新建 `crates/aimio-workspace`（零 `cpui`/零 `aimio-app`），按域分模块并提供唯一 facade；
    依赖只走既有逻辑 crate（`aimio-config`/`aimio-markdown`/`aimio-translate` 与既有 `trash`），
    依赖图登记且无环。
  - 迁移今日零 UI 的工作区/文件/文档纯逻辑：工作区扫描与条目树、路径规范化/去重/前缀比较/
    根匹配、工作区根显示名、格式判断；侧栏可见行扁平化模型；文档面包屑链；文件命名校验/空闲名/
    大小写安全重命名/Markdown 目标枚举/译文缓存迁移/跨设备判定。
  - 等价测试随迁（或在新 crate 重建），app 改调 `aimio-workspace` 公开入口并删除旧实现。
- **M2 混合文件拆接缝下沉**
  - 内容显示过滤：格式判断与树剪枝纯逻辑进 workspace；App 保留可见树缓存句柄与输入收集。
  - 文档域：文档加载/缓存目录/缓存作用域与旧作用域回退/未保存保存目标/外部修改检测/最近打开
    数据规则进 workspace；App 的切换/清空编排与对话框保留。
  - 链接域：链接目标解析（`#slug` 锚点、相对 `.md` 路径、锚点百分号解码）、GitHub 标题 slug、
    同文件判定进 workspace；跳转/滚动/弹窗留 App。
  - 大纲域：标题纯文本提取进 workspace；面板渲染/开合/滚动跟随留 App。
  - 文件动作域：新建文档/文件夹、副本、重命名、移动、删除、缓存迁移、路径前缀迁移的纯逻辑与
    结果/错误类型进 workspace；确认框/toast/刷新侧栏与配置写回留 App。
  - 保存域：原子写盘、另存目标规整与冲突检测、外部修改检测进 workspace；对话框/toast/状态更新留 App。
  - 每个子项先补等价测试，再迁实现、删旧实现；App 侧不新增第二套逻辑分支。
- **M3 收尾**
  - 结构守卫：后端依赖守卫（`aimio-workspace` 零 `cpui`/`aimio-app`）+ app 禁出现扫描/过滤/
    写盘/链接解析/大纲提取/文件动作实现与后端私有模块引用。
  - 文档同步：`architecture/02-app-modules.md`、根 `AGENTS.md` 仓库地图、`standards/01 §2` crate 表、
    03 清单入口表、roadmap、CHANGELOG、crate README、阶段报告。
  - 全门禁、行为回归、性能基准不劣化、所有者验收。

### 不做（明确排除）

- 不做 P2 `aimio-editor`、P3 扩展 translate/config/update、P4 `aimio-gallery`/`aimio-platform`。
- 不退役迁移期门面 crate `aimio-md`/`aimio-richtext`；不改 `aimio-markdown` 分层与公开 API 语义。
- 不改变用户可见行为、界面布局/文案/主题/动效、配置格式、缓存路径与译文写盘口径。
- 不新增外部依赖（`trash` 由 app 移入 workspace 属既有依赖）；不改 `third_party/cpui`；不引用
  外部渲染库；Winc 只读不抄。
- 不顺手做图片类编辑（另开版）、Phase-8 剩余（W4）、其它 backlog 项；不把状态栏字数统计、
  滚动/排版几何等清单外逻辑塞进本轮。
- 不改变「原文仅由保存写回」「网络只在 translate/update」等既有红线。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| `aimio-workspace` 逻辑 crate 与公开入口 | 功能完成（默认） | 纯逻辑单测 + 依赖守卫；零 UI |
| `aimio-app` 接线与旧实现删除 | 功能完成 | 用户可见行为零回归；Harness 行为测试与自检通过 |
| 结构守卫扩展 | 功能完成 | 依赖方向与 app 禁逻辑规则固化 |
| 文档与阶段报告 | 定稿 | 架构/规范/看板/变更记录/报告同步 |

> 本阶段无 UI 交付物，不涉及 standards/10 完成度分级；UI 零变化本身是验收项。

## 4. 开工前置条件

- 本方案与 [设计稿](../specs/phase-14/00-workspace-backend.md) 经所有者审阅定稿。
- 既有门禁全绿；工作区干净。
- 依赖图确认：`aimio-workspace` 不依赖 `cpui`/`aimio-app`，与现有逻辑 crate 无环。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | `crates/aimio-workspace`（facade + 各域模块 + 单测/依赖守卫）；`aimio-app` 接线与旧实现删除；`crates/aimio-app/tests/structure_guard.rs` 扩展；根 `Cargo.toml` 成员/依赖 |
| 文档 | [设计稿](../specs/phase-14/00-workspace-backend.md)、`docs/design/specs/phase-14/report.md`、`crates/aimio-workspace/README.md`、`architecture/02-app-modules.md`、根 `AGENTS.md`、`standards/01 §2`、03 清单入口表、roadmap、CHANGELOG、CONTEXT |
| 其他 | 无新外部依赖、无 cpui 改动、无安装版要求（用户可见行为不变；如需重建由所有者决定） |

## 6. 验收场景（逐条可执行；结果记入 report.md）

- [ ] **A1（一票否决）门禁**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、
  `bash scripts/check-size`、`bash scripts/check-secrets` 全绿。
- [ ] **A2 crate 边界**：`cargo tree -p aimio-workspace` 无 `cpui`/`aimio-app`；依赖仅限已登记的
  逻辑 crate 与既有 `trash`；依赖守卫测试通过；`aimio-app` 只经 `aimio_workspace` 公开入口调用。
- [ ] **A3 零 UI 骨架等价**：扫描规则（仅 `.md`/`.markdown` 大小写不敏感、空目录保留、忽略点目录与
  `node_modules`/`target`、不跟随符号链接、目录前文件后排序、条目/深度截断）与路径规则（原生分隔符、
  绝对化、`\\?\` 去除、配置路径去重、根匹配最长前缀、面包屑链）；侧栏行模型（分组行/工作区行/
  条目行/空态/格式空态、折叠与展开动画 share/guides）；文件辅助（命名校验、空闲名、大小写安全重命名
  回滚、目标枚举、缓存迁移、跨设备判定）——等价测试全部通过，行为与迁移前一致。
- [ ] **A4 混合文件下沉等价**：格式过滤（仅所选格式、空选清空、新建/定位目录例外、祖先链保留）、
  文档域（加载/失败状态、缓存目录、缓存作用域与旧作用域回退、保存目标、外部修改检测、最近打开）、
  链接域（GitHub slug 与去重、锚点/相对 `.md`/百分号解码、同文件判定）、大纲域（标题纯文本提取）、
  文件动作（新建/副本/重命名/移动/删除/缓存迁移/路径前缀迁移）、保存域（原子写、另存补扩展名与冲突
  拒绝、外部修改拒写）——等价单测与既有 Harness 行为测试全部通过。
- [ ] **A5 行为零回归**：侧栏/宫格/文档切换/保存/链接/大纲/文件动作/翻译缓存相关既有测试与
  `cargo xtask selfcheck --perf --shots` 通过；性能基准不劣化（200KB/1MB 与宫格 p95 基线不回退）。
- [ ] **A6 结构守卫**：`aimio-app` 不再出现扫描/过滤/保存写盘/链接解析/大纲提取/文件动作实现与
  后端私有模块引用；守卫测试可复现失败（新增违规符号/依赖会红）。
- [ ] **A7 文档同步**：架构模块文档、根 `AGENTS.md` 仓库地图、`standards/01 §2` crate 表、
  03 清单入口表、ADR INDEX（无新 ADR 则注明沿用 ADR-0016）、roadmap、CHANGELOG、crate README、
  阶段报告全部更新且无孤儿/断链。
- [ ] **A8 所有者验收**：真实使用路径走查（打开工作区、侧栏展开/过滤、文档切换/保存、文件新建/
  重命名/移动/删除、链接与大纲跳转）与迁移前一致。

## 7. 依赖与风险

- 依赖：ADR-0016 原则与 03 清单 P1 范围；`aimio-markdown` 的 `parse` 公开入口（大纲/标题解析）；
  `aimio-config`（配置/格式枚举/原子写）与 `aimio-translate`（缓存路径/缓存载入）公开 API。
- 风险 1：混合文件与 `App` 字段深绑，拆缝易变成第二套逻辑。对策：设计稿逐项给纯内核输入/输出
  与 App 适配边界；先补等价测试再迁；App 只留状态收集与结果应用。
- 风险 2：行为回归（文档切换/保存/文件动作/缓存迁移涉及数据安全）。对策：保存/外部修改/删除/迁移
  用例优先补测试；不改变原子写与外部修改拒写语义；全量门禁 + 行为回归。
- 风险 3：crate 依赖方向与循环（workspace 需 `aimio-translate` 的缓存 API）。对策：依赖图登记
  在设计稿；若实现中出现环或边界争议，先报所有者调整，不在 app 留临时副本。
- 风险 4：范围膨胀（顺手搬清单外逻辑/UI 状态）。对策：合同「不做」清单约束；新发现记 backlog。
