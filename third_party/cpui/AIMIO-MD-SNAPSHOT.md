# Aimio-MD cpui 快照来源与本地补丁

- 上游：https://github.com/DEEIX-AI/cpui
- 基线：`e8edd7a956eecd9c3a9337678973c05d7eb5bd41`（`v0.4.0` tag，2026-12-17 发布）
- 快照日期：2026-12-18
- 说明：按 ADR-0007 在本仓 `third_party/cpui/` 保存可构建快照（根 `Cargo.toml`、`README.md`、`LICENSE`、
  `NOTICE`、`TRADEMARKS.md`、`rustfmt.toml`、`CHANGELOG.md` 与 `crates/cpui`、`crates/cpui-icons`、
  `crates/cpui-render`、`crates/cpui-test`）；未复制 `.git`、`examples`、`docs`、`crates/cpui-desktop`、
  `crates/cpui-notify` 与 `tools`。

## 本地补丁（相对上游 0.4.0，2026-12-18 对齐迁移后）

按 Q-161 迁移（先删能对齐官方的，只留官方真缺/自研视觉）后，共改动 **8 个文件**（合计约 +299 / −26）：

- `cpui-icons`：无本地改动（More 点几何由应用 `ui/components.rs` 自绘，快照恢复上游）。
- `cpui/src/platform/windows/file_dialog.rs`：无本地改动（应用层改用 `rfd`，ADR-0012；恢复上游 0.4.0
  原样，含 `selected()` 短路径修复 #476 与对应测试）。
- `cpui/src/rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`：行内 run 级 `font_scale` / `baseline_shift` /
  `bg_radius` / `pad_x` / `border` 样式与测试（官方 0.4.0 `TextRun` 无逐 run 字号缩放/基线/圆角/边框）。
- `cpui/src/ui/button.rs`：`text_color` / `fills` / `corner_radius` / `pad_x` / `control_height` / `font_size`
  覆写；按钮文字取 `foreground`、icon-only 按钮图标默认浅、悬停/选中加深（保留上游 0.4.0 的 `focus_only` 块）。
- `cpui/src/ui/menu.rs`：菜单项墨色 `foreground`；菜单图标默认浅、悬停/选中/子菜单/`icon_lit` 加深；
  图标盒 `font_size + 5`（18px 档）；子菜单箭头跟随图标规则。
- `cpui/src/ui/icon.rs`：≤20px 小图标笔画上限 1.25 逻辑像素（对齐 Winc/plinth 线重，图标放大不变粗）。
- `cpui/src/style.rs`：`Style::item` 高亮行高 −2、上下各 my(1)、底色 `foreground.alpha(0.072 * lit)`。
- `cpui/src/ui/popup.rs`：仅 `Ui::open_context_menu_at`（`6af22bf`）；`DropdownMenu::width` 已删，应用
  调用点自带固定宽子容器。

## 本轮（2026-12-18）已移除的本地补丁

- `ui/slider.rs`（`Slider::label`）：改用官方 `.aria_label(...)`（`settings/reading.rs`）。
- `ui/text_input.rs`（`focus_ring(false)`）：设置页全部调用点移除，恢复官方焦点环行为。
- `ui/text.rs`、`ui/tabs.rs`、`ui/collapsible.rs`、`ui/breadcrumb.rs`、`ui/tree.rs`、`ui/table.rs`：
  文字色/图标档/表头色等样式补丁全部移除，恢复官方 0.4.0 实现。
- `ui/popup.rs` 的 `DropdownMenu::width` 与文档 `no_run`：应用层 `icon_select` / `provider_select`
  用固定宽子容器保持面板宽度（`width - 8`，菜单面板自身左右各 4 内边距）。
- `platform/windows/file_dialog.rs`（`IFileDialog` 文件夹补丁）：应用层改用 `rfd`（ADR-0012）。
- `cpui-icons/src/lib.rs`（More 点半径 1.5）：应用所有 More 入口已经走 `ui/components.rs` 的
  `more_button` 自绘 canvas，快照该补丁不再需要。
- `ui/sidebar.rs`（2026-12-18 追加）：设置页左导航、设置返回与文档侧栏底部设置入口统一改走
  `aimio-app` 自研 canvas 行 `ui/components.rs::nav_row`（复用侧栏导航标准 + Enter/Space 键盘激活 +
  `Role::Link`），官方 `sidebar_item` 不再被应用使用，补丁删除。
- `ui/segmented.rs`（2026-12-18 P1）：分段控件改 `aimio-app` 自研 `ui/segmented.rs`（点选 + Tab/方向键/
  Home/End/Enter/Space + 禁用跳过 + `RadioGroup`/`RadioButton` + 组名），替换 10 处 `ui.segmented`，
  官方 `ui/segmented.rs` 恢复上游原样。

## 同步方式

下次同步上游时以新版本上游快照为基线，重放上述 8 个文件的差异；不要直接把本快照当作上游源码回写。
