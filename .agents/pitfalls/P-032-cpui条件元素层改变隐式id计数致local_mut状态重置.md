# P-032 cpui 条件元素层改变父级隐式 ID 计数，致后续 `local_mut` 状态重置

- 现象：Q-146 把 `render_over` 调用放宽到非设置页后，`tests/sidebar_tree` 失败——侧栏折叠状态
  （`ui.local_mut(FOLD_KEY, ...)` 的 Presence）在帧间被重置。
- 根因：cpui 隐式元素 ID 依赖父元素下子元素声明计数；在 `title_bar::root` 里条件新增/省略
  调用层，会改变后续兄弟分支的 ID 序列，使 `local_mut` key 解析到不同元素槽位。
- 修复：`shell/title_bar.rs` 用**始终存在**的固定定位容器包裹 `render_over` 调用，条件判断移入
  容器内部（跳过绘制而非跳过声明）；见 `title_bar::root`。
- 预防：调整根布局中条件元素（尤其涉及 `local_mut` / 持久化 UI 状态）时保持元素声明结构稳定；
  触及时跑 `cargo test -p aimio-app --test sidebar_tree` 与其他窗口级测试。
- 记录日期：2026-12-17。
