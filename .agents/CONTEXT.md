# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-204-F 列表时间列截断全文 + 自绘控件 aria 标签守卫（实现完成、待所有者实机验收）** · 分支 `main`
- 下一轮首项：Q-204 余项（SideSheet 接 `motion::panel`+`slot`、高亮/光标接 `motion::glide`、自研下拉/三点/右键菜单面板高亮平滑游走、组件阶梯逐项评估），或按 roadmap §3.1 顺序取 Q-205/Q-206 等；开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；Q-204-F 实现与记录见 `git log`。
- **Q-204-F 实现完成、待所有者实机验收（2026-12-27）**：
  - 列表时间列全文：`gallery/list.rs` 整行唯一响应 `ui.tooltip(&hit, tip)` 改为按 `ui.pointer()` 所在列取全文（`time_texts` 按可见列收集修改/创建/访问完整时间，`time_tip` 按 `CONTENT_LEFT + title_w + index*TIME_COL` 命中；标题列/`⋯` 列/空隙回退行名）；显示与全文共用 `time_label`；不新增响应、不拆覆盖层、不改点击路由。
  - aria 守卫：`tests/structure_guard.rs::focusable_controls_have_aria_labels`（`.focusable()` 同句必须含 `.aria_label(`，跳过测试文件与注释行；白名单 `ui/buttons.rs`、`richtext/selection_toolbar.rs`、`ui/menu_row.rs` 三处跨语句绑定带原因）。盘点 26 处 `.focusable()`，23 处同句已带标签，3 处白名单经人工确认标签存在。
  - 测试：`gallery::list_tests` 9 通过（新增 `hovering_a_time_column_picks_that_columns_full_time`）；结构守卫 15 通过。
  - 方案：[phase-24-q204-aria-time-tooltips.md](../docs/design/plans/phase-24-q204-aria-time-tooltips.md)。
  - 安装版：未重建（沿用所有者暂不构建的要求）；`dist\aimio-md-0.1.0-setup.exe` 仍为 Q-204-B 验收版 8,360,736 B。
- **已验收封存（历史）**：Q-204-D（安装版未重建）、Q-204-C、Q-204-B、Q-204-A、Q-201-B、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 本轮门禁（2026-12-27，Q-204-F）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 0 警告。
- `cargo test --workspace --locked --offline --no-fail-fast`：107 targets、**1250 通过 0 失败 1 ignored**（连续两次全量均 0 失败；无并行偶发失败）。
- 目标单跑：`gallery::list_tests` 9 通过（新增 `hovering_a_time_column_picks_that_columns_full_time`）；`tests/structure_guard.rs` 15 通过（新增 `focusable_controls_have_aria_labels`）。
- `scripts/check-size` 通过（既有 briefs 82 / tmp 264 提醒）；`scripts/check-secrets` 通过（372 文件）。
- 静帧 `shot` 不适用（仅 tooltip 文案与守卫；无视觉/布局变化）；实机目测待所有者验收。

## 下一步（下一轮）

1. Q-204-F 待所有者实机验收：悬停宫格列表时间列显示该列完整时间、标题列/`⋯` 列仍显示行名；验收后封存进 roadmap §1 已完成表并更新 CONTEXT。
2. Q-204 余项按 roadmap §3.1：SideSheet 接 `motion::panel`+`slot`、高亮/光标接 `motion::glide`、自研下拉/三点/右键菜单面板高亮平滑游走、组件阶梯逐项评估（设置页原生控件/弹层按钮）。
3. 安装版重建待所有者通知。

## 风险 / 待留意

- `focusable_controls_have_aria_labels` 为语句级检查 + 3 文件白名单；白名单内新增 `.focusable()` 需人工确认后续语句有 `.aria_label(...)`（守卫注释/方案 §7 已写明）。
- 整行覆盖层 tooltip 按指针列切换（时间列→该列时间全文，其余→行名）；新增列时需同步更新 `time_texts`/`time_tip` 的列序。
- 全量并行偶发失败见 roadmap §3.1；`check-size` 既有 `briefs/`（82 文件）与 `tmp/`（>20 文件）提醒仍有效。
