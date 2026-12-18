# P-048-Harness 单测需手动装 keymap 且 message 会被 toast 消费

## 现象

2026-12-19 Phase-10 W2 Harness 单测（`richtext::tests`）两处假失败：

1. `harness.shortcut(Shortcut::command('1'))` / `command('t')` 不触发全局动作（布局不切、翻译不拦），
   但测试看似"no-op 通过"；实际是 `Harness::with` 不装 `Options::keymap`，键位表为空。
2. 动作里 `app.message = Some(...)` 设置后，测试在 `harness.click/settle` 后断言
   `app.message == Some(...)` 恒为 `None`。

## 根因

- 应用真实入口在 `boot::run` 给 `cpui::Options` 装 `shortcuts::keymap(&config.shortcuts)`；
  `Harness::with` 只构造 Context + App，不读应用入口。集成测试 `tests/common/mod.rs` 已手动
  `harness.ctx.set_keymap(aimio_app::default_keymap())`；crate 内单测直接 `Harness::with(crate::boot::offscreen(..))`
  时没装。
- `shell::notice::render` 每帧 `app.message.take()` 交给 `ui.toast(...)`，渲染后字段已被清空
  （toast 才是呈现载体）。

## 修复

- 单测 helper 创建 Harness 后加 `harness.ctx.set_keymap(crate::default_keymap())`。
- 行为断言看状态/输出（锁态、`translation_on`、`dirty`、editor 文本、clipboard），提示类只核对
  动作被拦（toast 文案由 `t!` 渲染，不读 `app.message`）。

## 预防

- 写新的 Harness 单测（非 `tests/` 集成）要快捷键时，先装 keymap；否则快捷键测试可能是假阴性/假阳性。
- 不要断言 `app.message`；要测提示则查 toast/accessibility 或仅测状态。
