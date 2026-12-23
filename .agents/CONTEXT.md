# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**主页返回转场内容下移一跳修复** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Phase-18 已完成并所有者验收通过（2026-12-23）**：安装包已重建 `dist/aimio-md-0.1.0-setup.exe`（未升版本号）；
  详见 CHANGELOG 与 `docs/design/specs/phase-18/report.md`。
- 本地提交 `e4a2e45`：迁移期门面 crate 退役删除（`crates/aimio-md`/`crates/aimio-richtext` 已删，调用方统一 `aimio-markdown::{parse,document}`，守卫固化不得重建）。
- **本轮修复：主页→设置→返回，右栏动效结束后内容整体下移一跳**。
  - 根因：离屏快照 target 就是主区尺寸（`窗口高 − 顶栏高`），`home::view` 在快照里又按
    `ui.window_size().1 − BAR_HEIGHT` 算视口，多扣一个顶栏；垂直居中上留白按 Grow(0.36) 分配少约 17px，
    转场切回实时主页时内容下移。
  - 修复：`home::view` 的 `viewport_h` 改为显式入参；实时传 `window_h − BAR_HEIGHT`；`SnapshotState.viewport_h`
    由 `capture_state` 传 `main_size.1`，快照与实时同口径。
  - 回归测试（`gallery/settings_transition_tests.rs`）：`home_snapshot_height_matches_live_main_area`、
    `returning_home_snapshot_keeps_live_content_position`（旧算法下快照内容行 142 vs 实时 159，修复后一致）。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- `cargo test --workspace --locked` 全通过；`check-size`（仅既有 `briefs/`、`tmp/` 提醒）、`check-secrets` 通过。
- 本轮改动已在本地提交（未推送），所有者已实机验收通过；安装版已重建：`dist/aimio-md-0.1.0-setup.exe`
  （7,312,355 B，2026-12-23 12:37，0.1.0 未升）。

## 下一步

- 后续按 roadmap §3 backlog 排期；Phase-19 顺延（需所有者明确安排）。

## 风险 / 待留意

- 快照与实时共用 `home::view` 视觉函数与同一 `viewport_h`；以后给主页加依赖窗口/主区尺寸的元素，快照状态也需带同一口径。
- 根 `aimio-md/` 目录名与已删除的 `crates/aimio-md` 不同，勿混淆。
