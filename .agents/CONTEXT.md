# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-204 余项推进（Q-204-H 设置导航与快速打开高亮游走实现完成、待所有者实机验收）** · 分支 `main`
- 下一轮首项：继续 Q-204 余项——分段/tab/列表选中高亮与编辑器光标·选区手柄接 `motion::glide`、SideSheet 接 `motion::panel`+`slot`、组件阶梯逐项评估（设置页原生控件/弹层按钮）；或按 roadmap §3.1 顺序取 Q-205/Q-206 等；开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；详见 `git log`。
- **待所有者实机验收**：
  - Q-204-H（本批，方案 [phase-24-q204-glide-navigation-rows.md](../docs/design/plans/phase-24-q204-glide-navigation-rows.md)）：设置页左导航与快速打开弹层选中行高亮改为单一共享块走 `motion::glide`。
    - `ui/components.rs`：`nav_row(..., shared: bool)` 行内只留未选中悬停底色，选中块由父列画；`settings/mod.rs` `nav_column` 共享块键 `"settings-nav-highlight"`（`y = selected_index * row_height + 1.0`、`h = row_height - 2`、`w = available_width`）；`back_entry` 与 `sidebar/mod.rs:258` 传 `shared=false`。
    - `shell/quick_open.rs`：共享块键 `"quick-open-highlight"`（`y = header_h + selected * RESULT_ROW_HEIGHT + 1.0`、`left 6`、`w = available_width - 12`、`h = RESULT_ROW_HEIGHT - 2`、底色 `row_fills(&theme).1`）；无结果态 `snap_glide(.., 0.0)`；`paint_hit_row` 只对 `hovered && !selected` 画悬停底色。
    - 新测试 `sidebar_standard::settings_nav_highlight_glides_between_rows`：`Setup::motion(true)` 下 60ms 中帧旧行仍有块、新行尚无块；900ms 后落位新行、旧行清空。
  - Q-204-G（574c3c1）：下拉弹层 `popup_list` 选中块与菜单面板 `menu_system` 活动行高亮块走 `motion::glide`（`snap_glide` 落位）；方案 [phase-24-q204-glide-highlight.md](../docs/design/plans/phase-24-q204-glide-highlight.md)。
  - Q-204-F（e10334d）：宫格列表时间列按指针所在列显示完整时间；结构守卫 `focusable_controls_have_aria_labels`；方案 [phase-24-q204-aria-time-tooltips.md](../docs/design/plans/phase-24-q204-aria-time-tooltips.md)。
- **已验收封存（历史）**：Q-204-D（安装版未重建）、Q-204-C、Q-204-B、Q-204-A、Q-201-B、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。
- 安装版：未重建（沿用所有者暂不构建的要求）；`dist\aimio-md-0.1.0-setup.exe` 仍为 Q-204-B 验收版 8,360,736 B。

## 本轮门禁（2026-12-27，Q-204-H 增量）

- `cargo fmt --all -- --check` 通过。
- 增量测试：`--test sidebar_standard` 3 passed；`--test phase17_home_quick_open` 11 passed；`--lib settings` 23 passed；`--test structure_guard` 15 passed。
- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全量测试 107 targets 合计 1251 passed / 0 failed / 1 ignored（`tmp\q204h-gates.log`）。
- 动效守卫白名单仍只 `ui/motion/mod.rs`；`check-size` / `check-secrets` 收尾跑。
- 静帧 `shot` 不适用（仅高亮绘制层，末帧外观与改前一致）；实机目测待所有者验收。

## 下一步（下一轮）

1. 待所有者实机验收：Q-204-H、Q-204-G、Q-204-F；验收后封存进 roadmap §1 已完成表并更新 CONTEXT。
2. 继续 Q-204 余项：
   - 分段/tab/列表选中高亮接 `motion::glide`（cpui 自带分段滑条无需重复接入）；编辑器光标与选区手柄接 `glide`（测 `reduce_motion` 与性能）；
   - SideSheet 组件按组件标准 §5 规格接 `motion::panel`+`slot`；
   - 组件阶梯逐项评估（设置页原生开关/分段/下拉/滑块/复选/按钮、弹层按钮）。
3. 安装版重建待所有者通知。

## 风险 / 待留意

- `nav_row` 公共签名增加 `shared` 参数：后续新增调用方须明确是否共享块。
- 设置导航与快速打开共享块父列不裁剪；若后续列内容可滚动或溢出，需改为裁剪或按行裁剪。
- `ui.spring` 首次见键即目标：设置导航/快速打开首次出现高亮块直落目标（不滑入）；行间切换才游走。
- 菜单面板高亮目标由上一帧计算：活动行出现有一帧延迟（已记入方案 §3）。
- `focusable_controls_have_aria_labels` 为语句级检查 + 3 文件白名单；新增 `.focusable()` 需确认同句/后续语句有 `.aria_label(...)`。
- 全量并行偶发失败见 roadmap §3.1；`check-size` 既有 `briefs/` 与 `tmp/` 提醒仍有效。
