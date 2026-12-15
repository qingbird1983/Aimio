# Phase 4 / W1-W2：阅读滚动外壳与页面几何

- 状态：定稿（2026-12-15）
- 日期：2026-12-15
- 关联：[phase-4 合同](../../plans/phase-4-reading-layout-scroll.md) ·
  [research/14](../../research/14-reading-layout-scroll-i18n-theme.md) ·
  cpui 官方 `layout.md` §2/§6/§9（路径见 `local/paths.md`）

## 背景

预览、分栏右栏、译文视图都把 `ui.scroll()` 放进「居中 + 限宽」的容器里。cpui 的滚动条
沿滚动容器矩形绘制，滚动容器的命中区也只覆盖自身，因此出现：

- 滚动条贴在正文列边缘，不贴页面/栏边；
- 正文两侧空白区指针不在滚动容器内，滚轮不生效；
- 分栏右栏、译文视图同构复现；
- 目录停靠宽度、页边距、状态栏坐标都与这层嵌套耦合。

官方页面结构是「内容区滚动容器占满，内容在滚动容器内部排版」（`layout.md` §9）。
本设计把阅读区改成这一结构，并抽出几何纯函数，避免目录/页边距/列宽三处各算一遍。

## 目标

- 预览单栏、分栏右栏、译文视图的滚动容器铺满各自 pane；滚动条贴 pane 边，空白区滚轮可用。
- 正文列宽/页边距/目录停靠判断来自一个纯函数，可单测。
- 源码页先验证 cpui textarea 能否「铺满 pane + 文字内缩 + 滚动条贴边」，结论写入报告。
- 不改目录视觉、状态栏视觉、正文排版规格。

## 方案

### D1 阅读几何纯函数

新增 `workspace/reading_geometry.rs`（或并入 `preview/body_width.rs`，按体量决定）：

```rust
pub(crate) struct ReadingGeometry {
    /// 阅读 pane 的可用宽（已扣侧栏；分栏时是右栏宽）。
    pub(crate) pane: f32,
    /// 正文列宽（内容实际宽度）。
    pub(crate) column: f32,
    /// 左右最小页边。
    pub(crate) margin: f32,
}

pub(crate) fn geometry(pane: f32, width: BodyWidth, capped: bool) -> ReadingGeometry {
    let margin = TYPOGRAPHY.page.margin_x;
    let available = (pane - margin * 2.).max(1.);
    let column = match (capped, body_width::column_width(width)) {
        (true, Some(cap)) => cap.min(available),
        // 分栏与全宽档：不设列宽上限，只保留最小页边。
        _ => available,
    };
    ReadingGeometry { pane, column, margin }
}
```

- 单栏标准/较宽：`column = min(820/1040, pane - 2×24)`；全宽：`column = pane - 48`。
- 分栏：`column = pane - 48`（现有行为：右栏不套列宽上限，只留页边）。
- `pane` 由调用方用 `ui.available_width()` 取（分栏时即右栏宽），不拿窗口宽硬算。
- 目录停靠判断改为 `((pane - column) / 2).max(PAGE_PAD) >= PANEL_WIDTH + PANEL_GAP`，
  与 `outline::docked` 现有公式等价，但输入改为 geometry，避免重复扣侧栏。

### D2 滚动外壳（预览 / 分栏右栏）

`reading()` 改为：

```text
column(w_fill, h_fill)                 ← 阅读 pane
├─ scroll(w_fill, h_fill)              ← 滚动容器贴 pane 边
│  └─ column(w_fill, items_center)
│     └─ column(w(column), pt(page.top), pb(page.bottom))
│        └─ 正文块
└─ status_bar（常驻，占底部）
```

关键点：

- `ui.scroll()` 的宽高由 pane 决定，**不再**被列宽容器包住；滚动条由 cpui 画在 scroll
  容器右缘，即 pane 边。
- 指针在左右空白区仍位于 scroll 容器矩形内，滚轮命中（cpui 的 wheel 作用于指针下的
  滚动区）。
- 列宽容器只在 scroll 内容内部，负责居中和正文宽度；页边距由 `pane - column` 自然形成。
- `pt(page.top) / pb(page.bottom)` 留在内容 column 上；状态栏仍在 scroll 之外，保证目录
  底边与正文视口底对齐的现有口径。
- 目录绝对层坐标不变：单栏 `left_offset = 0`；分栏 `left_offset = pane - split_pane`。
- 滚动位置继续写 `app.preview_scroll`；切布局时用它恢复。译文视图另用
  `app.translation_scroll`（见 02 号设计稿），避免原文/译文互相污染。

### D3 目录停靠与页边

- 停靠条件用 D1 的 geometry；停靠时目录位于页边空白，不占正文列宽。
- 悬浮（分栏/全宽/页边不足）行为不变。
- 目录关闭时的触发按钮坐标仍按 `left_offset + PANEL_INSET` 计算，不改视觉。

### D4 源码页（W2 试验）

现状：父容器 `.px(24).pt(5).pb(12)`，textarea `.w_fill().h_fill().unframed()`；
cpui `unframed` 会把内部 padding 置 0，滚动条随 textarea 矩形内缩。

实现前做一次最小 API 试验，按顺序判断：

1. `TextInput` 是否支持设置内部 padding / inset（例如容器样式 `.p()` / `.padding()`），
   且不影响滚动条位置；支持则：父容器去 padding，textarea 铺满，内部 padding 保持 24/5/12。
2. 不支持但支持「非 unframed 的默认内 pad」（约 10px）：视觉与阅读页不一致，**不采纳**，
   记录为不可行。
3. 都不支持：保留现有 24px 内缩，滚动条仍内缩；登记 backlog「源码页滚动条贴边（需自绘
   编辑器或 cpui 支持内部 padding）」，并在 report 与 CONTEXT 注明降级。不要用外层 scroll
   包 textarea（textarea 自己会吞滚轮，外层不可靠）。

试验结果与选择写入 `report.md`；本设计不预设结论。

## 数据与接口

- `ReadingGeometry { pane, column, margin }`：纯函数，单测覆盖标准/较宽/全宽、窄窗、
  分栏、pane 小于 2×margin 的钳制。
- `App` 新增 `translation_scroll: f32`（仅译文视图；原文继续 `preview_scroll`）。
- `workspace::reading_body` 返回/写入当前 scroll response 与 offset，供 01 号设计的
  跳转、目录跟随、同步使用；不再在内部重算几何。

## 验收

- A1/A2/A7：滚动条位置、空白区滚轮、窗口宽度变化（见 phase 合同）。
- 单测：`geometry` 各档与窄窗钳制；目录停靠条件与旧公式等价（用旧公式作对照）。
- 离屏：`cpui-test` 在 800×600 下 `scroll_at` 正文左/右空白点，断言 `scroll_offset` 变化。
- 截图：同一文档单栏/分栏，滚动条相对 pane 右缘 ≤ 2px。

## 风险

| 风险 | 缓解 |
|---|---|
| `ui.available_width()` 在分栏/嵌套中取值与预期不同 | 先打印/截图核对；geometry 用显式 pane 参数，不依赖多次 available 调用 |
| 状态栏与 scroll 的 h_fill 分配 | scroll 先声明、状态栏后声明；按 cpui 的剩余空间规则核对 |
| 目录停靠切换时列宽重算导致滚动位置跳变 | 切换窗口宽度时保持 offset；A7 覆盖 |
| 源码页 API 试验失败 | 降级并登记 backlog，不阻塞 W1/W3-W5 |

## 待决问题

- 无（所有者已确认按推荐方案；源码页以试验结论为准）。
