# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-220 交互与视觉反馈修复（所有者验收通过并封存，安装版已重建）** · 分支 `main`
- 下一轮首项：按 roadmap §3.1 顺序取下一项——Q-205 动作注册表与 CLI 主功能命令化、Q-206 workspace/translate/settings CLI 与 GUI-bridge、长函数清理、测试债务。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；详见 `git log`。
- **本轮 Q-220（2026-12-27 所有者验收通过并封存，安装版已重建）**：
  1. 悬停气泡收口到图标按钮与特殊说明（链接悬停气泡、查找条 `+` 提示）；移除侧栏/文件树、列表行、大纲、面包屑、设置页纯文本/下拉触发器/选项的 tooltip；移除 `truncated_text_keeps_full_tooltip` 守卫并同步组件/布局规范。
  2. 富文本与源码光标缩短为字高并在行内居中；富文本光标高度按落点文字字号（核心 `query::caret_font_size`，标题/正文/代码各自字号）取字高并随 `richtext-caret-h` 弹簧过渡；游走用 `motion::caret_spring()`（临界阻尼、频率 45）；位移/重新聚焦重置闪烁相位，游走期间保持可见。
  3. 菜单/面板高亮块改高 28、上下各留 1、左对齐内容列；`lit_y` 以面板顶为原点修正 4px 偏移；三点/右键/下拉文字与高亮居中。
  4. 游走覆盖：「启动时打开」下拉改标准菜单项；品牌下拉、列表行悬停、目录面板当前项接共享高亮块（`pointer_events_none`、始终声明节点防同帧布局 pass）。
  5. 源码页文字与行号在行高内居中；`ViewMetrics.cell` 用真实 `metrics.cell`（去掉物理像素取整）解决光标压字。
  6. 侧栏开关图标框 18×14 → 16×14；资料库根视图显示菜单隐藏「文件夹优先」「仅此文件夹」及子菜单。
- 方案/明细：[docs/design/plans/q-220-ui-interaction-polish.md](../docs/design/plans/q-220-ui-interaction-polish.md)；安装版最新（Q-220 验收后重建，2026-12-27 15:35:47）：`dist\aimio-md-0.1.0-setup.exe` **8,384,761 B**；`target\release\aimio-md.exe` 22,093,312 B；0.1.0 未升。代码提交 `eb1bbba`（主体）+ `686f8e8`（光标按落点字号自适高）。

## 本轮自验（2026-12-27，Q-220）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test --workspace --locked --offline --no-fail-fast` 107 targets **1259 passed / 0 failed / 1 ignored**（`target\test-out-q220.txt`）。
- `scripts/check-size --quiet` 通过（既有 2 项提醒：briefs 82>30、tmp 289>20）；`scripts/check-secrets --quiet` 通过（380 文件 × 8+2 模式）；Windows 需用 Git Bash：`& "C:\Program Files\Git\bin\bash.exe" scripts/check-size --quiet`。
- 新增测试：`roots_display_menu_hides_folder_scope_items`、`provider_dropdown_selects_option_with_glide_highlight`、`list_row_hover_highlight_glides_between_rows`、`caret_font_size_follows_the_text_at_the_caret`；`layout` 启动下拉测试改按标准 `MenuItem`；侧栏开关测试改 2× 缩放断言宽高比；删除失效的列表时间列 tooltip 单测。
- 验收与安装版：所有者 2026-12-27 实机验收通过（含补齐所见即所得光标落点字号自适应）；`cargo build --release -p aimio --locked --offline`（3m46s）→ `ISCC.exe installer\aimio-md.iss`（4.16s）→ `dist\aimio-md-0.1.0-setup.exe` 8,384,761 B（0.1.0 未升）。

## 风险 / 待留意

- 多 pass 与装饰层：共享高亮/装饰块必须**始终声明节点**（只变内容/位置，不条件增删节点），否则同帧多 pass 会吞掉 `transition::poll` 的按压意图；装饰 canvas 加 `pointer_events_none()`，避免抢指针。
- 菜单高亮坐标：`lit_y = row.rect().y - panel.rect().y`（不要再减 `PANEL_PAD`，绝对定位原点就是面板 border box 顶/左）；高亮块 `left(PANEL_PAD)`、`top(y+1)`、高 `ROW_HEIGHT-2`。
- 源码编辑器 `cell = metrics.cell`（不能用 `on_pixel_grid` 取整，否则逐字累计漂移导致光标压字）；文字/行号 y 加 `ViewMetrics.text_dy`，光标竖条 `caret_h=glyph_line` 居中。
- 光标闪烁相位存 `ui.local_mut`（`source-caret-blink` / `richtext-caret-blink`）；目标变化或重新聚焦重置，`request_repaint_after` 按相位算。`source_editor.focused` 每帧开头清零，绘制期仍用 `editor_was_focused`。富文本光标高度必须在核心 `query::caret_font_size` 按落点 span 字号取（不要再固定用正文 `style.typo.body.size`），并用 `richtext-caret-h` 弹簧过渡；`paint_caret` 的 `shown` 为 `(x, y, h)`，`ime_caret` 仍用即时 `anchor`。
- 悬停气泡政策：仅图标按钮/链接悬停气泡/查找条提示保留；纯文本、截断文本、下拉触发器与选项一律不挂 `.tooltip`（不要再恢复 `truncated_text_keeps_full_tooltip`）。
- `settings/mod.rs` 曾接近 600 行硬上限（当前约 540）；新增代码前先看行数，按 `nav.rs` 方式拆子模块。
- 全量并行偶发失败：`src` 下 `source_editor` 光标/并行加载类测试偶发单跑通过（见 roadmap §3.1）；`gallery_breadcrumb_back_plays_exit_transition` 并行偶发 1254px 超阈（单跑通过）；新增/改动时先复跑确认。
