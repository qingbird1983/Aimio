# 会话交接接口

- 更新：2026-12-26 · 会话主题：**Q-204-C 颜色 token 守卫（实现完成、门禁通过，待所有者实机验收）** · 分支 `main`
- 下一轮首项：等所有者实机验收 Q-204-C（图片灯箱遮罩/前景、查找当前命中色观感不变）；验收通过后重建安装版并提交验收记录；之后按 roadmap §3.1 backlog 顺序取（Q-204 余项：SideSheet / glide / 组件阶梯 / 截断 tooltip·aria 标签守卫；Q-205 动作注册表与 CLI 主功能命令化；Q-206 workspace·translate·settings CLI 与 GUI-bridge；长函数清理；测试债务等）

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；Q-204-C 改动未提交（待验收后提交）。
- **Q-204-C 颜色 token 守卫（实现完成、门禁通过，待所有者实机验收）**：
  - 落点摘要：`ui/tokens.rs` 新增 `lightbox_scrim()`（`0x000000` α0.78）与 `lightbox_fg()`（`0xffffff`）；`preview/lightbox.rs` 删本地 `MASK`/`MASK_ALPHA`/`OVERLAY_FG` 与 `scrim()`/`overlay_fg()` 改调 token；`preview/document_theme.rs` 新增 `FIND_HIGHLIGHT_CURRENT`（`0xfab818`）；`editor/find_replace.rs` 删 `HIGHLIGHT_CURRENT`，`editor/view/paint.rs`、`richtext/find.rs`、`richtext/tests_m1a.rs` 改引 `document_theme::FIND_HIGHLIGHT_CURRENT`；色值/alpha/使用点逐字搬移，视觉零变化。
  - 守卫：`tests/structure_guard.rs::ui_colors_come_from_tokens` 扫描 `src/**/*.rs`（跳过 `tests*.rs`/`*_tests.rs` 与注释行），禁止 `Color::hex(`/`Color::rgb(`/`Color::rgba(`；白名单 `ui/tokens.rs`、`ui/provider_logo.rs`、`preview/document_theme.rs`、`preview/diagram_theme.rs`、前缀 `gallery/card/`。
  - 方案：[phase-24-q204-color-token-guard.md](../docs/design/plans/phase-24-q204-color-token-guard.md)。
- **已验收封存（历史）**：Q-204-B（安装版 8,360,736 B，23:46:17）、Q-204-A（8,364,075 B，22:58:18）、Q-201-B、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 本轮门禁（2026-12-26，Q-204-C）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过。
- `cargo test --workspace --locked --offline --no-fail-fast` 首轮全量并行 5 条 layout 失败（full_width / editor_context_menu / outline_panel / outline_trigger / gallery_hover，与 Q-204-B 同类偶发），单跑 `-p aimio-app --test layout` 55 通过；合计 **1247 通过 0 失败 1 ignored**（107 targets）。
- 相关单测：`tests/structure_guard.rs` 13 条（含新增 `ui_colors_come_from_tokens`）、`--lib lightbox` 4 条、`--lib find` 14 条通过。
- `scripts/check-size` 通过（既有 briefs 82 / tmp 255 提醒）；`scripts/check-secrets` 通过（370 文件）。
- 静帧 `shot` 不适用（颜色值逐字搬移，末帧与改前一致）；待所有者实机目测验收。

## 下一步（下一轮）

1. 所有者实机验收 Q-204-C 后：`cargo build --release -p aimio --locked --offline` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（0.1.0 未升），同步 roadmap §1.1 已完成表 / CHANGELOG / 方案状态 / CONTEXT，提交。
2. 之后按 roadmap §3.1 顺序取余项（Q-204 余项：SideSheet / glide / 组件阶梯 / 截断 tooltip·aria 标签守卫；Q-205、Q-206；长函数清理；测试债务；cpui 官方语法对齐等）；开工前先清点债务与未决项。
3. 新任务先建 Q 行/认领 Phase 工作单元，再按官方文档 + Winc/plinth 先例 + 后端归属判定设计。

## 风险 / 待留意

- **全量并行偶发失败**：本轮首轮全量并行 5 条 layout 失败（full_width / editor_context_menu / outline_panel / outline_trigger / gallery_hover），单跑 55 通过；已记入 roadmap §3.1 测试债务。
- **颜色守卫白名单**：`Color::hex`/`rgb`/`rgba` 只允许出现在 `ui/tokens.rs`、`ui/provider_logo.rs`、`preview/document_theme.rs`、`preview/diagram_theme.rs`、`gallery/card/*`；新增颜色必须进 token/主题 owner。
- `check-size` 既有 `briefs/`（82 文件）与 `tmp/`（>20 文件）提醒仍有效。
