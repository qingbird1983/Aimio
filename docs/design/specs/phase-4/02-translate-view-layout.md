# Phase 4 / W3：译文视图接入整篇排版

- 状态：定稿（2026-12-15）
- 日期：2026-12-15
- 关联：[phase-4 合同](../../plans/phase-4-reading-layout-scroll.md) ·
  [00-scroll-layout](00-scroll-layout.md) · [01-jump-outline-sync](01-jump-outline-sync.md) ·
  [research/14](../../research/14-reading-layout-scroll-i18n-theme.md) §2.6

## 背景

译文视图（对照 / 仅译文）目前用 `ui.list`，一行一个块，每行调用
`md_view::render_markdown()`；原文预览用 `render_document()` + `BlockWindow`。两套排版
逻辑导致：

- 标题的 top/bottom、首块 H1 标题规格、相邻块间距合并不一致；
- `ui.list` 的行是 `row`，表格（超过 5 列时内部有横向 `ui.scroll().flex_row()`）嵌在
  row 行内，宽度与高度测量容易失真，表现为表格被裁、单元格错位；
- 译文没有页首/页尾留白规则，块间距与原文对不上；
- 目录跟随、跳转、分栏同步都只有原文的 offset 模型，译文用 list top_row，两套接口。

本设计把译文视图改成与预览同一套「块窗口化 + 阅读滚动容器」模型。

## 目标

- 译文与原文共用：阅读列宽、页边距、块间距规则、首标题规格、表格/图片/代码宽度上下文。
- 译文滚动容器贴 pane 边（与 W1 一致）；表格 5 列铺满、6 列横向滚动且不裁切。
- 目录跟随、平滑跳转、分栏同步在译文视图可用（复用 01 号设计）。
- 保留窗口化：只解析/渲染可见行；流式回填只改当前行。

不覆盖：翻译内容本身、provider、缓存、块切分；列表虚拟化的行 key/focus 语义（译文块没有
交互行，不需要 list key）。

## 方案

### D1 行模型

保留现有数据：

- `translation_rows: Vec<String>`：每行的 Markdown（对照 = 原文 + 引用译文；仅译文 = 译文）；
- `row_docs: Vec<Option<Document>>`：按需解析缓存。

新增：

```rust
pub(crate) struct RowWindow {
    heights: Vec<f32>,          // 实测行高；0 = 未测
    range: Option<(usize, usize)>, // 上一帧声明的行区间（响应矩形滞后一帧）
}
```

`RowWindow::plan(count, offset, view_h, estimate: impl Fn(usize) -> f32) -> Plan`，
复用 `md_window::Plan`（`start/end/tops/total`）；`measure(index, h)`、`same_range`、
`set_range`、`retain(count)` 与 `BlockWindow` 同口径。窗口化逻辑不复制两份：把
`md_window` 的区间计算抽成对「高度表 + 估计函数」的纯函数，`BlockWindow` 与
`RowWindow` 都调用它。

行高估计（未测行）：

```text
estimate(markdown) = (chars / 60).ceil().max(1) * 26 + 24
```

- 对照行通常比仅译文长，字符数估高天然覆盖；
- 上限 640，下限 48；进入窗口后回填实测；
- 表格行按首个 `|` 行的列数给一个更大的下限（例如 5 列 160、>5 列 220），减少首次跳转误差。

### D2 渲染结构

```text
scroll(w_fill, h_fill)                     ← 与预览同一外壳（W1）
└─ column(w_fill, items_center)
   └─ column(w(column), pt(page.top), pb(page.bottom))
      └─ column(w_fill)
         ├─ spacer(h = tops[start])         ← 上方未渲染行
         ├─ for row in start..end:
         │    column(w_fill).pt(gap)
         │      └─ render_row(row)          ← 行内块渲染 + 行间距
         └─ spacer(h = total - tops[end])   ← 下方未渲染行
```

- `gap` 由窗口循环计算：`gap = max(previous_after, row_before)`，与
  `render_document` 的 `block_spacing` 合并规则一致；行内最后一块的 after 传给下一行。
