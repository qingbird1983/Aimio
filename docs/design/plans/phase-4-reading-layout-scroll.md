# Phase 4：阅读区布局与滚动体系

> 本文件是阶段的**范围合同**：做/不做清单与验收场景一经定稿即约束实现。
> 关联调研：[research/14](../research/14-reading-layout-scroll-i18n-theme.md)（已定稿）。

- 状态：定稿（2026-12-15；所有者确认按调研推荐方案执行）
- 日期：2026-12-15
- 关联：[roadmap](../roadmap/00-roadmap.md) §1 · [standards/10](../standards/10-ui-delivery.md) ·
  [visual-baseline](../ui/visual-baseline.md) §4

## 1. 目标

把预览 / 分栏 / 源码 / 译文四个视图的滚动外壳与页面几何统一到 cpui 官方页面结构
（`layout.md` §6/§9）：**滚动容器占满阅读 pane，内容在内部限宽居中**。滚动条贴 pane 边、
两侧空白区滚轮可用；目录点击固定时长平滑跳转并跟随正文；分栏左右滚动同步；译文视图
接入与预览同一套整篇排版，不再出现表格裁切与块间距错位。

## 2. 范围

### 做

- W1 阅读几何单一真源与滚动外壳：预览单栏、分栏右栏、目录停靠计算、页边距/列宽/状态栏坐标。
- W2 源码页：textarea 铺满 pane 的 API 试验；可行则滚动条贴边、文字内缩；不可行则保留现状并登记 backlog。
- W3 译文视图：从 `ui.list` 行模型迁移到「块窗口化 + 阅读滚动容器」，复用预览块渲染与块间距。
- W4 目录：原文/译文都跟随正文滚动；长目录当前项滚进面板；点击正文平滑跳转（原版 320ms
  easeOutCubic + 用户滚动打断 + 终点校正；`reduce_motion` 直达）。
- W5 分栏同步：编辑器 ↔ 右栏（原文 scroll / 译文块流）按 progress 双向跟随，锚点吸收防回弹。
- W6 测试与样本：阅读样本文档、`cpui-test` 离屏行为用例、纯逻辑单测、实机目测清单。

### 不做（明确排除）

- i18n（Fluent 迁移）与主题（System/Appearance/文本缩放）→ Phase-5；本阶段不改文案机制与主题机制。
- 自绘富文本编辑器；若 W2 试验失败，只登记 backlog，不在本阶段改写编辑器。
- 表格列宽算法、公式/Mermaid/SVG/图片解码能力扩展；只修「在译文视图中的布局接入」。
- 目录面板视觉改版（宽度、配色、头部按钮）；只做滚动行为与当前项入视口。
- 新增依赖、网络调用或 cpui 版本升级；不改配置 schema。
- 文档色板（飞书视觉基准）本身。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| 阅读几何/滚动外壳/译文窗口化/同步逻辑 | 功能完成 | 纯逻辑有单测，渲染有离屏行为用例 |
| 四个视图的阅读区 UI | **L2 精修** | 滚动条位置、空白区滚轮、跳转手感、目录跟随、表格不裁切逐项走查 |
| 源码页滚动条贴边 | 尽力 L2 | 以 cpui API 试验结论为准；失败项登记 backlog 且报告注明 |

## 4. 开工前置条件

- [research/14](../research/14-reading-layout-scroll-i18n-theme.md) 定稿；Phase-3 已完成。
- cpui 官方 `layout.md` §6/§9 与 `testing.md` 已读；`cpui-test` 可用于离屏行为用例。
- 阅读样本文档就绪（表格 5 列/6 列、代码块、图片、标题、引用、嵌套列表、长目录）。
- 工作区干净；实现从 main 拉 feature 分支（提交授权按根 AGENTS）。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | `workspace/panes.rs`、`workspace/outline.rs`、`translate/translate_view.rs`、`preview/md_view.rs`、`preview/md_window.rs`、`preview/table.rs`（仅接入面）、`app.rs`（滚动/跳转状态） |
| 文档 | [specs/phase-4/00-scroll-layout.md](../specs/phase-4/00-scroll-layout.md)、[01-jump-outline-sync.md](../specs/phase-4/01-jump-outline-sync.md)、[02-translate-view-layout.md](../specs/phase-4/02-translate-view-layout.md)、`report.md` |
| 其他 | 阅读样本文档 fixture、离屏行为用例、`shot` 页面参数（如需） |

## 6. 验收场景（逐条可执行；结果记入 report.md）

- [ ] **A1 预览滚动条位置**：打开阅读样本 → 单栏预览；滚动条右缘距 pane 右边 ≤ 2px；
      左右两侧空白区滚轮都能滚动正文。
- [ ] **A2 分栏一致**：分栏布局；右栏滚动条贴右栏边、右栏空白区滚轮可用；左栏源码区
      滚动行为符合 W2 结论（贴边或明确记录的降级）。
- [ ] **A3 译文排版**：切「对照」与「仅译文」；5 列表格按正文列宽铺满，6 列表格横向滚动
      且底部/右侧不被裁；标题上下间距、代码块、图片、引用与原文预览一致（截图对照）。
- [ ] **A4 平滑跳转**：长目录（≥ 60 条）点击远距离标题 → 约 320ms 平滑滚动到标题顶；
      中途滚轮可打断；`reduce_motion` 打开时同帧落位。
- [ ] **A5 目录跟随**：原文预览与译文视图滚动时，当前标题高亮随正文变化；长目录中
      当前项自动滚入面板视口；面板开关/左右切换后行为不变。
- [ ] **A6 分栏同步**：开启滚动同步后，滚编辑器右栏跟随、滚右栏编辑器跟随；无来回抖动；
      关闭开关后互不影响。
- [ ] **A7 窗口变化**：窗口宽度从 1400 → 900 → 全屏；目录在停靠/悬浮间切换时滚动位置
      与当前标题不跳变；正文列宽不溢出。
- [ ] **A8 回归**：`cargo test --workspace --locked`、fmt、clippy、check-size、check-secrets
      全绿；Phase-3 渲染能力（代码/公式/Mermaid/SVG/图片/脚注）无回归。
- [ ] **A9 实机目测【一票否决】**：滚动条、空白区滚轮、跳转与同步手感由所有者实机确认
      （P-022：harness 测不到真实渲染帧）。

## 7. 依赖与风险

- 依赖 cpui 的 `scroll_offset` / `scroll_metrics` / `set_scroll_offset` / `scroll_into_view`；
  无新依赖、无网络。
- 风险：滚动容器重构影响目录停靠坐标 → 先抽纯函数几何 + 单测；译文窗口化高度估计误差 →
  估计 + 实测回填 + 跳转终点校正；textarea 内部 padding 不可控 → API 试验与降级登记。
- UI 验收按 standards/10：L2 逐项走查，不以「能滚动」为完成。
