# P-028 cpui 容器 disabled 不拦选区与画布命中；新渲染固定 px 必须走 Typography

- 现象：宫格卡片缩略用 `.disabled(true)` 包裹正文元素树后，点击缩略里的链接区域仍不打开卡片
  （卡面只 hover 不动）；`RichText::show` 在 disabled 作用域仍把 `.selectable()` 的段落推入
  `ctx.widgets`，`ui.canvas` 也总是注册 widget（disabled 只让 response 为 false，命中仍被抢），
  点击落到缩略控件而不是下层卡片命中层。
- 处置：缩略静态模式带 `ReadingStyle.still`：所有 `.selectable().clicked_key()` 调用加
  `!colors.still` 短路（元素仍被 Drop 放置）；所有会画的 canvas（任务框、行内/块公式、表格
  公式单元格、Mermaid、SVG）在 still 时 `.pointer_events_none()`；代码/表格 hover 控件用
  still 隐藏；GIF 停首帧；远程图在 still 未命中缓存时直接占位不起线程。验证用 harness
  点击缩略内 SVG/链接区域必须打开文档（测试在 `gallery/thumbnail.rs` tests）。
- 同类坑（Phase-7 新块）：渲染函数直接写的 `.gap(4)`/圆角/内边距不会随 `Typography` 缩放，
  缩略会粗；新增块一律按 `z = colors.typo.body.size / 16.` 或 `Typography` 字段取值。
- 参考：`crates/aimio-app/src/gallery/thumbnail.rs`、`preview/typography.rs`（`scaled` / `still`）、
  `preview/md_list.rs`、`preview/math/inline.rs`、`preview/md_image/mod.rs`。
- 记录日期：2026-12-16。