- 行 0 的首块若是 H1，使用 `title_h1` 规格（与预览 `is_first_title` 同口径）。
- 行渲染复用 `render_markdown` 的块分发；把 `render_document` 的 `block_spacing` /
  `is_first_title` 改为 `pub(crate)` 供两处共用，禁止再写第二套间距常量。
- 正文列宽由 W1 的 `ReadingGeometry` 提供；行内所有块（表格、图片、代码、公式、Mermaid）
  拿到的 `available_width()` 就是正文列宽，表格横向滚动容器在 column 中正常测量。

### D3 滚动、目录、跳转、同步

- 滚动 offset 写 `app.translation_scroll`；切回原文用 `preview_scroll`，互不污染。
- 当前可见行 → 顶层块：译文行与顶层块一一对应，`plan.start` 即当前块（或取
  `visible_blocks.start`），交给 01 号设计的 `sync_active_block`。
- 点击目录：目标 block = `outline_blocks[index]`（顶层块索引）→ 译文行索引 = block
  （1:1；若未来对照行拆成多块，用 `block_ranges.partition_point` 映射）。
  `target = RowWindow.tops[row]`，进入 01 的 `ScrollJump`。
- 分栏同步：译文滚动容器与编辑器 response 都提供 `scroll_metrics`，走 01 的 `sync_step`。
- 窗口化翻译续译：`render` 末尾用 `plan.start..plan.end`（或可见行范围）写
  `app.visible_blocks`，现有 `window_targets` / `poll_scroll_window` 不改。

### D4 流式回填

- 现有 `translation_rows` 更新路径（`render_blocks_for_key` 落点）在改行时把
  `row_docs[index] = None`，下一帧窗口化渲染时重新解析。
- 行高实测值保留；内容变长后下一次渲染回填新高度，滚动位置不强制跳变。
- 若当前行在视口内，流式更新只重绘该行；不在视口内则无需解析（离开窗口后 `row_docs`
  可继续缓存，按现有 LRU 策略）。

## 数据与接口

```rust
// app.rs
pub(crate) translation_window: RowWindow,
pub(crate) translation_scroll: f32,

// md_window.rs（抽公共窗口计算）
pub(crate) struct Plan { start: usize, end: usize, tops: Vec<f32>, total: f32 }
pub(crate) fn plan_rows(
    heights: &[f32],
    count: usize,
    offset: f32,
    view_h: f32,
    estimate: impl Fn(usize) -> f32,
) -> Plan;

// md_view.rs
pub(crate) fn render_markdown(
    ui, base, doc, colors, code,
    first_block_title_h1: bool,
) -> RowSpacing; // before/after 供调用方合并行间距
```

`RowWindow` 与 `BlockWindow` 都只是高度表 + range；窗口计算只有一份。

## 验收

- A3：对照 / 仅译文下，5 列表格铺满正文列宽；6 列表格底部与右侧完整可见、可横向滚动；
  标题上下间距、代码块、图片、引用与原文预览截图一致。
- 长目录：译文视图点击标题平滑跳转；滚动时目录高亮跟随（A5）。
- 分栏：译文右栏与编辑器同步（A6）。
- 单元：`plan_rows` 窗口区间/占位/回填；行间距合并与 `render_document` 同结果。
- 离屏截图：同一文档的原文预览 vs 译文视图，逐块对照；至少覆盖表格、代码、图片、标题。

## 风险

| 风险 | 缓解 |
|---|---|
| 行高估计误差导致跳转落点偏差 | 估计 + 实测回填；跳转结束按实测 rect 校正（01） |
| 译文行内块间距与预览仍有细微差异 | 共用 `block_spacing`；截图逐块对照；A3 一票否决 |
| 流式更新导致当前行高度变化、滚动跳动 | 接受轻微变化；不主动改 offset；必要时登记行锚定 backlog |
| 译文行与顶层块未来不再 1:1 | 跳转/目录统一用 `block_ranges` 映射，不写死行索引 |
| 移除 `ui.list` 影响窗口化翻译可见块 | 用 plan.start/end 写 `visible_blocks`；保留现有单测 |
