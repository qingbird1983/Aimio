# P-031 离屏 Harness 不会自动装全局快捷键表

## 现象

用 `Harness::with(Setup::new(), aimio_app::offscreen(...))` 写应用级快捷键测试（如 Ctrl+] 收起侧栏、
Ctrl+O 打开文件）时，`harness.shortcut(...)` 按下去没有任何效果。

## 原因

真实窗口经 `boot::run` 的 `Options::keymap(keymap(&config.shortcuts))` 把键位表装进 cpui `Context`；
离屏路径直接构造 `App`，从未设置 `Context` 的 keymap，`ui.action(Action::*)` 永远为 false。

## 修复/做法

- `tests/common::open` 已统一调用 `harness.ctx.set_keymap(aimio_app::default_keymap())`，新测试优先走工具箱。
- 手工用 `Harness::with` 时同样补这一行；需要自定义覆盖键位时再按配置构造。
- 编辑器内建快捷键（Ctrl+A/C 等 textarea 行为）不依赖应用 keymap，不受此限。

## 预防

新增应用级快捷键测试先确认是否走 `common::open`；症状为「快捷键无动作、菜单点击正常」即查 keymap。
