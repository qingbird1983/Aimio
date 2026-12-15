# P-015 cpui 画布文字坐标是左上角，且画布不裁剪自身矩形

- 现象（Phase-3 W2，2026-12-15）：公式自绘时若把基线 y 直接传给 `Painter::text`，文字整体
  上移/下移一个 ascent；另外担心行内高公式（分式/矩阵）超出 26px 行盒会被 canvas 裁切。
- 根因：
  - `cpui::Painter::text(font, at, text, color)` 的 `at` 是文本**左上角**，不是基线；
    需用 `FontSystem::metrics(font).ascent` 换算：`top = baseline - ascent`。
  - Canvas 节点默认 `style.clip = false`，绘制命令只受祖先 clip（scroll/list 等）限制，
    不被自身 `rect` 裁剪；所以行内公式 canvas 可声明正文行高（26）并允许高公式溢出绘制。
- 修复 / 预防：统一在 `preview/math/paint.rs::draw` 里做基线→左上角换算（持有 `FontSystem`
  clone）；行内 `preview/math/inline.rs` 把 canvas 高度固定为 `lines * line_height`。
  新增自绘环节照此处理；回归测试：`preview/math/inline.rs` 单测与 `tests/math_block.rs`。
- 复发记录：无。
