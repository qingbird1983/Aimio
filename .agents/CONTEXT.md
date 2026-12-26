# 会话交接接口

- 更新：2026-12-26 · 会话主题：**Q-204-B 动效出口收口（已验收封存，安装版已重建）** · 分支 `main`
- 下一轮首项：无在途任务；按 roadmap §3.1 backlog 顺序取（Q-204 余项 / Q-205 动作注册表与 CLI 主功能命令化 / Q-206 workspace·translate·settings CLI 与 GUI-bridge / 长函数清理 / 测试债务等）——开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本轮改动与验收记录已提交（见 `git log`）。
- **Q-204-B 已验收封存（2026-12-26，所有者实机验收通过）**：
  - 落点摘要：`ui/motion/mod.rs` 新增 `SCROLL_FOLLOW_SECONDS`（0.20s）、`scroll_jump`（0.32s）、`scroll_follow`（0.20s）、`snap`（0 时长对齐进度），共用 easeOutCubic 贝塞尔 `(1/3, 1, 2/3, 1)`；`workspace/outline.rs` 删本地 `FOLLOW_SECONDS` / `follow_motion` 改 `motion::scroll_follow` / `motion::snap`；`workspace/reading_base/shell.rs` 删本地 `jump_motion` 改 `motion::scroll_jump` / `motion::snap`；`workspace/sidebar/tree.rs` 删本地 `fold_motion` 与 `ui.theme().motion` 读取改 `motion::fold`；`workspace/scroll_motion.rs` 删无调用方的 `JUMP_DURATION`。
  - 守卫：`tests/structure_guard.rs::manual_motion_timings_are_forbidden` 白名单收紧为 `["ui/motion/mod.rs"]`（出口自身）。
  - 方案与实现取舍：行为（时长 / 曲线 / 打断 / `reduce_motion`）逐字等价；`theme.motion == 0` 由 cpui `animate_with` 置 0 秒直达终态；方案 [phase-24-q204-motion-outlet.md](../docs/design/plans/phase-24-q204-motion-outlet.md)。
  - 测试：`ui/motion/mod.rs::tests::scroll_presets_use_the_shared_tiers_and_snap_restarts_from_zero`、`duration_tiers` 增 `SCROLL_FOLLOW_SECONDS == 0.20`、`tests/structure_guard.rs` 12 条、`layout::long_outline_follows_the_active_item_smoothly`、`diagrams_images::outline_jump_aligns_sequence_heading_and_keeps_diagram_visible`、`--lib sidebar` 29 条通过。
  - 安装版：`cargo build --release -p aimio --locked --offline`（4m07s）→ `ISCC.exe installer\aimio-md.iss`（5.656s）→ `dist\aimio-md-0.1.0-setup.exe` **8,360,736 B**（2026-12-26 23:46:17，0.1.0 未升）；`target\release\aimio-md.exe` 21,972,480 B。
- **已验收封存（历史）**：Q-204-A（安装版 8,364,075 B，22:58:18）、Q-201-B（8,361,535 B，21:35:22）、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 本轮门禁（2026-12-26，Q-204-B）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过。
- `cargo test --workspace --locked --offline --no-fail-fast` 完整复跑 **1246 通过 0 失败 1 ignored**（107 targets）；首轮全量并行 6 条失败（gallery 列表快照、IME 输入、layout 4 条），单跑与复跑通过，已记入 roadmap §3.1 测试债务。
- `scripts/check-size` 通过（既有 briefs 82 / tmp 253 提醒）；`scripts/check-secrets` 通过（369 文件）。
- 静帧 `shot` 不适用（动效末帧与改前一致）；所有者 2026-12-26 实机目测验收通过。

## 下一步（下一轮）

1. 按 roadmap §3.1 顺序取余项（Q-204 余项：SideSheet / glide / 组件阶梯 / 守卫；Q-205、Q-206；长函数清理；测试债务；cpui 官方语法对齐等）；开工前先清点债务与未决项。
2. 新任务先建 Q 行/认领 Phase 工作单元，再按官方文档 + Winc/plinth 先例 + 后端归属判定设计。

## 风险 / 待留意

- **全量并行偶发失败**：本轮首轮全量并行 6 条失败（gallery 列表快照、IME 输入、layout 4 条：full_width / 右键菜单 / 目录面板 / 宫格悬停），单跑与完整复跑通过；已记入 roadmap §3.1 测试债务。
- **守卫白名单已收紧**：`Motion::new` / `animate_with` 只允许出现在 `ui/motion/mod.rs`；新增动效必须走 `ui::motion` 出口。
- `check-size` 既有 `briefs/`（82 文件）与 `tmp/`（>20 文件）提醒仍有效。
