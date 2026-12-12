# P-033 GPUI canvas 不消费 `.opacity()`，快照过场需外层 div 承担透明度

## 现象

（2026-12-12，Q-078 宫格缩放过场）快照层进场时计算出的透明度从 0.9 一路降到 0.05，
日志确认每帧数值在变，但画面上旧画面始终满不透明，直到 36% 时间点整层被移除才突然消失，
没有淡出过程。

## 根因

- GPUI 的 `.opacity()` 是 `div` 绘制时的样式：`div.rs` 在 paint 前调用
  `window.with_element_opacity(style.opacity, …)` 包裹子元素。
- `canvas` 是自绘元素，它的 paint 闭包直接执行，**自身不读 style 的 opacity**；
  `window.paint_image` 取的是 `window.element_opacity()`，只有被外层 opacity 上下文包住才生效。
- 因此给 canvas 元素本身加 `.opacity(x)` 是无效的，必须在它外面套一层普通 `div`。

## 修复

快照层结构：外层 `div().absolute().inset_0().opacity(opacity)` 包住 `canvas(...).size_full()`。
若以后改用 `window.paint_*` 自绘任何需要淡入淡出的层，同样记这个结构。

## 顺带记下的两条 GPUI 快照事实

- `window.render_to_image()` 返回整窗 RGBA（物理像素），主区裁剪要 `area × scale_factor`；
  `RenderImage` 要 **BGRA**，回读后需逐像素 `swap(0, 2)`。
- `window.paint_image(bounds, image_bounds, …)`：`image_bounds` 是图像的目标矩形，
  `bounds` 是元素裁剪区；二者不同时按 `bounds ∩ image_bounds` 取源图子区域。
  做"围绕锚点缩放"只需算 `image_bounds`（`p' = anchor + (p - anchor) * scale`），
  `bounds` 恒为主区。

## 教训

- 自绘元素的视觉属性（透明度、圆角裁剪）先查它是否真的消费该样式，不要凭"应该会继承"。
- 动画调参验证时，把时长临时放大（如 1.2s）再截帧，比在 260ms 里碰运气更可靠；
  验完恢复常量，不把调试值留进交付。
