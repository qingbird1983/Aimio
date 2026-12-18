# Aimio-MD cpui 快照来源与本地补丁

- 上游：https://github.com/DEEIX-AI/cpui
- 基线：`e8edd7a956eecd9c3a9337678973c05d7eb5bd41`（`v0.4.0` tag，2026-12-17 发布）
- 快照日期：2026-12-18
- 说明：按 ADR-0007 在本仓 `third_party/cpui/` 保存可构建快照（根 `Cargo.toml`、`README.md`、`LICENSE`、
  `NOTICE`、`TRADEMARKS.md`、`rustfmt.toml`、`CHANGELOG.md` 与 `crates/cpui`、`crates/cpui-icons`、
  `crates/cpui-render`、`crates/cpui-test`）；未复制 `.git`、`examples`、`docs`、`crates/cpui-desktop`、
  `crates/cpui-notify` 与 `tools`。

## 本地补丁（相对上游 0.4.0，2026-12-18 Q-161 P3 后）

按 Q-161「cpui 只作 UI 核心，非常规控件应用层自研」收敛后，共改动 **3 个文件**（`src` 合计约 +141 / −4）：

- `cpui-icons`：无本地改动（More 点几何由应用 `ui/buttons.rs` 自绘；快照恢复上游）。
- `cpui/src/platform/windows/file_dialog.rs`：无本地改动（应用层改用 `rfd`，ADR-0012；恢复上游 0.4.0
  原样，含 `selected()` 短路径修复 #476 与对应测试）。
- `cpui/src/ui/button.rs`、`ui/icon.rs`：无本地改动（P2）：常规按钮官方默认；胶囊/图标按钮应用 `ui/buttons.rs`
  自绘，应用图标 `ui/icons.rs` 自绘（≤20px 笔画封顶 1.25）。官方控件内部图标保持官方默认线宽。
- `cpui/src/ui/menu.rs`、`style.rs`（`Style::item`）、`ui/popup.rs`（`open_context_menu_at`）：无本地改动（P3）：
  应用层菜单/下拉面板改 `ui/menu_system.rs` 自绘（`MenuSystem` 挂 `App::menu`、`Ui::overlay` + `Place` 定位、
  全屏透明遮罩、`Role::Menu`/`Role::MenuItem`、键盘 Up/Down/Home/End/Enter/Space/Esc、外部点击关闭与焦点归还）；
  菜单行图标 1.25 笔画；常规下拉（`icon_select` / `provider_select`）与「更多」自定义头部都经 `MenuBuilder::custom`。
- `cpui/src/rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`：行内 run 级 `font_scale` / `baseline_shift` /
  `bg_radius` / `pad_x` / `border` 样式与测试（官方 0.4.0 `TextRun` 无逐 run 字号缩放/基线/圆角/边框；**P4** 删）。

## 已移除的本地补丁（2026-12-18）

- `ui/menu.rs`、`style.rs`、`ui/popup.rs`（Q-161 **P3**）：应用层菜单系统替换全部菜单/下拉/右键菜单，见上。
- `ui/button.rs`、`ui/icon.rs`（Q-161 **P2**）：常规按钮恢复上游；图标与图标按钮/胶囊按钮应用层自研。
- `ui/slider.rs`（`Slider::label`）：改用官方 `.aria_label(...)`（`settings/reading.rs`）。
- `ui/text_input.rs`（`focus_ring(false)`）：设置页全部调用点移除，恢复官方焦点环行为。
- `ui/text.rs`、`ui/tabs.rs`、`ui/collapsible.rs`、`ui/breadcrumb.rs`、`ui/tree.rs`、`ui/table.rs`：
  文字色/图标档/表头色等样式补丁全部移除，恢复官方 0.4.0 实现。
- `ui/popup.rs` 的 `DropdownMenu::width` 与文档 `no_run`：应用层 `icon_select` / `provider_select`
  用固定宽子容器保持面板宽度。
- `platform/windows/file_dialog.rs`（`IFileDialog` 文件夹补丁）：应用层改用 `rfd`（ADR-0012）。
- `cpui-icons/src/lib.rs`（More 点半径 1.5）：应用所有 More 入口走 `ui/buttons.rs` 自绘，快照恢复上游。
- `ui/sidebar.rs`（P1）：设置页左导航、设置返回与文档侧栏底部设置入口统一改走 `ui/components.rs::nav_row`。
- `ui/segmented.rs`（Q-161 **P1**）：分段控件改应用层 `ui/segmented.rs`，替换 10 处 `ui.segmented`，
  官方 `ui/segmented.rs` 恢复上游原样。

## 同步方式

下次同步上游时以新版本上游快照为基线，重放上述 3 个文件的差异；不要直接把本快照当作上游源码回写。

