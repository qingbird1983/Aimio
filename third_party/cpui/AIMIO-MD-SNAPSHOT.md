# Aimio-MD cpui 快照来源与本地补丁

- 上游：https://github.com/DEEIX-AI/cpui
- 基线：`e8edd7a956eecd9c3a9337678973c05d7eb5bd41`（`v0.4.0` tag，2026-12-17 发布）
- 快照日期：2026-12-18
- 说明：按 ADR-0007 在本仓 `third_party/cpui/` 保存可构建快照（根 `Cargo.toml`、`README.md`、`LICENSE`、
  `NOTICE`、`TRADEMARKS.md`、`rustfmt.toml`、`CHANGELOG.md` 与 `crates/cpui`、`crates/cpui-icons`、
  `crates/cpui-render`、`crates/cpui-test`）；未复制 `.git`、`examples`、`docs`、`crates/cpui-desktop`、
  `crates/cpui-notify` 与 `tools`。

## 本地补丁（相对上游 0.4.0，2026-12-18 Q-161 P4 后）

按 Q-161「cpui 只作 UI 核心，非常规控件应用层自研」收敛后，**0 个源码文件改动**（`src` 与上游 0.4.0 一致）：

- 无本地改动（`third_party/cpui/` 快照与上游 0.4.0 源码一致；后续升级 = 替换快照 + 跑门禁）。
- 应用层自研替代（均已从快照恢复上游原样）：`cpui-icons` More 点 → `ui/buttons.rs`；`ui/button.rs` 常规按钮官方默认、
  图标/工具条/胶囊按钮 → `ui/buttons.rs` + `ui/icons.rs`；`ui/icon.rs` → `ui/icons.rs::paint`；`ui/menu.rs`、`style.rs`
  （`Style::item`）、`ui/popup.rs`（`open_context_menu_at`）→ `ui/menu_system.rs` + `ui/menu_row.rs`；
  `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs` → `preview/inline_text/`（P4）；`platform/windows/file_dialog.rs`
  → 应用层 `rfd`（ADR-0012）；`ui/sidebar.rs`/`ui/segmented.rs` 等早期补丁见下。

## 已移除的本地补丁（2026-12-18）

- `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`（Q-161 **P4**）：删除本地 DIFF 后，所有本地补丁文件都已恢复上游。
  行内富文本改为应用层 `preview/inline_text/`（run 构建 + 测量/UAX#14 折行 + 画面绘制 + 链接热点 + 选区复制），`md_view`/`table`/`html`/`code`/`footnote` 9 处 `ui.rich_text` 全部替换。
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

下次同步上游时以新版本上游快照为基线，重放上述 0 个文件的差异（直接替换快照即可）；不要直接把本快照当作上游源码回写。
（说明：LICENSE/NOTICE 等文本文件的行尾差异不属于源码补丁。）

