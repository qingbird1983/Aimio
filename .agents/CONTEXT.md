# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-204 余项推进（Q-204-G 高亮游走接入实现完成、待所有者实机验收）** · 分支 `main`
- 下一轮首项：继续 Q-204 余项——分段/导航/tab/列表选中与编辑器光标·选区手柄接 `motion::glide`、SideSheet 接 `motion::panel`+`slot`、组件阶梯逐项评估（设置页原生控件/弹层按钮）；或按 roadmap §3.1 顺序取 Q-205/Q-206 等；开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；详见 `git log`。
- **Q-204-G 高亮游走接入实现完成、待所有者实机验收（2026-12-27）**：
  - `ui/motion/mod.rs`：`glide` 去 `dead_code` 允许；新增 `snap_glide(ui, key, value)`。
  - `richtext/popup_list.rs`：选中块改为单一共享 `glide` 高亮块（`y = glide(ui, "selected-block", (selected-start)*ROW_H)`，越界/无选中 `snap_glide(0.0)` 不画）；行内仅保留非选中悬停底色。
  - 菜单高亮：`ui/menu_row.rs` 不再自绘高亮背景；`ui/menu_panel.rs` 行前画共享块（`lit_y` + `lit_key: (Id, usize)`），`PanelState.active` 记活动行（悬停优先、其次焦点）；`ui/menu_system.rs` 与 `ui/menu_system_controls.rs` 的 `OpenMenu` 新增 `lit_y`/`sub_lit_y` 跨帧保存，按 `row.rect().y - (panel_resp.rect().y + PANEL_PAD)` 写回，刚打开 `snap_glide` 落位。
  - 自验：`cargo check -p aimio-app --all-targets` 通过；`cargo fmt --all -- --check` 通过；`cargo clippy -p aimio-app --all-targets --locked --offline -- -D warnings` 0 警告；`ui::menu_system` 7 passed、`richtext::tests::m1c` 4 passed。
  - 方案：[phase-24-q204-glide-highlight.md](../docs/design/plans/phase-24-q204-glide-highlight.md)；动效标准 §3/§6、roadmap §1/§3.1、CHANGELOG 已同步。
- **Q-204-F（列表时间列截断全文 + aria 标签守卫）**：实现完成已提交（e10334d），待所有者实机验收；方案 [phase-24-q204-aria-time-tooltips.md](../docs/design/plans/phase-24-q204-aria-time-tooltips.md)。
- **已验收封存（历史）**：Q-204-D（安装版未重建）、Q-204-C、Q-204-B、Q-204-A、Q-201-B、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。
- 安装版：未重建（沿用所有者暂不构建的要求）；`dist\aimio-md-0.1.0-setup.exe` 仍为 Q-204-B 验收版 8,360,736 B。

## 本轮门禁（2026-12-27，Q-204-G 增量）

- `cargo check -p aimio-app --all-targets --locked --offline` 通过；`cargo fmt --all -- --check` 通过。
- `cargo clippy -p aimio-app --all-targets --locked --offline -- -D warnings` 0 警告（单 crate；全工作区门禁待收尾统一跑）。
- `cargo test -p aimio-app --lib ui::menu_system --locked --offline`：7 passed；`--lib richtext::tests::m1c`：4 passed。
- 前序相关单测（popup_list/m1b/phase20_m2）在本轮改动前通过；动效守卫白名单未变（仍只 `ui/motion/mod.rs`）。
- 静帧 `shot` 不适用（仅高亮绘制层，末帧外观与改前一致）；实机目测待所有者验收。

## 下一步（下一轮）

1. Q-204-G 待所有者实机验收（下拉弹层选中块、菜单面板活动行高亮游走）：验收后封存进 roadmap §1 已完成表并更新 CONTEXT。
2. Q-204-F 待所有者实机验收（列表时间列 tooltip）。
3. 继续 Q-204 余项：
   - 分段/导航/tab/列表选中高亮、编辑器光标与选区手柄接 `motion::glide`（测 `reduce_motion` 与性能）；
   - SideSheet 组件按组件标准 §5 规格接 `motion::panel`+`slot`；
   - 组件阶梯逐项评估（设置页原生开关/分段/下拉/滑块/复选/按钮、弹层按钮）。
4. 安装版重建待所有者通知。

## 风险 / 待留意

- 菜单面板高亮目标由上一帧计算：活动行出现有一帧延迟（已记入方案 §3）；若所有者不接受可改为同帧预判。
- 菜单 `lit_y`/`sub_lit_y` 存于 `OpenMenu`，关闭后随状态丢弃；重开同菜单 `just_opened` 时 `snap_glide` 落位。
- `focusable_controls_have_aria_labels` 为语句级检查 + 3 文件白名单；新增 `.focusable()` 需确认同句/后续语句有 `.aria_label(...)`。
- 全量并行偶发失败见 roadmap §3.1；`check-size` 既有 `briefs/` 与 `tmp/` 提醒仍有效。
