# P-063 未指定对齐时图片 / 徽标流跟随文档默认对齐，禁止硬编码居中

## 现象

打开无 align 的文档（`F:\Warehouse\Github\gpui-kit\README.md` 第 9 行 Markdown 徽标行），所有徽标被统一居中；只有外层有 `<div align="center">` 的文档（如 ArcMD README）才应该居中。所有者 2026-12-25 反馈。

## 根因

- `typeset/layout_flow.rs` 段落图片流 `flow_align = block.align.unwrap_or(Align::Center)`、`layout_html_group` 的连续 HTML 图片组 `unwrap_or(Align::Center)`，以及 `layout.rs` / `source_box.rs` 的独占 `ImageBlock` 也是 `unwrap_or(Align::Center)`。
- 语义层 `semantic/html/align.rs::track_align` 在无显式 align 时给 `env.align = Align::Left`，但 typeset 层把 fallback 覆盖成 `Center`；ArcMD 因外层 `<div align="center">` 恰好正确，掩盖了无 align 文档的错误。

## 修复

- 五处 `unwrap_or(Align::Center)` 改为 `block.align.unwrap_or(env.align)`（段落图片流直接用已算出的 `align`）；`layout_image_block` 的 alt 题注也跟随 `align`（不硬编码居中）。
- 显式 `<div align="center">` / `<p align="center">` / `<center>` 仍由语义继承链给出 `Center`；闭合后不泄漏。
- 回归：`tests/phase22_align.rs` 3 条（gpui-kit 式无 align 文档：段落徽标行 / 独占徽标 / HTML 徽标行均左对齐；`<div align=center>` 仍居中；`<p align=center>` 居中且不泄漏到后续 Markdown）；`m3_image_pipeline::paragraph_mixed_images_share_single_wrapping_flow` 的居中断言改为左对齐。

## 预防

- 对齐唯一来源：`block.align`（显式 / 继承）→ `env.align`（文档或容器默认 `Left`）；typeset 层禁止把 `Align::Center` 写死为 fallback。
- 新增图片流 / 媒体排版时用无 align 与 `<div align=center>` 两种夹具各测一次。
