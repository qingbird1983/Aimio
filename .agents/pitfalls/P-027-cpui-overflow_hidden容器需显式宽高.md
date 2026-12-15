# P-027 cpui overflow_hidden 容器需显式宽高，否则位图被整张裁掉

- 场景：Phase-6 W3 GIF 动画像素测试发现 `![动图](anim.gif)` 在预览里只有空白（Role::Image 存在但
  snapshot 全是背景色）；裸 `ui.image` 正常。
- 根因：图片外层 `.column().rounded(8.).overflow_hidden().shadow(...)` 没有显式 `.w()/.h()`；
  overflow_hidden 的裁切矩形为空，子位图整张被裁掉（svg/canvas 不受影响）。给容器加显式宽高
  （`display` 尺寸）后位图与圆角裁切均正常。
- 修复 / 预防：需要圆角裁切位图时给裁切容器显式 `.w(w).h(h)`；像素测试同时覆盖「位图真的画出来了」，
  仅断言 Role::Image/rect 存在会漏掉这类空白。
- 参考：`crates/aimio-app/src/preview/md_image/mod.rs` (`draw_bitmap`)、`md_image/gif.rs` 测试。
- 发生日期：2026-12-16。
