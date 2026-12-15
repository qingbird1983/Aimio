# P-025 滑杆不判 changed() 会把不在步进上的默认值吞掉

- 场景：Phase-6 W2 设置页行距滑杆（1.2–2.2，step 0.1），默认配置 1.625。设置页首帧后
  `app.config.reading_line_height` 变成 1.6 并显示 `1.6`（未拖动就改了配置并落盘）。
- 根因：滑杆只在用户操作帧改绑定值，但「按步进归一 `(value * 10).round() / 10`」的写回逻辑每帧都跑；
  默认 1.625 不在 0.1 网格上，首帧被无条件吸附成 1.6。
- 修复 / 预防：只在 `ui.slider(...).changed()` 时写 `app.config` 并 `save_config`；静止帧保持原值，
  拖动后的浮点吸附尾差再在写回时归一。测试断言静止后 `reading_line_height == 1.625` 且显示 `1.625`。
- 参考：`crates/aimio-app/src/settings/reading.rs`、`sliders_and_four_widths_update_config_and_persist`。
- 发生日期：2026-12-16。
