# Phase-24 · Q-204-G 高亮游走接入（下拉弹层与菜单面板）

- 何时读：做面板/菜单高亮平滑游走、或迁移 `motion::glide` 时。
- 状态：实现完成、待所有者实机验收（2026-12-27）。
- 范围：roadmap §3.1 Q-204 余项「自研下拉/三点/右键菜单面板高亮平滑游走」与「高亮接 `motion::glide`」的第一批接入点。

## 1 目标

把下拉弹层（`popup_list`）与菜单面板（`menu_system`，含三点/右键/下拉）的选中高亮从「逐行静态显示」改为「单一高亮块沿纵向走 cpui 临界阻尼弹簧」，与动效标准 §3「高亮/选中块平滑游动」行一致。

## 2 实现

- `ui/motion/mod.rs`：`glide` 去掉 `dead_code` 允许；新增 `snap_glide(ui, key, value)`（立即落位并清速度；目标消失/接管时用）。`theme.motion == 0` 时 `ui.spring` 直达目标。
- `richtext/popup_list.rs`：选中行背景从逐行自绘改为单一共享高亮块（`ui.row().absolute().left(0.0).top(y).w(inner_w).h(ROW_H).rounded(6.0).bg(tokens::nav_fill(&theme, 1.0))`），`y = motion::glide(ui, "selected-block", (selected - start) as f32 * ROW_H)`；无选中或选中行不在可视窗口时 `snap_glide(ui, "selected-block", 0.0)` 且不画块；`paint_row` 只保留非选中行的悬停底色。
- `ui/menu_row.rs`：行画布不再自绘高亮背景；`lit` 仅决定图标颜色。
- `ui/menu_panel.rs`：`PanelState.active` 记录本帧活动行（悬停优先、其次键盘焦点）；`MenuPanelWidget` 新增 `lit_y`（上一帧活动行局部纵坐标）与 `lit_key: (Id, usize)`（主菜单 `(key, 0)`、子菜单 `(key, 子菜单下标 + 1)`）；在行之前声明共享高亮块（`motion::glide(ui, ("menu-lit", lit_key), target)`）。
- `ui/menu_system.rs`、`ui/menu_system_controls.rs`：`OpenMenu` 新增 `lit_y` / `sub_lit_y` 跨帧保存；每帧按 `row.rect().y - (panel_resp.rect().y + PANEL_PAD)` 写回局部 y。菜单刚打开时以第一行为目标并在帧末 `snap_glide` 落位（不从旧位置滑入）；子菜单同理写回 `sub_lit_y`。

## 3 行为与边界

- 活动行目标由上一帧计算：高亮块比行内容晚一帧出现；此后键盘/悬停切换由弹簧连续追目标，不跳变。
- 禁用行不参与高亮；关闭淡出期间不再产生新目标。
- `reduce_motion` / `theme.motion == 0`：弹簧直达目标，无延迟感。
- 不新增响应层：菜单行的点击/键盘/aria/禁用逻辑不变；弹层列表的行响应不变。

## 4 自验（2026-12-27）

- `cargo check -p aimio-app --all-targets --locked --offline` 通过；`cargo fmt --all -- --check` 通过；`cargo clippy -p aimio-app --all-targets --locked --offline -- -D warnings` 0 警告。
- `cargo test -p aimio-app --lib ui::menu_system --locked --offline`：7 passed。
- `cargo test -p aimio-app --lib richtext::tests::m1c --locked --offline`：4 passed（含 `selection_toolbar_enter_and_exit_use_panel_motion`、`slash_menu_trigger_filter_cleanup_and_scroll`）。
- 前序相关单测（popup_list/m1b/phase20_m2）在本轮改动前已通过，本轮未改其行为。

## 5 未覆盖（后续批次）

- 分段/导航/标签/列表选中高亮，以及编辑器光标与选区手柄的 `motion::glide`（待逐点接入并测性能）。
- 侧滑面板组件（SideSheet）接 `motion::panel` + `slot`。
- 组件阶梯逐项评估（设置页原生控件 / 弹层按钮）。
- 静帧 `shot` 不适用（仅高亮绘制层，末帧外观与改前一致）；实机目测待所有者验收。
- 安装版未重建（沿用所有者暂不构建的要求）；0.1.0 未升。
