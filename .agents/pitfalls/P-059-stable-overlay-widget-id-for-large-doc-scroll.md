# P-059 覆盖层按钮 widget id 每帧变化会让大文档滚动帧耗翻倍

## 现象

1MB 编辑页降级基准（`wysiwyg_1m` heavy，`cargo xtask selfcheck --perf`）：
新增顶层块手柄覆盖层后，滚动 p95 从 ~34ms 升到 ~64ms（阈值 50ms）FAIL；稳态帧耗不变。
位置固定（不随块顶移动）后仍接近 ~45–61ms，说明与「位置变化」无关。

## 根因

- `richtext/block_handle.rs` 第一版把手柄按钮 key 写成 `ui.key(("richtext-block-handle", block), …)`，
  而 `block` 随滚动悬停块逐帧变化 → 按钮 widget id 每帧变。
- cpui 的帧内稳定性判定（`unsettled()`：hover/focus 变化等）据此要求第二趟 build；
  大文档 heavy 模式下每趟都要整篇重排/整树布局，于是滚动帧耗近乎翻倍。
- 坐标只影响浮层位置，不是触发源。

## 修复

- 同一时刻只有一只手柄按钮：外层 `ui.key(("richtext-block-handle-scope",))` 固定作用域 +
  内层 `ui.key(("richtext-block-handle",))` 固定按钮 id，块身份只放 `RichEditorState.block_handle`。
- 菜单系统只在菜单已打开或手柄被激活时调用 `menu_system::dropdown`（未打开时不进菜单系统）；
  tooltip 只在 hovered 时注册。
- 结果：1MB heavy 滚动 p95 回到 ~47ms（阈值 50ms），`wysiwyg_200k` 不受影响。

## 预防

- 任何每帧常驻的覆盖层/浮层按钮（块手柄、拖拽指示线、浮动工具等）的 `ui.key` 只用**固定**
  或低频稳定值；随滚动变化的状态（块 id、行号、可见索引）不要放进 widget key。
- 大文档性能回归要看 `wysiwyg_1m`（heavy）而不只是 200k/稳态：滚动帧最容易暴露帧内重建。
- 新增每帧 overlay 时先跑一次 `cargo run -q --release -p aimio-app --example perf -- tmp/samples/large.md`。
