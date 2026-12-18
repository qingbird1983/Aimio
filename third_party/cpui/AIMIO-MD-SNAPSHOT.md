# Aimio-MD cpui 快照来源与本地补丁

- 上游：https://github.com/DEEIX-AI/cpui
- 基线：`e8edd7a956eecd9c3a9337678973c05d7eb5bd41`（`v0.4.0` tag，2026-12-17 发布）
- 快照日期：2026-12-18
- 说明：按 ADR-0007 在本仓 `third_party/cpui/` 保存可构建快照（根 `Cargo.toml`、`README.md`、`LICENSE`、
  `NOTICE`、`TRADEMARKS.md`、`rustfmt.toml`、`CHANGELOG.md` 与 `crates/cpui`、`crates/cpui-icons`、
  `crates/cpui-render`、`crates/cpui-test`）；未复制 `.git`、`examples`、`docs`、`crates/cpui-desktop`、
  `crates/cpui-notify` 与 `tools`。

## 本地补丁（相对上游 0.4.0，2026-12-18 Q-161 P2 后）

按 Q-161「cpui 只作 UI 核心，非常规控件应用层自研」收敛后，共改动 **6 个文件**（`src` 合计约 +200 / −10）：

- `cpui-icons`：无本地改动（More 点几何由应用 `ui/buttons.rs` 自绘；快照恢复上游）。
- `cpui/src/platform/windows/file_dialog.rs`：无本地改动（应用层改用 `rfd`，ADR-0012；恢复上游 0.4.0
  原样，含 `selected()` 短路径修复 #476 与对应测试）。
- `cpui/src/ui/button.rs`、`ui/icon.rs`：无本地改动（P2，2026-12-18 恢复上游 0.4.0 原样）：
  - 常规文字按钮改用官方默认（删 `text_color`/`fills`/`corner_radius`/`pad_x`/`control_height`/`font_size`
    覆写与文字/hover 色补丁）；代码块胶囊改应用层 `ui/buttons.rs::pill_button`。
  - 应用图标改 `ui/icons.rs` 自绘（`cpui_icons::IconName::shapes()` + `placement()` + `Painter`，≤20px 笔画
    封顶 1.25）；图标按钮/工具条按钮/侧栏开关改 `ui/buttons.rs` 自绘 canvas；官方控件内部图标保持官方默认
    （18px 外框线宽 1.5，菜单待 P3 自研后回到 1.25）。
- `cpui/src/rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`：行内 run 级 `font_scale` / `baseline_shift` /
  `bg_radius` / `pad_x` / `border` 样式与测试（官方 0.4.0 `TextRun` 无逐 run 字号缩放/基线/圆角/边框；**P4** 删）。
- `cpui/src/ui/menu.rs`：菜单项墨色 `foreground`；菜单图标默认浅、悬停/选中/子菜单/`icon_lit` 加深；
  图标盒 `font_size + 5`（18px 档）；子菜单箭头跟随图标规则（**P3** 删）。
- `cpui/src/style.rs`：`Style::item` 高亮行高 −2、上下各 my(1)、底色 `foreground.alpha(0.072 * lit)`（**P3** 删）。
- `cpui/src/ui/popup.rs`：仅 `Ui::open_context_menu_at`（`6af22bf`；**P3** 删）。

## 已移除的本地补丁（2026-12-18）

- `ui/button.rs`、`ui/icon.rs`（Q-161 **P2**）：常规按钮恢复上游；图标与图标按钮/胶囊按钮应用层自研，见上。
- `ui/slider.rs`（`Slider::label`）：改用官方 `.aria_label(...)`（`settings/reading.rs`）。
- `ui/text_input.rs`（`focus_ring(false)`）：设置页全部调用点移除，恢复官方焦点环行为。
- `ui/text.rs`、`ui/tabs.rs`、`ui/collapsible.rs`、`ui/breadcrumb.rs`、`ui/tree.rs`、`ui/table.rs`：
  文字色/图标档/表头色等样式补丁全部移除，恢复官方 0.4.0 实现。
- `ui/popup.rs` 的 `DropdownMenu::width` 与文档 `no_run`：应用层 `icon_select` / `provider_select`
  用固定宽子容器保持面板宽度（`width - 8`，菜单面板自身左右各 4 内边距）。
- `platform/windows/file_dialog.rs`（`IFileDialog` 文件夹补丁）：应用层改用 `rfd`（ADR-0012）。
- `cpui-icons/src/lib.rs`（More 点半径 1.5）：应用所有 More 入口走 `ui/buttons.rs` 自绘，快照恢复上游。
- `ui/sidebar.rs`（P1）：设置页左导航、设置返回与文档侧栏底部设置入口统一改走 `ui/components.rs::nav_row`。
- `ui/segmented.rs`（Q-161 **P1**）：分段控件改应用层 `ui/segmented.rs`，替换 10 处 `ui.segmented`，
  官方 `ui/segmented.rs` 恢复上游原样。

## 同步方式

下次同步上游时以新版本上游快照为基线，重放上述 6 个文件的差异；不要直接把本快照当作上游源码回写。
