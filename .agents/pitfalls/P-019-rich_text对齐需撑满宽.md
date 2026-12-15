# P-019 cpui rich_text 的 text_align 需配合 w_fill 才生效

- 场景：Phase-3 W4 HTML align 传播（`<div align="center">…</div>` / `text-align: right`）实现
  后，`html/build.rs` 单测断言 `Block::Rich` 的 align 正确，但布局测试发现居中/右对齐文字的
  墨迹位置与左对齐一致。
- 根因：cpui `RichText` 的宽度默认按文字内容收缩（widget 自身宽 = 文本宽），
  `.text_align(Align::Center|End)` 只在自己矩形内对齐；不撑满父容器宽度时看不出居中/右对齐。
- 修复 / 预防：
  1. `html::render_rich` / `html::render_heading` 对 rich_text 统一加 `.w_fill()` 再
     `.text_align(...)`；左对齐行为不变（整行宽左对齐与收缩宽左对齐视觉一致）。
  2. 布局测试不只看对齐字段：用暗色墨迹的水平范围断言居中/右对齐相对左对齐的位移
     （`tests/w4_content.rs::html_align_headings_details_and_image_width_bounds_render`）。
- 参考：`crates/aimio-app/src/preview/html/mod.rs`、
  `crates/aimio-app/tests/w4_content.rs`。
- 发生日期：2026-12-15。
