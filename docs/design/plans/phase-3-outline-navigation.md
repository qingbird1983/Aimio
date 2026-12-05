# Q-032 大纲导航：标题树、面板与滚动定位

- 状态：已实装（2026-12-05），真机验证通过
- 日期：2026-12-05
- 关联：[roadmap](../roadmap/00-roadmap.md) Q-032 · [phase-3-translation-polish.md](phase-3-translation-polish.md)
- 何时读：维护大纲面板、TextView 滚动定位前

## 1. 探针结论（已核实 gpui-base 0.12 源码）

`TextViewState::reveal_range(range, cx)` 就是所需的滚动定位能力：

- 只支持 Markdown 视图；`range` 是**当前 TextView 文本**的字节范围（不是原文，除非两者相同）。
- 请求异步生效（"latest reveal wins"），文本变化会丢弃——正合点击后滚动。
- 空范围 = 定位到该位置的行；越界返回 `InvalidRange`，应用侧忽略即可。
- 不是精确滚到顶部：视图按"把该范围显示出来"处理，足够大纲跳转。

因此不需要自己算像素偏移，也不动 `TextView` 的滚动实现。

## 2. 数据：标题树

`loommd-md` 新增 `outline(doc) -> Vec<Heading>`（`Heading { depth, text, range }`）：

- **递归**遍历全部块（标题可能在 blockquote / list 内），按文档顺序收集。
- `text` 从标题节点的文本叶子（Text / InlineCode / InlineMath）拼接，去掉 Markdown 标记；
  取不到文本时退回切片并去掉前导 `#`。
- `range` 是标题节点的原文范围，与译文单元的 `range` 对齐。

纯逻辑，单测覆盖：多级标题顺序、行内格式、容器内标题、空标题。

## 3. 译文视图的锚点

对照 / 仅译文时，右栏文本是 `render_view` 的拼接结果，原文偏移对它无效。

`loommd-translate` 新增 `render_view_anchored(...) -> (String, Vec<HeadingAnchor>)`：

- 逐单元渲染时，为每个 Heading 单元记录"原文范围 → 渲染文本范围"；
- `render_view` 改为调用它并丢弃锚点，现有行为与测试不变；
- 锚点的渲染范围只覆盖原文标题那一行（不含后面的译文引用块），跳转后标题贴顶最好读。

单测：预览路径（source 当文本）与对照路径各验一个标题的锚点落在渲染文本的标题位置。

## 4. 界面

- 顶栏布局组右侧加「大纲」图标按钮（`List` / `ListTree`），翻译组冻结逻辑同样作用：
  **源码布局下禁用**（编辑器滚动不在本期）。
- 点开是右侧浮层（`Popover`，`Anchor::BottomRight`）：240 宽、最大高 60% 视口、可滚动；
  一行一个标题，按 `depth` 缩进（每级 12），超长截断，悬停底色，点击后关闭浮层。
- 空态：文档没有标题时面板显示一行「本文档没有标题」。
- 语言跟随界面；字号 / 颜色走现有 token（`ink2` / `muted` / `hover`）。

## 5. 跳转

- 大纲项点击 → 用当前右栏状态定位：
  - 未开译文：目标文本 = `source`（预览视图），范围 = 大纲项 `range`；
  - 已开译文：`render_view_anchored` 现算一次，按原文范围找锚点，范围 = 锚点的渲染范围；
  - 源码布局：按钮禁用，不处理。
- `reveal_range` 的 `Result` 忽略（越界 / 文本已变时本来就不该跳）。
- 切换文档 / 原文改动后大纲随 `reparse_units` 重建；旧的点击自然失效（范围不再匹配）。

## 6. 验收

- 门禁：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`。
- 单测：`outline` 4 条、锚点 2 条。
- 真机：打开 `00-roadmap.md`（长文档），点大纲按钮 → 面板列出一级 / 二级标题且缩进正确；
  点「3. Backlog」→ 右栏滚到该节（截图）；切到译文视图再点一个标题，滚到对应原文段；
  源码布局下大纲按钮灰掉；短文档无标题时显示空态。

## 7. 不做

- 编辑器（源码布局）的滚动定位；大纲只在右栏生效。
- 当前章节高亮 / 阅读位置回写、折叠子树、搜索标题。
- 大纲项从译文标题生成（按原文标题导航，忠实于文档结构）。
