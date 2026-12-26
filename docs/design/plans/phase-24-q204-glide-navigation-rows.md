# Phase-24 · Q-204-H 高亮游走接入（设置导航与快速打开）

- 何时读：做导航/列表选中高亮平滑游走、或继续迁移 `motion::glide` 时。
- 状态：实现完成、待所有者实机验收（2026-12-27）。
- 范围：roadmap §3.1 Q-204 余项「高亮接 `motion::glide`」的第二批接入点（设置页左导航 + 快速打开弹层选中行）。

## 1 目标

把设置页左导航的选中高亮与快速打开（Ctrl+P）弹层的选中行底色从「逐行/逐项静态显示」改为「单一高亮块沿纵向走 `motion::glide`」，沿用 Q-204-G 的共享块模式。

## 2 实现

- `ui/components.rs`：`nav_row` 末尾迁出共享高亮块（`shared: bool` 参数区分「由父列画共享块」与「行内自绘」），行内只保留未选中悬停底色 `nav_fill(0.5)`。
- `settings/mod.rs`：`nav_column` 在 8 个 nav 行之前声明共享块，`y = motion::glide(ui, "settings-nav-highlight", selected_index * theme.row_height + 1.0)`，`h = row_height - 2`、`w = available_width`、圆角 `radius_sm`、底色 `nav_fill(1.0)`；`back_entry` 与 `sidebar/mod.rs:258` 调用 `nav_row` 时传 `shared=false`（仍行内自绘）。
- `shell/quick_open.rs`：弹层有结果时在行循环前声明共享块 `y = motion::glide(ui, "quick-open-highlight", header_h + selected * RESULT_ROW_HEIGHT + 1.0)`，`left 6`、`w = available_width - 12`、`h = RESULT_ROW_HEIGHT - 2`、圆角 `theme.radius_sm`、底色 `row_fills(&theme).1`（选中色）；无结果态 `snap_glide(ui, "quick-open-highlight", 0.0)`；`paint_hit_row` 只对 `hovered && !selected` 画悬停底色。
- 官方分段/tab 控件（`cpui` `tabs::slide`）已自带滑条，不重复接入。

## 3 行为与边界

- 首次出现时 `ui.spring` 的第一个值即目标（不滑入）；行间切换时沿弹簧连续追目标，`theme.motion == 0` / `reduce_motion` 时直达目标。
- 设置导航共享块不裁剪（`settings/mod.rs` 的 `nav_column` 内容区外无溢出）；快速打开块宽度与行一致、不留边。
- 不新增响应层：导航行与弹层行的点击/键盘/aria 逻辑不变。

## 4 自验（2026-12-27）

- `cargo fmt --all -- --check` 通过；`cargo clippy -p aimio-app --all-targets --locked --offline -- -D warnings`（见 §5 收尾门禁记录）。
- `cargo test -p aimio-app --test sidebar_standard --locked --offline`：3 passed（新增 `settings_nav_highlight_glides_between_rows`：`Setup::motion(true)` 下 60ms 中间帧旧行仍有块、新行尚无块，900ms 后块在新行、旧行清空）。
- `cargo test -p aimio-app --test phase17_home_quick_open --locked --offline`：11 passed；`cargo test -p aimio-app --lib settings --locked --offline`：23 passed；`cargo test -p aimio-app --test structure_guard --locked --offline`：15 passed。

## 5 未覆盖（后续批次）

- 分段/tab/列表选中高亮与编辑器光标、选区手柄的 `motion::glide`（待逐点接入并测性能）。
- 侧滑面板组件（SideSheet）接 `motion::panel` + `slot`。
- 组件阶梯逐项评估（设置页原生控件 / 弹层按钮）。
- 静帧 `shot` 不适用（仅高亮绘制层，末帧外观与改前一致）；实机目测待所有者验收。
- 安装版未重建（沿用所有者暂不构建的要求）；0.1.0 未升。
