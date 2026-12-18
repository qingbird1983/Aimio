# Aimio-MD cpui 快照来源与本地补丁

- 上游：https://github.com/DEEIX-AI/cpui
- 基线：`e8edd7a956eecd9c3a9337678973c05d7eb5bd41`（`v0.4.0` tag，2026-12-17 发布）
- 快照日期：2026-12-18
- 说明：按 ADR-0007 在本仓 `third_party/cpui/` 保存可构建快照（根 `Cargo.toml`、`README.md`、`LICENSE`、
  `NOTICE`、`TRADEMARKS.md`、`rustfmt.toml`、`CHANGELOG.md` 与 `crates/cpui`、`crates/cpui-icons`、
  `crates/cpui-render`、`crates/cpui-test`）；未复制 `.git`、`examples`、`docs`、`crates/cpui-desktop`、
  `crates/cpui-notify` 与 `tools`。

## 本地补丁（相对上游 0.4.0）

来源：本机 cpui `dev` 分支 `v0.3.0` 之后的 9 个未推送提交（`596e633..d4bfe12`）与工作树未提交修改。
共改动 20 个文件：

- `cpui-icons/src/lib.rs`：More 图标点尺寸修正（`ca4adc6`）。
- `cpui/src/platform/windows/file_dialog.rs`：文件夹选择改用 `IFileDialog`（`27dfec8`）；同时保留上游 0.4.0 的
  `selected()` 短路径修复（#476）与对应测试。
- `cpui/src/rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`：行内 run 级 `font_scale` / `baseline_shift` /
  `bg_radius` / `pad_x` / `border` 样式与测试；基线偏移接入 0.4.0 的行内绘制循环。
- `cpui/src/ui/button.rs`：`text_color` / `fills` / `corner_radius` / `pad_x` / `control_height` / `font_size`
  覆写；图标档默认浅、悬停/选中加深（保留上游 0.4.0 的 `focus_only` 块）。
- `cpui/src/ui/text.rs`、`ui/menu.rs`、`ui/sidebar.rs`、`ui/breadcrumb.rs`、`ui/tabs.rs`、`ui/segmented.rs`、
  `ui/collapsible.rs`、`ui/tree.rs`、`ui/icon.rs`、`ui/table.rs`：界面文字基础色统一取 `foreground`、图标档与
  表头墨色；表头保留上游 0.4.0 的 `local_rect_of`。
- `cpui/src/ui/slider.rs`：滑块无障碍名 `label(...)`（保留上游 0.4.0 的 `height`/`min_h` 字段）。
- `cpui/src/ui/popup.rs`：`Ui::open_context_menu_at`（`6af22bf`）与 `DropdownMenu::width`（`d4bfe12`）。
- `cpui/src/ui/text_input.rs`：`focus_ring(false)` 关闭焦点环并保留边框着色与光标（`cf46631` / `3a2a688`）。
  0.4.0 已自带光标闪烁（#474），本地旧闪烁实现未再保留，沿用上游实现。

## 同步方式

下次同步上游时以新版本上游快照为基线，重放上述 20 个文件的差异；不要直接把本快照当作上游源码回写。
