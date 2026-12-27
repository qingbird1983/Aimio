# Q-220 交互与视觉反馈修复（悬停气泡 / 光标 / 菜单高亮 / 侧栏图标 / 根目录菜单）

- 何时读：修悬停提示范围、编辑器光标与闪烁、菜单/列表/目录高亮游动、根视图显示菜单时。
- 状态：已验收（2026-12-27）；安装版已重建（`dist\aimio-md-0.1.0-setup.exe` 8,384,761 B，0.1.0 未升）。
- 关联：[component-standards](../ui/component-standards.md) · [motion-standards](../ui/motion-standards.md) · [typography](../ui/typography.md)

## 目标

1. 悬停气泡只保留图标按钮与特殊说明（链接悬停气泡、查找条提示等）；侧栏/文件树/资料库列表页/大纲/面包屑/设置页文本与下拉项取消 tooltip。
2. 编辑器光标缩短到字高并在行内居中；闪烁从光标位移/输入重新计时，游走用更快弹簧。
3. 菜单面板高亮块与文本上下居中（高亮 28 高、上下各留 1，水平对齐内容列）。
4. 高亮游走补齐：设置页「启动时打开」下拉、翻译页免费源/模型商下拉、资料库列表行悬停、目录面板当前项。
5. 源码页文字在高亮行内垂直居中；源码测量用真实字体 cell，消除光标压字。
6. 侧栏展开/收起图标外框 18×14 改 16×14。
7. 资料库根目录宫格/列表显示菜单隐藏「文件夹优先」「仅此文件夹」及子菜单（仅工作区内容层显示）。

## 交付形态

- `crates/aimio-app` 各视图/组件修改 + 规范与守卫同步；自验：`cargo fmt`、`cargo clippy`、相关单测/布局测试、`cargo test --workspace`。

## 边界

- 不改菜单/下拉的点击、键盘与 aria 语义；不新增依赖；0.1.0 版本不升；安装版待验收后重建。

## 实现要点

- 悬停气泡：移除侧栏/文件树、列表行、目录条目、面包屑（宫格与文档顶栏）、设置页说明/状态/路径/模型/供应商/快捷键与自研下拉触发器/选项的 `tooltip`；保留图标按钮与链接悬停气泡、查找条 `+` 提示。移除 `truncated_text_keeps_full_tooltip` 守卫并同步组件/布局规范。
- 编辑器光标：富文本 `caret_anchor` 用核心 `query::caret_font_size` 取落点文字字号（标题/正文/代码各自字号，空行回退正文字号）乘 1.25 取字高并在行盒内居中；高度也走 `richtext-caret-h` 弹簧随游走过渡。源码光标取字高、文字/行号按 `ViewMetrics.text_dy` 居中；两处光标游走用 `motion::caret_spring()`（临界阻尼、频率 45）；光标目标变化或重新聚焦时重置闪烁相位，游走期间保持可见。
- 菜单高亮：`MenuPanelWidget` 高亮块高 28、上下各留 1、左对齐内容列（`PANEL_PAD`）；`menu_system` `lit_y` 以面板顶部为原点（不再多减 4px 内边距）。
- 游走覆盖：「启动时打开」下拉改标准菜单项（自动获共享游走高亮与键盘导航）；品牌 logo 下拉用共享高亮块（25ms 级弹簧追踪上一帧悬停行）；列表行悬停与目录面板当前项改共享高亮块（内容坐标、`pointer_events_none`、始终声明节点避免同帧布局 pass）。
- 源码页测量：`ViewMetrics.cell` 改用字体真实 `metrics.cell`（不再按物理像素取整），消除逐字累计漂移导致的光标压字。
- 侧栏开关图标框 `half_w` 9→8（16×14）。
- 资料库根视图显示菜单按 `ActiveSurface::LibraryRoots` 判空目录语义，根视图隐藏「文件夹优先」「仅此文件夹」及子菜单；进入工作区恢复。

## 自验（2026-12-27）

- 新增/更新测试：`roots_display_menu_hides_folder_scope_items`、`provider_dropdown_selects_option_with_glide_highlight`、`list_row_hover_highlight_glides_between_rows`、`aimio-markdown::m3_editing_flow::caret_font_size_follows_the_text_at_the_caret`；`layout::settings_startup_select_lists_home_and_library` 改按标准 `MenuItem` 查找；`ui::buttons` 侧栏开关测试改 2× 缩放断言 16×14 宽高比；移除失效的列表时间列 tooltip 单测。
- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全量 `cargo test --workspace --locked --offline --no-fail-fast` 1259 passed / 0 failed / 1 ignored（`target\test-out-q220.txt`）；`check-size` 通过（既有 2 项提醒）；`check-secrets` 通过（380 文件）。
- 所有者 2026-12-27 实机验收通过（含补齐所见即所得光标按落点文字属性自适应高度）；安装版重建：`cargo build --release -p aimio --locked --offline`（3m46s）→ `ISCC.exe installer\aimio-md.iss`（4.16s）→ `dist\aimio-md-0.1.0-setup.exe` 8,384,761 B（`target\release\aimio-md.exe` 22,093,312 B，0.1.0 未升）。
