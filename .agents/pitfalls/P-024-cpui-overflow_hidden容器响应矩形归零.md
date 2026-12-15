# P-024 cpui 容器加 overflow_hidden 后 children_with_response 响应矩形高度为 0

- 场景：Phase-6 W1 重写代码卡，给圆角卡片容器加 `.overflow_hidden()`（想裁卡头圆角）+ `.children_with_response`
  记录 `last_rect` 做悬停命中；单测 `code_block` 悬停后 pill 不出现。调试打印显示
  `last_rect = Rect { x: 330, y: 173.25, w: 820, h: 0.0 }`，`hovered` 恒 false。
- 根因：该容器同时有 `children_with_response`（respond=true）与 `overflow_hidden()`（clip）时，
  容器外框响应矩形的高度量成 0（宽度与 y 正常）；纯展示子块不受影响。移除 `overflow_hidden()` 后
  同一结构响应矩形恢复为真实高度（128.0），hover 正常。
- 修复 / 预防：
  1. 代码卡不依赖容器 `overflow_hidden`：卡头行用 `.rounded_t(radius)` 自裁上圆角，内缘高光用
     `absolute` 子层叠画；`last_rect` 恢复有效。
  2. 需要裁切 + 命中时：改在子元素各自裁圆角/绘制，或命中判定改用手动区域计算。
- 参考：`crates/aimio-app/src/preview/code.rs`、`crates/aimio-app/tests/code_block.rs`。
- 发生日期：2026-12-16。
