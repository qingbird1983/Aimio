# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-218 修复审计 37 可删/可简化项（所有者验收通过并封存，安装版已重建）** · 分支 `main`
- 下一轮首项：按 roadmap §3.1 顺序取下一项——Q-205 动作注册表与 CLI 主功能命令化、Q-206 workspace/translate/settings CLI 与 GUI-bridge、长函数清理、测试债务；Q-218 编号 12（`projection.rs` 参数 struct，可选）留后续 Q

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；详见 `git log`。
- **已验收封存（历史，2026-12-27 所有者全部验收通过）**：Q-204-A~K 全部实现并验收（明细见 roadmap §1 已完成表与 CHANGELOG）；Q-204 唯一未并入项为统一浮层宿主 G-01（维持只收锚定输入浮层）；G-03/G-04 控件尺寸/状态回归测试留测试债务。
- **已验收封存（2026-12-27 所有者通知验收通过）**：Q-218（审计 37 修复轮）——按 [调研 37](../docs/design/research/37-ponytail-audit-2026-12-27.md) 编号 1–11 与未编号小项清理：删 `examples/wysiwyg_lab/`（`main.rs` 1640 + `layout.rs` 466 行）与 `examples/motion_lab.rs`（567 行）；app 直接依赖删 `cpui-icons`、`icu_segmenter`、`unicode-segmentation`（根 `Cargo.toml` 同步删 `cpui-icons`）；`workspace/path_norm.rs` 下沉 `aimio-workspace::path`（`path_starts_with`/`relative_under`/`workspace_root_for_normalized`，app 重导出签名不变）；删 `diagram_theme.rs` 与 `CalloutTone` 测试门面；`ui/motion` 收口（`panel` 并入 `fold`、删 `glide`/`snap_glide` 直调 `ui.spring`/`ui.snap_spring`、`scroll_jump`/`scroll_follow` 合并为 `scroll(ui,key,follow)`、删 `panel_seconds`/`quick_seconds`）；`normalize_config_paths` 抽 `dedupe_paths`；`OpenMenu::opened` 去重；`anchor_overlay` 枚举 Hash 去 `motion_key`；删 `style_key`、两个 `version` 字段；nav 循环直取 `section.label()`；`quick_open` 去 allow；`links` 归约。**未做**：编号 12（`projection.rs` 参数 struct，Nice/可选，留待单独 Q）。
- 安装版（Q-218 验收后重建，2026-12-27）：`dist\aimio-md-0.1.0-setup.exe` **8,378,659 B**（02:52:54），`target\release\aimio-md.exe` 22,056,960 B；release 构建 3m56s + ISCC 4.539s，0.1.0 未升。

## 本轮自验（2026-12-27，Q-218；验收后补输出）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test --workspace --locked --offline` exit 0，107 targets **1254 passed / 0 failed / 1 ignored**（`target\test-out.txt`）。
- `scripts/check-size --quiet` 通过（2 项既有提醒：briefs 82>30、tmp 289>20）；`scripts/check-secrets --quiet` 通过（378 文件）。
- 未做：实机 UI 目测（无视觉变化，所有者已知验收）；编号 12 未做留后续 Q。安装版已重建（`ISCC.exe` exit 0，见上）。
- 实测代码 diff（不含文档）：41 个文件 +227 / -3226 行；无新增依赖。

## 风险 / 待留意

- `source_editor.focused` 每帧开头清零：绘制期判断源码编辑器聚焦必须用 `App.editor_was_focused`（上一帧值），不要改回读 `state.focused`；`editor_response` 是 scroll 容器响应，不代表画布聚焦。
- `paint_caret` 参数已达 8 个（带 `#[allow(clippy::too_many_arguments)]`），后续再加参数应改为传入结构体。
- `ui.spring` 首次见键即目标：光标首见键直接落在目标（不滑入），之后移动才追；失焦/重新聚焦走 `ui.snap_spring`（`motion::snap_glide` 已删）。
- 富文本侧 `app.rich_editor.focused` 不每帧重置，可直接用于绘制期判断。
- 设置导航/快速打开共享块父列不裁剪；侧栏文件树高亮以内容坐标跨行绘制段，依赖行容器裁剪（不拦指针）；分组头（主页/资料库）不参与共享块，保持即时；行高用上一帧实际值（折叠动画中相差一帧）。
- 菜单面板高亮目标由上一帧计算：活动行出现有一帧延迟。
- `focusable_controls_have_aria_labels` 为语句级检查 + 3 文件白名单；新增 `.focusable()` 需确认同句/后续语句有 `.aria_label(...)`；原生控件（非 focusable canvas）由 `settings_native_controls_have_accessible_names` 守 `src/settings` 的 `ui.switch(`/`ui.select(`。
- `settings/mod.rs` 在 Q-204-K 曾达 605 行（超过 600 硬上限）：新增代码前先看行数，`nav_column` 已拆到 `settings/nav.rs`，继续增长应按同样方式拆子模块。
- 原生 `<select>`/`switch` 等空文本控件必须挂 `.aria_label(...)`，否则读屏只能读到空名（左侧标签不自动关联）。
- 全量并行偶发失败见 roadmap §3.1；`check-size` 既有 `briefs/` 与 `tmp/` 提醒仍有效。
