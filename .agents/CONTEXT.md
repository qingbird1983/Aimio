# 会话交接接口

- 更新：2026-12-23 · 会话主题：**cpui 官方对齐重构 R1~R4（进行中）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- 所有者已确认按官方默认实现重构 R1~R6（接受视觉偏差），见 `docs/design/research/32-cpui-official-syntax-audit.md`。
- **R1 已提交 `6676855`**：按钮/图标/分段/菜单改官方薄包装；`nav_row` 改 `sidebar_item`；删自造菜单面板/行与死代码。
- **R2 已提交 `cfe64b3` + `a3330af`**：窗口按钮官方图标按钮 + `maximize_button`；文档/宫格面包屑 `ui.breadcrumb`；
  侧栏 `ui.resizable`（删自造 grab/hover）；侧栏树行改官方基础控件组合 + `animate_with` 折叠（删 canvas 手绘整行）；
  侧栏/树颜色对齐官方 `theme.muted`/`theme.background`。
- **R3 已提交 `3d16f31` + `6b51a32`**：
  - 文件对话框回官方 `show_file_dialog`/`file_dialog_outcome`，删 `rfd` 及传递依赖；ADR-0022 取代 ADR-0012。
  - 快速打开弹层：官方 `overlay` + `ui.list`/`scroll_to_row` + `rich_text` 高亮（删手算滚动/淡入时钟/手绘行）。
  - 删除确认改 `ui.alert_dialog`（官方遮罩不关闭，Esc/取消关闭）；lightbox 官方 `overlay`/`theme.scrim`/按钮/`pinch_on`/`grab`。
  - 选区工具栏/斜杠菜单/行内编辑遮罩改官方 overlay 响应；`popup_list` 行改官方控件组合。
- **R4 已提交 `9b18551`（部分）**：设置页「高级设置」「该服务的模型」改 `ui.collapsible`（删高度状态/`fold_vertical` 调用）；
  列表视图改官方 `ui.list` 虚拟化（删手写窗口化/滚动与 `hover_shown`）；宫格卡片姿态弹簧改官方 `ui.spring_with`/`snap_spring`；
  删 `hover_shown`/`hover_commit`。
- 本轮未完成（下一轮继续）：
  - **R4 转场**：`gallery/transition.rs` + `gallery/snapshot.rs` + `paint_layer.rs`/`App::paint` 仍是离屏快照双位图；
    所有者确认删自造快照、改官方淡入淡出（`ui.reveal`/`animate`/`ui.image`），涉及 `transition_tests.rs`、
    `settings_transition_tests.rs`、`layout` 转场测试与 `list_tests` 适配。
  - **R5**：编辑页 IME/按键 `ime_on`/`key_pressed_on`；`ui/motion` 仍留 `Presence`/`Spring`/`fold_vertical`/`hover`/`quick_seconds`
    （settings nav、outline、transition `spring_curve` 仍用）；`home.rs` 仍用 `truncate_text` 手绘；`settings_editor_models`
    已添加模型参数面板改直接展开（未用 collapsible，标题行含开关/移除按钮）。
  - **R6**：死代码清理、文档同步（视觉规范/roadmap）、`cargo fmt`/`clippy`、最终 `shot` 目测、所有者验收后重建安装版。
- 之前已验收：Q-196（提交 `20370b3`/`1096a9d`，安装版 `dist\aimio-md-0.1.0-setup.exe` 8,032,853 B 2026-12-23 20:30）；
  Q-195 目录栏（`7c6b1d5`/`7d2e2c0`）。

## 证据 / 门禁

- 本轮每次提交前：`cargo test --workspace --locked` 全通过；Git Bash 版 `scripts/check-size` / `scripts/check-secrets` 通过
  （check-size 仅既有 briefs/tmp 两提醒）。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 本轮**未跑**，下一轮需跑。
- 安装版本轮**未重建**（等 R1~R6 完成并所有者验收后按约定重建）。
- 实机截图 `shot` 本轮**未跑**（需在 R4/R5 完成后做）。

## 下一步

1. 继续 R4 转场：读 `gallery/transition.rs`、`gallery/snapshot.rs`、`paint_layer.rs`、`App::paint` 与相关测试；
   改官方淡入淡出（删除 `custom_area` 位图直通/双位图快照），同步重写/精简转场测试，跑全量。
2. 继续 R5：`editor/view/input.rs`、`richtext/input.rs` 改 `key_pressed_on`/`ime_on`/`p.ime()`；删除
   `ui/motion/{presence,spring}.rs`、`fold_vertical`、`hover`、`quick_seconds`、`outline.rs`/`settings/mod.rs` 的 `Presence`
   （改 `ui.animate_with`）；`home.rs` 手绘截断改官方 `.truncate()` 或保留并记录。
3. R6：清理剩余自造/死代码；修订 visual-baseline/roadmap/CHANGELOG；`cargo fmt` + `clippy -D warnings` + 全量测试 +
   `scripts/check-size`/`check-secrets`；`shot` 目测；所有者验收后 `cargo build --release -p aimio --locked` +
   `ISCC.exe installer\aimio-md.iss` 重建安装版（不升版本号）。
4. 其余按 roadmap §3 backlog 排期；遗留边界（ADR-0021）：SVG 按显示宽度/2× 光栅（lightbox 3× 可能略糊）、
   `@media` 按亮色、CSS `@font-face` 不加载（未知字体回退无衬线 UI 字体）。

## 风险 / 待留意

- 官方菜单 `.checked()` 为 toggle 且不关闭；单选项仅选中时 `.checked(true)`。`context_menu`/`dropdown_menu` 测试点击前
  需 hover/move_to + settle；官方容器点击响应需放在带 `.hover`/`children_with_response` 的内层盒（外层子文本不拦截命中）。
- 官方 `button` `icon_only` 强制正方形；官方 `alert_dialog` 遮罩点击不关闭（测试已适配取消按钮）。
- 侧栏 `ui.resizable` 把手占 5px（应用层 `sidebar_width` 含把手）；树行/列表行用透明满行 canvas 暴露无障碍节点。
- 转场改造会触及大量依赖快照位图的测试（`transition_tests`/`settings_transition_tests`/`layout`），需逐条改为淡入断言。
- `resvg 0.49` 依赖闭包较大已登记；本机 plinth 当前 GPL-3.0-or-later 只读思路禁止复制。
- 注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。
