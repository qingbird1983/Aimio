# P-060 拖拽手势只能用按下事件帧开始，不能用持续 pressed() 状态

## 现象

块手柄拖拽中按 Esc/右键取消后，按住不放（鼠标左键仍 down）时拖拽状态立刻再次出现：
`block_handle.drag` 清空后下一帧又变 `Some`，Esc 取消失效，测试断言 `drag.is_none()` 失败。

## 根因

- `Response::pressed()` 在按住期间**持续为真**（`ctx.active == Some(id)` 直到释放），不是按下事件帧。
- 首版用 `handle.pressed()` 作为「开始拖拽候选」条件：取消后清 `drag`，但左键还按着、手柄按钮
  仍是 active，下一帧 `handle.pressed()` 仍为 true → 重新进入候选并继续拖动。
- 另外 `ctx.press_started` 属内部字段且在后续 pass 被 `reset_pass()` 清空，不能直接依赖。

## 修复

- 开始条件改为事件帧：`ui.input().pressed && handle.pressed()`（`Input::pressed` 只在按下那一帧为真；
  指针仍在手柄上时 `handle.pressed()` 为真）。
- 取消分支清 `drag` + `refocus`；此后按住不放的帧 `input.pressed` 为 false，不会重新开始。

## 预防

- 手势状态机用「事件帧」开始（`input.pressed` / `released` / `secondary`），持续状态（`down` /
  `pressed()` / `active`）只用于推进或结束已有手势。
- 回归测试必须覆盖「按住 → 拖起来 → Esc/右键取消 → 仍按住不放若干帧 → 状态保持取消」；
  只测取消当帧抓不到重启。
