# 方案：Phase 24 Q-204-B 动效出口收口——白名单手写 `animate_with` 迁入 `ui::motion`

- 状态：实现完成、门禁通过，所有者 2026-12-26 实机验收通过；安装版已重建（0.1.0 未升）；自验见 §6
- 日期：2026-12-26
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.1/§4 · [动效标准 §1/§2/§3/§5/§6](../ui/motion-standards.md) · [03-motion-library](../../architecture/03-motion-library.md) · [Q-204-A 方案](phase-24-q204-panel-motion.md)
- 何时读：接手 Q-204-B（动效出口收口）的实现、验收或后续 Q-204 余项时

## 1. 目标

把结构守卫白名单里最后三处遗留手写 `ui.animate_with`（侧栏树折叠、大纲跟随、阅读滚动）收口到 `ui::motion` 出口，守卫白名单收紧为出口自身 `ui/motion/mod.rs`，行为（时长、曲线、打断、`reduce_motion`）不变。

- 给谁用：Aimio-MD 全部用户（界面动效一致性、可维护性）。
- 解决什么问题：动效标准要求所有动效只经 `ui::motion`，但守卫白名单还留着三个业务文件手写 `Motion::new` / `animate_with`；时长与曲线散落在 `outline.rs` / `reading_base/shell.rs` / `sidebar/tree.rs`，新增动效有样学样。

## 2. 范围

### 做

- **`ui/motion/mod.rs` 新增出口**：`SCROLL_FOLLOW_SECONDS`（0.20s）、`scroll_jump(ui, key)`（0.32s）、`scroll_follow(ui, key)`（0.20s）、`snap(ui, key, value)`（0 时长对齐进度）；共用 `scroll_ease`（easeOutCubic 参数三次贝塞尔 `(1/3, 1, 2/3, 1)`）。
- **`workspace/outline.rs`**：删本地 `FOLLOW_SECONDS` / `follow_motion`，改用 `motion::scroll_follow` / `motion::snap`。
- **`workspace/reading_base/shell.rs`**：删本地 `jump_motion`，改用 `motion::scroll_jump` / `motion::snap`。
- **`workspace/sidebar/tree.rs`**：删本地 `fold_motion` 与 `ui.theme().motion` 读取，改用 `motion::fold`。
- **`workspace/scroll_motion.rs`**：删已无调用方的 `JUMP_DURATION`。
- **`tests/structure_guard.rs`**：`manual_motion_timings_are_forbidden` 白名单收紧为 `["ui/motion/mod.rs"]`。
- **文档同步**：动效标准（档位表拆 scroll jump / scroll follow、§1/§3/§5/§6）、组件标准 §10、架构 02/03、`crates/aimio-app/AGENTS.md`。

### 不做（明确排除）

- 不改任何时长 / 曲线 / 打断阈值 / 修正次数 / 滚动映射公式；不改 `scroll_motion::{ScrollJump, interrupted}` 状态机。
- 不做 `glide` 高亮 / 光标、SideSheet、组件阶梯、守卫扩展等 Q-204 余项（留 backlog）。
- 不改 `ui.animate(...)` 守卫范围（本轮只收 `Motion::new` / `animate_with` 白名单）。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 出口集中 | `scroll_jump` / `scroll_follow` 共用 `scroll_ease`；`snap` 统一「0 时长对齐」；调用方只传 key 与进度值 | 时长 / 曲线唯一真源在 `ui::motion`，行为与迁移前逐字等价 |
| 行为保持 | 0.32s / 0.20s 与 `(1/3, 1, 2/3, 1)` 贝塞尔原样搬入；`theme.motion == 0` 由 cpui `animate_with` 置 0 秒直达终态 | 迁移不改手感；`reduce_motion` 口径与旧实现一致 |
| 守卫收紧 | 白名单只留出口自身；任何页面 / 业务模块再手写即失败 | 防止回潮，标准从「白名单豁免」变为「唯一出口」 |
| 死常量清理 | `JUMP_DURATION` 仅 `shell.rs` 使用，迁走后删除 | 出口之外不留第二份时长真源 |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-204-B | 白名单手写 `animate_with` 迁入 `ui::motion` 出口；守卫白名单收紧为出口自身 | Harness 虚拟时间断言 + 结构守卫 + 全量门禁 + 所有者实机目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

- [x] B1 侧栏树展开 / 收起（文件树与资料库分组）仍为 fold 档 ≈0.2s 平滑，无跳变。
- [x] B2 目录跟随滚动仍为 0.20s easeOutCubic 跟手，用户滚动打断正常。
- [x] B3 目录 / 脚注 / 查找跳转仍为 0.32s easeOutCubic，打断 / 修正正常。
- [x] B4 `reduce_motion` 下三处均直达终态。
- [x] B5 全量门禁（2026-12-26 自验通过）：fmt、clippy、test、check-size、check-secrets（数字见 §6）。
- [x] B6 所有者实机目测通过后重建安装版（0.1.0 未升）。

## 6. 实现落点与自验

- 测试：`ui/motion/mod.rs::tests::scroll_presets_use_the_shared_tiers_and_snap_restarts_from_zero`（有动效：follow 240ms 到 1、jump 240ms 中间值、360ms 到 1；reduce：同帧 1；`snap` 重置起点）；`duration_tiers` 增 `SCROLL_FOLLOW_SECONDS == 0.20`；`tests/structure_guard.rs` 12 条通过（白名单收紧）；`layout::long_outline_follows_the_active_item_smoothly`、`diagrams_images::outline_jump_aligns_sequence_heading_and_keeps_diagram_visible`、`--lib sidebar` 29 条通过。
- 门禁：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`cargo test --workspace --locked --offline --no-fail-fast` 完整复跑 **1246 通过 0 失败 1 ignored**（107 targets）；首轮全量并行出现 6 条失败（gallery 列表快照、IME 输入、layout 4 条：full_width / 右键菜单 / 目录面板 / 宫格悬停），单跑与复跑通过，已记入 roadmap §3.1 测试债务；`scripts/check-size` 通过（既有 briefs 82 / tmp 253 两项提醒）；`scripts/check-secrets` 通过（369 文件）。
- 静帧 `shot` 不适用（末帧与改前一致，动效为动态行为）。
- 安装版：所有者 2026-12-26 实机验收通过；`cargo build --release -p aimio --locked --offline`（4m07s）→ `ISCC.exe installer\aimio-md.iss`（5.656s）→ `dist\aimio-md-0.1.0-setup.exe` **8,360,736 B**（2026-12-26 23:46:17，0.1.0 未升）；`target\release\aimio-md.exe` 21,972,480 B。

## 7. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 迁移改变滚动手感 | 风险 | 时长 / 曲线 / 贝塞尔逐字等价；Harness 断言时长档与中间值 |
| 后续新增动效绕过出口 | 风险 | 守卫白名单只剩出口自身，手写即失败 |
| 全量并行偶发失败 | 已知 | 首轮全量 6 条失败、单跑与完整复跑通过（1246 通过 0 失败 1 ignored）；已记入 roadmap §3.1 测试债务 |
