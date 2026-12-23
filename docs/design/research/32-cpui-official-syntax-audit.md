# 32-cpui 官方语法对齐全面排查（UI 层从头核对）

- 状态：待所有者确认（本轮只出报告，不改代码）
- 日期：2026-12-23
- 关联：[guide](../../../.agents/skills/cpui-docs/references/docs/zh-CN/guide.md) · [layout](../../../.agents/skills/cpui-docs/references/docs/zh-CN/layout.md) · [widgets](../../../.agents/skills/cpui-docs/references/docs/zh-CN/widgets.md) · [theming](../../../.agents/skills/cpui-docs/references/docs/zh-CN/theming.md) · [design](../../../.agents/skills/cpui-docs/references/docs/zh-CN/design.md) · [performance](../../../.agents/skills/cpui-docs/references/docs/zh-CN/performance.md) · [accessibility](../../../.agents/skills/cpui-docs/references/docs/zh-CN/accessibility.md) · [22-cpui 官方优先对齐调研](22-cpui-official-alignment.md) · [visual-baseline](../ui/visual-baseline.md) · [roadmap](../roadmap/00-roadmap.md)
- 何时读：准备重构 `aimio-app` 的任何 UI 代码、删除自造组件、改窗口壳/菜单/弹层/动效/主题 token 之前；评审“是否按官方语法实现”时

## 1. 结论摘要

1. **入口骨架基本正确**：`cpui::App` 的 `ui`/`paint`/`update`/`close_requested`、`Options` 的尺寸/主题/外观/语言/字体/键位/图标、`cpui::actions!` + `Keymap` + `ui.action()`、`std::thread + mpsc + ui.waker()`、`ui.set_title`、`ui.toast`、`ui.resizable`（分栏）、`ui.dialog`（重命名/删除/模型编辑）、`ui.canvas(...).ime()`（编辑画布）、`FontSet::add` 文档字体栈、`ui.scroll` 滚动容器，都是官方写法。
2. **组件层严重脱节**：`crates/aimio-app/src/ui/` 下有一整套“自研替代官方”的组件——`buttons.rs`、`icons.rs`、`segmented.rs`、`menu_system.rs`/`menu_panel.rs`/`menu_row.rs`、`motion/`（`Presence`/`Spring`）以及 `components.rs` 的 `hover_shown`/`hover_commit`/`nav_row`/`icon_select`/`card`/`setting_row`。文件头注释多处直写“自研，替代 cpui 的 xxx”。这些正是所有者说的“官方有实现方式，我们自造了更复杂的甚至更差的方式”。
3. **官方文档里明确推荐、但当前绕开的机制**：
   - 按钮：官方 `ui.button(text).icon(...).icon_only().ghost()/small()/large()/.tooltip(...)`，自带焦点环、Enter/Space 激活、读屏角色、禁用变淡、悬停过渡；项目自绘 canvas 按钮 + 手写键盘/aria/悬停（`ui/buttons.rs`）。
   - 图标：官方 `ui.icon(IconName)`、`button.icon(IconName)`、`Painter::icon(IconName, Rect, Color)`；项目重写了 `ui/icons.rs`（1.25px 笔画封顶、自绘 More 三点、自绘侧栏开关三角）。
   - 分段控件：官方 `ui.segmented(&mut v).aria_label(...).w_fill().children(|g| g.item(...))`；项目自造 468 行 `ui/segmented.rs`。
   - 菜单/下拉/右键菜单：官方 `ui.dropdown_menu(&trigger)`、`ui.context_menu(&target)`、`ui.popover(&trigger)`、`ui.menu_item(...).icon(...).shortcut(...).checked(...).danger().action(...)`、`ui.submenu(...)`、`ui.menu_separator()`、`ui.menu_label(...)`；项目自造约 870 行 `menu_system/menu_panel/menu_row`，外加全屏透明遮罩、手动 `menu_align`、自造子菜单/键盘/焦点归还。
   - 浮层/弹层：官方 `ui.overlay(Place)`、`ui.overlay_for(&response, Place)`、`ui.popover`、`ui.hover_card`、`ui.reveal(key, open)`、`ui.dialog/alert_dialog/drawer/sheet/floating_panel`；项目在 `quick_open`、`lightbox`、`richtext/{blocks,inline_edit,popup_list,selection_toolbar,slash_menu}`、`menu_system` 共 10 处手写 `ui.overlay` 位置/遮罩/淡入。
   - 悬停/按下/焦点反馈：官方容器 `.hover(|s| ...)`、`.active(|s| ...)`、`.focus_within(|s| ...)`、`children_with_response`（layout §3「交互状态」：指针位于容器内组件上也视为位于容器上）；项目用 `hover_shown`/`hover_commit` 存 `ui.local` + 手动 `request_repaint`，注释误以为“普通容器 hot 变化不会自动重绘”。
   - 动效：官方 `ui.animate(key, target)`、`ui.animate_with(key, target, Motion)`、`ui.spring/spring_with`、`ui.reveal`、`MotionEffect`；项目自造 `Presence` 状态机、`Spring` 物理积分、`fold_vertical`、`scroll_motion`、`OutlineFollow`、`quick_open` 淡入时钟、转场时钟。
   - 导航：官方 `ui.sidebar_item(&mut current, value, text).icon(...)`、`ui.sidebar_label(...)`、`ui.tree(&mut selected).expanded(&mut set)`、`ui.breadcrumb()`（`item`/`current`）；项目自造 `nav_row` canvas、侧栏树自绘行、面包屑自造行 + 自管 hover。
   - 拖宽：官方 `ui.resizable(&mut width).min().max().first().second()`；项目分栏用了官方（`workspace/panes.rs:72`），但主侧栏拖宽在 `shell/title_bar.rs:205-235` 自造 grab + 悬停缓存 + 手动宽度计算。
   - 列表/表格：官方 `ui.list(n).row_height/estimated_row_height/row_key/scroll_to_row/scroll_smooth`、`ui.table(&columns, n).sortable/sort/selected/column_widths/show`；项目侧栏树已用 `ui.list`（好），但 `gallery/list.rs:105-142` 手算 start/end 窗口化 + `ui.scroll`，`gallery/mod.rs` 手写二维槽位布局，`shell/quick_open.rs` 自造滚动目标计算。
   - 文件对话框：官方 `ui.show_file_dialog(key, FileDialog::open_file()/open_folder()/save_file()...)` + `ui.file_dialog_result/file_dialog_outcome`；项目用 `rfd` 自造线程对话框（`shell/dialogs.rs`，ADR-0012）。
   - 折叠：官方 `ui.collapsible(title).open(&mut open).children(...)`、`ui.accordion(...)`；项目自造 `fold_vertical`（`ui/motion/mod.rs:80-114`）。
   - 图片缩放：官方 `ui.pinch_on(&response)`（widgets §3）；`preview/lightbox.rs` 手写滚轮 `exp` 缩放。
4. **主题/token 层**：`app_theme` 用 `Theme::light()/dark()` + `with_font_size` + 字段覆盖是官方允许的（theming §5.2）；但 `ui/tokens.rs` 另造 `SPACE_1..4`、`nav_fill`、`row_fills`、`ICON_SM/MD` 等与 `theme.spacing` 并行的刻度，源码里大量 `.text_size(11/13/15/20)`、`Color::hex(...)`、`.shadow(16, 4, ...)` 裸值，违反 theming §3/§4「从主题取值、用 `Color::mix`、具名方法」。
5. **无障碍/键盘**：官方组件自带 Role/aria/焦点环/键盘；自绘部分（侧栏树行、宫格卡片、主页行、快捷打开行、文档内命中层）大量只有 `aria_role`/`aria_label`，没有 `.focusable()`/`.keys()`/`key_pressed_on` 或手写假 `ButtonResponse`（`ui/buttons.rs`），键盘不可达或语义不完整（accessibility 篇 + widgets §5）。
6. **自绘合理但语法要收口的部分**：Markdown 文档的 `Scene` → `canvas`/`Painter` 排版（官方 widgets §3 明确允许自绘；`rich_text` 不支持文档级块排版）、公式/Mermaid 矢量、宫格纸张/文件夹造型、图片 lightbox 渲染、缩略图。这些保留自绘，但交互/动效/浮层/按钮/无障碍必须改用官方机制（§5.7、§5.8）。

> 按所有者 2026-12-23 追加口径：**严格对齐官方文档及示例语法，允许重构后界面与现状有少许偏差**。因此本报告把“为保持原版像素观感而自造”的项也归入应改清单；视觉基准文档需同步修订（§5.8）。

## 2. 排查方法

- 通读打包官方中文文档：`guide`、`layout`、`widgets`、`theming`、`design`、`performance`、`accessibility`。
- 对照快照源码 `third_party/cpui/crates/cpui/src/`（0.4.3）核对公开 API：`ui/{button,segmented,sidebar,tree,breadcrumb,menu,menu_bar,popup,popup_button,select,table,list,scroll,canvas,feedback,icon,collapsible,toast,resizable}.rs`、`file_dialog.rs`、`platform/windows/file_dialog.rs`、`style.rs`。
- 逐文件读 `crates/aimio-app/src/`（入口层、`ui/`、`shell/`、`workspace/`、`gallery/`、`settings/`、`translate/`、`preview/`、`richtext/`、`editor/`、`md_base/`、`paint_layer.rs`），grep 官方 API 分布：`ui.canvas` 24 处、`ui.overlay` 10 处、`ui.popover/context_menu/alert_dialog/menu_bar/menu/list/table/tabs/badge/slider/icon/select` 多为 0。

## 3. 已符合官方、应保留的写法（基线）

| 项 | 位置 | 官方依据 |
|---|---|---|
| `App` 实现 + `Options`（尺寸/最小尺寸/居中/主题/外观/语言/字体/键位/图标/app_id） | `boot.rs:57-90` | guide §2、§10；theming §1/§6 |
| 自绘标题栏 `Options::decorations(false)` + `.drag_window()` | `boot.rs:63`、`title_bar.rs:299` | guide §10（Windows 保留边缘缩放） |
| 动作体系 `cpui::actions!` + `Keymap` + `ui.action()` + `ui.set_keymap` | `shortcuts_defs.rs:3-55`、`shortcuts.rs:85-110,113-264,279-311` | guide §10「动作和键位」 |
| 后台线程 + `mpsc` + `ui.waker()` + `App::update` 收消息 | `app.rs:409-414`、`single_instance.rs:69-88`、`md_base/remote.rs` 等 | guide §8、§10「不开窗口运行」 |
| 对话框 `ui.dialog(key)`/`open_dialog`/`close_dialog`/`dialog_dismissed`（重命名/移动/删除/模型编辑） | `shell/prompts.rs:41-165`、`settings/settings_editor.rs:256-489`、`workspace/document.rs` | guide §7；popup.rs |
| Toast `ui.toast(msg).key(...).duration(...)` + `set_toast_position` | `shell/notice.rs:12-17`、`app.rs:422` | guide §7；toast.rs |
| 分栏 `ui.resizable(&mut pane).size_second().min().max().first().second()` | `workspace/panes.rs:70-82` | layout §9 |
| 侧栏列表 `ui.list(n).estimated_row_height(...).fill().row_key(...)` + `scroll_to_row` | `workspace/sidebar/tree.rs:175-180,276` | layout §6；performance「大型界面」 |
| 编辑画布 `ui.canvas(...).ime().aria_role(MultilineTextInput).aria_label/aria_value` + `ui.ime_on` + `p.ime_caret` | `richtext/mod.rs:430-462`、`editor/view/mod.rs:128-134`、`richtext/overlay.rs:63` | widgets §6；canvas.rs |
| 文档字体栈 `FontSet::add(FontStack::proportional(...))` + `FontKind::Custom` | `preview/fonts.rs:47-72` | theming §6.1 |
| 主题自定义 `Theme { ..base }` + `with_font_size` + `ui.set_appearance`/`set_themes` | `ui/tokens.rs:57-87`、`settings/mod.rs:338-359` | theming §5.1-5.3 |
| 滚动容器 `ui.scroll()` + `scroll_offset`/`scroll_metrics`/`set_scroll_offset`/`scroll_viewport` | `workspace/reading_base`、`workspace/outline.rs:272`、`richtext/mod.rs:423` | layout §6 |
| 测试用官方 `cpui-test`（`Harness`/`Setup`/`Role`）与 `cpui::Offscreen`/`Context` | 各 `tests*`、`examples/shot.rs` | testing 篇；guide §11 |
| `ui.text_input`/`ui.button`/`ui.switch`/`ui.checkbox`/`ui.select`/`ui.empty` 部分页面 | `settings/*`、`editor/find_replace.rs`、`shell/more_menu.rs` 等 | guide §5 |

## 4. 问题总表（按优先级）

| 编号 | 级别 | 现状（证据） | 官方正确写法 / 依据 | 重构方向 |
|---|---|---|---|---|
| A1 | P0 | `ui/buttons.rs` 自研 `icon_button`/`toolbar_button`/`sidebar_toggle_button`/`ButtonResponse`，canvas 自绘悬停、手写 Enter/Space、手写 Role/tooltip；`ui/icons.rs` 重写图标绘制（1.25px 封顶、自绘 More 三点、自绘侧栏开关） | `ui.button("").icon(IconName::X).icon_only().ghost().small()/medium/large`（button.rs 自带 `.tooltip`/`.disabled`/`.aria_label`/焦点环/键盘激活/过渡）；`ui.icon(IconName)`；`Painter::icon`；图标名 `Sidebar`/`SidebarCollapsed`/`More` 均存在（cpui-icons） | 删除 `buttons.rs`/`icons.rs`，调用点换官方 `button`/`icon`/`Painter::icon`；接受笔画与 More 点几何变化 |
| A2 | P0 | `ui/segmented.rs` 468 行自造轨道/分段/键盘/aria；调用点 `settings/mod.rs:325/371/396`、`settings/reading.rs`、`settings_proxy.rs`、`settings_translation.rs`、`shell/more_menu.rs:109` | `ui.segmented(&mut value).aria_label(...).w_fill().children(|g| { g.item(v, "…"); g.item(v2, "…").disabled(true); })`；官方支持 `.small()/.large()/.icon()/.icon_only()/.badge()/.hidden()` | 删除 `ui/segmented.rs`，调用点换官方；disabled 用 `Element::disabled` |
| A3 | P0 | `ui/menu_system.rs`(539)+`menu_panel.rs`(186)+`menu_row.rs`(144) 自造菜单/子菜单/键盘/焦点/全屏遮罩/`menu_align`；调用点 16 个文件（`shell/menu.rs`、`more_menu.rs`、`gallery/display_menu.rs`、`gallery/mod.rs`、`gallery/card/mod.rs`、`gallery/list.rs`、`gallery/grid.rs`、`gallery/snapshot.rs`、`settings/settings_provider.rs`、`ui/components.rs`、`ui/provider_select.rs`、`workspace/sidebar/tree.rs`、`richtext/context_menu.rs`、`editor/view/mod.rs`、`app.rs`） | `ui.dropdown_menu(&trigger).children(|ui| { ui.menu_item("…").icon(...).shortcut(...).checked(...).danger().action(Action::X); ui.menu_separator(); ui.submenu("…").children(...); })`；`ui.context_menu(&target).children(...)`；自定义内容（页宽分段、带 logo 下拉）用 `ui.popover(&trigger).side(Side::Bottom).align(...).children(...)` + `menu_item`；菜单位置/外部关闭/Esc/焦点归还/子菜单由官方处理 | 删除 `menu_system/menu_panel/menu_row` 与 `app.menu`/`MenuSystem` 字段；菜单定义改为闭包声明；条目绑定官方 `Action`（自动显示快捷键、停用同步）；`MenuEntry.shortcut` 自造文本删除 |
| A4 | P0 | `ui/components.rs` `hover_shown`/`hover_commit`（`ui.local` + 手动 `request_repaint`）用于 `title_bar.rs`、`gallery/breadcrumb.rs`、`gallery/list.rs`、`gallery/card/mod.rs`、`preview/lightbox.rs`、`ui/provider_select.rs`、`ui/components.rs`；`title_bar.rs:126-141` 注释称“普通容器 hot 变化不会自动重绘” | 官方容器 `.hover(|s| ...)`、`.active(|s| ...)`、`.focus_within(|s| ...)`、`.children_with_response`（layout §3「交互状态」：子控件悬停也视为容器悬停；变化按 `theme.motion` 过渡并自动重绘）；`Style::item(&t, lit)` 为内置行样式（style.rs）；`ui.animate/spring` 自动驱动重绘 | 删除 `hover_shown`/`hover_commit`；自绘/容器统一用官方 hover/active/focus_within 或 `Style::item`；移除对应 `request_repaint` 补帧 |
| A5 | P0 | `shell/dialogs.rs` + `Cargo.toml` `rfd`：自造线程文件对话框 + mock 钩子 + `Dialogs` 状态；`boot.rs:401-402` 注入 mock；ADR-0012 依据旧调研（research/22 §3.2） | `ui.show_file_dialog("open", FileDialog::open_file().title(...).filter("Markdown", &["md","markdown"]))`、`FileDialog::open_folder()`、`FileDialog::save_file().file_name(name)`；结果 `ui.file_dialog_result(key)` / `ui.file_dialog_outcome(key)`（file_dialog.rs；guide §10） | 生产改官方 `FileDialog`；删 `rfd` 依赖与 `Dialogs`（测试改用注入/官方离屏行为或保留薄测试适配）；**与 ADR-0012/research/22 冲突，需确认**（官方 Windows 实现是传统对话框，按新口径接受） |
| A6 | P0 | `shell/title_bar.rs:205-235` 自造侧栏拖宽 grab/hover/宽度计算；`title_bar.rs:515-547` 自造窗口控制按钮（`hover_shown` + canvas 图标）；无 `maximize_button`/`show_window_menu`/`window_focused` | 侧栏用 `ui.resizable(&mut app.sidebar_width).min(240).max(800).first(...).second(...)`（layout §9）；窗口按钮 `ui.button("").icon(IconName::Minus/WindowMaximize/Shrink/Close).icon_only().ghost()`，最大化按钮 `.maximize_button()`（Windows 11 贴靠布局），关闭危险色；顶栏空白 `.drag_window()`；右键空白 `ui.show_window_menu(x, y)`；未激活用 `ui.window_focused()` 变淡（guide §10） | 用官方 `resizable` 替换侧栏拖宽；窗口按钮改官方 `button` + `maximize_button`/`show_window_menu`/`window_focused` |
| A7 | P0 | `workspace/sidebar/tree.rs` + `paint.rs` 自绘树行 canvas、手写截断 `truncate_text`、自造 `Presence` 展开动画；行 canvas 无 `.focusable()`/`.keys()`（仅 `aria_role(TreeItem)`）；`ui/components.rs:146-200` `nav_row` canvas 手写键盘/Role | `ui.tree(&mut selected).expanded(&mut expanded).children(|tree| tree.item(id, "…").icon(...).default_open(true).children(...))`（tree.rs 支持选择/展开绑定、键盘/读屏/虚拟化）；`ui.sidebar_item(&mut current, value, text).icon(...)`（sidebar.rs 自带 hover/选中动画/焦点/读屏 current page）；文本截断用 `.truncate()` | 评估 `ui.tree` 承载侧栏（分组头/行尾 +/右键菜单用组合或 `tree.item(...).ui()` 自定义）；导航行改 `ui.sidebar_item`；折叠动画改 `ui.collapsible`/`ui.animate_with`；删除 `truncate_text`（改用官方 `.truncate()`） |
| A8 | P0 | `ui/motion/mod.rs` `fold`/`hover`/`fold_vertical`、`presence.rs` 自造状态机、`spring.rs` 自造弹簧积分；`gallery/motion.rs` `CardSpring`；`workspace/scroll_motion.rs`/`outline.rs:307-374` `OutlineFollow` 手写插值；`shell/quick_open.rs:167-182` 手写淡入；`gallery/transition.rs` 手写转场时钟 | `ui.animate(key, target)` / `ui.animate_with(key, target, Motion::new(sec).cubic_bezier(...))`、`ui.spring/spring_with/Spring::critically_damped().frequency(...)`、`ui.reveal(key, open)`、`MotionEffect`（theming §7）；`ui.collapsible` 自带展开收起；滚动跟随 `ui.animate_with` 驱动 `ui.set_scroll_offset` 或 `scroll_to_row`（`scroll_smooth()`） | 删除 `Presence`/`Spring`/`CardSpring`/`OutlineFollow`/`fold_vertical`；统一走官方 animate/spring/reveal；卡片多弹簧姿态用多个 `ui.spring_with` 键 |
| A9 | P0 | `shell/quick_open.rs` 自造全窗遮罩 + `Place::At` 手算居中/高度 + 手写淡入 + 自造滚动目标/行绘制；`preview/lightbox.rs` 自造全窗遮罩/`overlay_button`/hover 缓存/裸色/手写滚轮缩放；`richtext/{selection_toolbar,slash_menu,inline_edit,popup_list,blocks}.rs` 自造 `ui.overlay(Place::At)` 浮层/手写行；`richtext/context_menu.rs` 用自造 menu_system | `ui.dialog(key)`/`ui.popover(&trigger)`/`ui.overlay_for(&anchor, Place)`（官方遮罩/Esc/外部关闭/焦点陷阱/窗口内钳制）；`ui.reveal(key, open)`；`ui.list` + `ui.text_input`/`ui.button`/`ui.rich_text`；`ui.pinch_on(&response)` 缩放（widgets §3）；`ui.button(...).icon_only()`；颜色用 `theme.scrim`/`theme` 语义 | quick_open 改 `ui.dialog` 或 `overlay_for` + `ui.list` + `animate`；lightbox 改 `ui.dialog`/`overlay` + `pinch_on` + 官方按钮 + 主题色；编辑页浮层保留必要锚点 `overlay`，内部改官方按钮/列表/动画；右键菜单改官方 `context_menu` |
| A10 | P0 | `gallery/list.rs:105-142` 手算 `first/visible/start/end` 窗口化 + `ui.scroll`；`gallery/mod.rs:149-310` 手写二维网格槽位/滚动（已用 `ui.scroll`）；`gallery/display_menu.rs` 用自造菜单；`gallery/breadcrumb.rs` + `title_bar.rs:366-466` 自造面包屑 + hover 缓存 | 列表用 `ui.table(&columns, n).row_height/ sortable/ sort/ selected/ show(|row, i| ...)` 或 `ui.list(n).row_height(48).row_key(...)`（table.rs/list.rs；layout §6）；宫格二维网格保留自定义布局但滚动/动画用官方 `scroll`/`animate`；菜单改官方；面包屑改 `ui.breadcrumb().children(|p| { p.item("…").clicked(); p.current("…"); })`（breadcrumb.rs 自带导航 landmark/current page/换行） | 列表视图优先 `ui.table`（表头/列宽/排序/虚拟化官方化）；宫格保留自绘卡片但删除自造滚动/转场状态；面包屑统一官方 |
| A11 | P0 | `richtext/mod.rs:247` 与 `richtext/input.rs:384`、`editor/view/input.rs:239`：`ui.canvas().ime()` 后却读 `ui.input().preedit` 与 `ui.input().keys` 原始输入 | widgets §6：`.ime()` 后提交文本用 `ui.ime_on(&response)`，组合文本绘制用 `p.ime()`/`ime.preedit()`，编辑键用 `ui.key_pressed_on(&response, Key::X)`（`.ime()` 已自动 union `KeySet::EDITING`）；未被处理的键不应绕过组件派发 | 输入处理改 `ui.key_pressed_on`（Backspace/Delete/Enter/Tab/方向键/Home/End/Undo/Redo/Copy/Cut/SelectAll 等）；预编辑改 `ui.ime_on`/`p.ime()`；保留必要 `ui.take_key(Tab/Escape)` |
| A12 | P1 | `settings/mod.rs` 自造 `nav_row` 导航 + `card`/`setting_row`/`group_label`（`ui/components.rs:202-256`）+ `icon_select`（`ui/components.rs:48-124`）+ `segmented`；`settings/settings_editor.rs:392` 与 `settings_editor_models.rs` 用自造 `fold_vertical`；`settings/settings_provider.rs` 用自造菜单/card | `ui.sidebar_item`/`sidebar_label` 导航；`ui.card()`（主题内边距/圆角/阴影/边框，theming §4）；`ui.field`/`form` 表单；`ui.select`/`ui.popover`+`menu_item`（带 logo 用 `button.icon(&bitmap)` + `popover`）；`ui.collapsible(title).open(&mut open)`（collapsible.rs）；`ui.dialog` 已是官方（宽度固定 512，按新口径可接受，或换 `sheet`/`floating_panel`） | 设置页导航/卡片/折叠/下拉全部换官方；`setting_row` 可保留为函数组合官方 `row`/`text`/`theme.spacing`（不自造视觉常量） |
| A13 | P1 | `ui/tokens.rs` 自造 `SPACE_1..4`、`ICON_SM/MD`、`nav_fill`、`row_fills`、`SETTINGS_*`；大量 `.text_size(11/13/15/20)`、`Color::hex(...)`、`.shadow(16, 4, ...)`（`shell/quick_open.rs:267`、`ui/menu_panel.rs:89`、`richtext/inline_edit.rs:387`、`popup_list.rs:87`、`selection_toolbar.rs:250`、`gallery/card/mod.rs:341`、`preview/lightbox.rs`、`editor/find_replace.rs:17`） | theming §2-§4：颜色用主题语义字段与 `Color::mix`；文字用 `.text_sm()`/`.muted()`/`ui.heading`/`ui.title`/`theme.font_size*`；圆角 `.rounded_md/lg`；阴影 `.shadow_sm/md/lg`；间距用 `theme.spacing` 倍数（`layout` §3） | 删除并行刻度；裸值集中改主题/语义方法；仅保留文档阅读区 `document_theme`（ArcMD 色板）作为文档视觉常量并注明边界 |
| A14 | P1 | `workspace/outline.rs:121-179` 自绘悬浮阴影 canvas、自造 `Presence` 宽度动画、手写 `OutlineFollow` 滚动插值；条目用自造 `row + children_with_response`；`settings/mod.rs` 同样自造 Presence | `ui.animate_with`/`ui.reveal`/`ui.spring_with`；悬浮面板可考虑 `ui.popover`/`ui.floating_panel`（但页边停靠形态可保留自定义布局）；条目用 `ui.sidebar_item`/`ui.button(...).ghost()`；官方 `.shadow_lg()`（若圆角残影仍在，登记上游候选/接受偏差）；滚动跟随 `ui.scroll_into_view` 或 `animate_with` + `set_scroll_offset` | 保留目录面板布局形态，删除自造阴影/状态机/插值；条目与阴影用官方 |
| A15 | P1 | `gallery/transition.rs` 599 行自造快照转场 + `custom_area` + `App::paint` 位图直通（`paint_layer.rs`），手写弹簧曲线/阶段/透明度；`gallery/snapshot.rs` 离屏捕获 | 官方 `ui.image(&bitmap)` 直接显示 `Bitmap`；容器 `.opacity`/`.scale`/`.translate` + `ui.animate_with`；`ui.reveal` 淡入淡出；`App::paint` 仅用于 `custom_area`（guide §9） | 若保留快照：用 `ui.image` + 官方动画替换 `custom_area`/`App::paint` 直通；更简方案：删快照转场，用 `ui.reveal`/`animate_with` 淡入淡出（视觉偏差可接受） |
| A16 | P1 | `gallery/card/mod.rs` 自绘卡片（合理）但几何包含判定 hover（`ui.pointer()+rect.contains`）绕开 `Response::hovered()`、`ui.local` + `CardSpring` 物理积分、自造 `CardSpring`；`gallery/card/paper.rs`/`folder.rs` 裸 `Color::hex` | widgets §3 自绘允许；交互用官方容器 `.hover/.active`（子控件悬停也视为容器悬停，正好解决注释里说的按钮振荡）+ `children_with_response`；动效用 `ui.spring_with`；按钮用 `ui.button(...).icon_only()`；颜色用主题 | 保留卡片造型绘制；删自造 hover 判定/弹簧积分；按钮/动画/主题官方化 |
| A17 | P1 | `gallery/list.rs` 行自绘/`hover_shown`、`gallery/breadcrumb.rs` 自造面包屑、`workspace/home.rs` 自绘行（行 canvas 自绘 + 自造 aria）；`shell/quick_open.rs` 行自绘 | 官方 `ui.table`/`ui.list` + `ui.button`/`ui.rich_text`（命中高亮用片段 `.text_color(accent)`）；`ui.breadcrumb`；`ui.list` + `ui.button(...).ghost()`/`sidebar_item` 行；文本 `.truncate()` | 列表/主页/快速打开行改官方组件组合；删除自造行绘制与 `truncate_text` |
| A18 | P1 | `richtext/selection_toolbar.rs:92-129` 自造 canvas 图标按钮；`richtext/popup_list.rs`/`slash_menu.rs` 自造列表行/键盘；`richtext/blocks.rs:180` 透明 overlay 按钮；`richtext/lang_bar.rs`/`callout_bar.rs` 可能自造下拉/按钮 | 官方 `ui.button(...).icon_only().ghost().small()`（若需保持编辑器焦点，用 `tab_stop(false)` 或官方 canvas 规范补齐 `.focusable().keys().aria_*`）；`ui.list`；`ui.popover`/`ui.overlay_for`；`ui.take_key` 管理键盘 | 浮层内按钮/列表改官方组件；文档内命中层按 widgets §5 补齐无障碍/键盘（或改用官方按钮但处理焦点保持） |
| A19 | P1 | `workspace/sidebar/tree.rs` 行 canvas 无 `.focusable()`/`.keys()`；`workspace/reading_base/overlay.rs` 链接/任务/操作命中层手写 hover/active/键盘（部分用 canvas + `key_pressed_on`）；`gallery/card/mod.rs` 卡片命中层只有 aria_role/label，无键盘激活 | widgets §5：`.focusable()`、`.keys(&[...])`、`ui.key_pressed_on`、`.aria_role/.aria_label/.aria_value/.aria_range`、`Style::focus_ring`；accessibility 篇 | 自绘交互控件统一补齐焦点/键盘/aria/焦点环；或改用官方组件（优先） |
| A20 | P2 | `preview/lightbox.rs` 裸 `Color::hex(MASK/OVERLAY_FG)`、手写滚轮缩放、`overlay_button` hover 缓存；`shell/dialogs.rs` 注释“取代 cpui 内置旧式对话框”（按新口径仍应官方化） | `ui.pinch_on(&response)`、`theme.scrim`/`theme` 语义色、官方 `button`、`ui.dialog`/`overlay` | 随 A9/A5 一并改 |
| A21 | P2 | `editor/find_replace.rs:17` `HIGHLIGHT_CURRENT = Color::hex(0xfab818)`；`preview/document_theme.rs` ArcMD 色板（文档阅读区，保留合理）；`gallery/thumb/*` 裸色 | 阅读区/文档视觉色板属文档渲染常量（保留并集中）；UI 控件不得裸色；搜索高亮应入文档主题或 `document_theme` 语义常量 | 搜索高亮移入 `document_theme` 常量表并注明用途 |
| A22 | P2 | `ui/provider_logo.rs` fallback 品牌色 `Color::hex`（品牌色合理）与 `text_color(Color::hex(0xffffff))`；`ui/components.rs` `group_label` 用 `.text_size(13.)`；`settings/mod.rs:163/194` `.text_size(15./20.)` | 品牌色可集中常量；文字用 `theme.font_size`/`heading`/`title`/`text_sm()`；fallback 可用官方 `ui.avatar(...)`/`ui.icon(&bitmap)` | 清理裸值；logo 资产用官方 `ui.icon(&bitmap)`/`ui.image` |
| A23 | P2 | `shell/title_bar.rs:366-466` 面包屑按窗口宽度手算截断（`>=1260`/`>=900`/else），自造 hover；`gallery/breadcrumb.rs` 同样手算；`layout` 官方 `breadcrumb` 自动换行/divider | `ui.breadcrumb()`；若需省略号，用官方 `text().truncate()` + `layout_priority`（layout §3）或接受换行 | 统一官方 breadcrumb；不再手算宽度阈值 |
| A24 | P2 | `shell/shortcuts.rs:35-46` 自造 `beautify`；`shell/menu.rs:246-248` 自造 `shortcut_text`；菜单项快捷键自造文本 | 官方 `Shortcut::to_text()`/`Display`（guide §10）；`menu_item(...).action(Action::X)` 自动显示快捷键（menu.rs） | 删除 `beautify`/`shortcut_text`，菜单项绑定 Action |
| A25 | P2 | `shell/quick_open.rs` 自造淡入/遮罩/定位；`translate/translate_group.rs` 进度用文字；`settings/settings_provider.rs` 空态/卡片自造 | `ui.reveal`/`ui.animate`；`ui.progress`/`ui.spinner`（feedback.rs）；`ui.empty`；`ui.card` | 随 A9/A12 一并改 |
| A26 | P3 | `single_instance.rs` `MessageBoxW` + `aimio-platform` 自研单实例/命名管道 | 官方 `cpui-desktop` 提供单实例/全局快捷键/托盘（desktop 篇），但本仓快照 `third_party/cpui/crates` 未包含 `cpui-desktop`；项目分层要求平台能力归 `aimio-platform` | 暂保留（记录：若引入 `cpui-desktop` 可替换）；不属 UI 语法违规 |
| A27 | P3 | `gallery/transition.rs` 调试日志 `debug_log` 写 `%TEMP%`、`AIMIO_MD_DEBUG_GALLERY` 环境变量 | 非 UI 语法问题；重构转场时顺手清理或保留 | 随 A15 处理 |

## 5. 分领域补充说明

### 5.1 入口与窗口壳

- `boot.rs:57-90` 的 `Options` 全部是官方字段，保留。`decorations(false)` 自绘标题栏是官方路径（guide §10），但窗口控制按钮（`title_bar.rs:515-547`）应改官方 `ui.button("").icon(...).icon_only().ghost()`，并补 `.maximize_button()`、`ui.show_window_menu(x, y)`（顶栏空白右键 / Alt+Space）、`ui.window_focused()` 未激活变淡；关闭按钮用 danger 变体/主题 danger。
- 侧栏拖宽改 `ui.resizable(&mut app.sidebar_width).min(240).max(800).first(...).second(...)`；官方自带 5px 分隔条、hover accent、拖动/触摸/键盘与无障碍（layout §9）。
- `App::update` 覆盖默认实现（`app.rs:409-414`）为保留单实例收消息 + 关窗退出，符合 guide §10；保留。

### 5.2 基础控件（自研重灾区）

- 图标按钮/图标（A1）：删除 `ButtonResponse` 假响应、手写 `ACTIVATE`/`finish`/`HOVER_ALPHA`/`paint_more`/`paint_sidebar_toggle`；调用点换 `ui.button("").icon(...).icon_only().ghost().tooltip(...)`、`ui.icon(...)`、`p.icon(...)`；接受官方笔画/More 点/侧栏开关图标 `Sidebar`/`SidebarCollapsed` 的观感。
- 分段（A2）：`ui.segmented(&mut value).aria_label(...).w_fill().children(|g| { g.item(...); g.item(...).disabled(true); })`。
- 菜单（A3）：`ui.dropdown_menu(&trigger)` / `ui.context_menu(&target)` / `ui.popover(&trigger)` + `ui.menu_item(...).icon(...).shortcut(...).checked(...).danger().action(Action::X)` / `ui.submenu(...)` / `ui.menu_separator()`；菜单项绑定官方 `Action` 后快捷键显示/停用自动同步（guide §10、menu.rs）；`more_menu` 页宽分段用 `ui.popover(&trigger).side(Side::Bottom).align(Align::End).w(216).children(|ui| { segmented + menu_item })`。
- 悬停/按下/焦点（A4）：`let card = ui.column()...border(1, border).hover(|s| s.bg(t.muted)).active(|s| s.bg(t.secondary)); let (_, card) = card.children_with_response(|ui| ...);`（layout §3 示例；`.hover/.active/.focus_within` 写在其他样式方法之后）。官方 `.hover` 自动处理子控件悬停与重绘，删 `hover_shown`/`hover_commit` 及手动 `request_repaint`。
- 折叠（A6/A12）：`ui.collapsible(title).open(&mut edit.advanced).children(|ui| ...)`；多项用 `ui.accordion(...)`；删除 `fold_vertical` 与手测高度状态（`advanced_h`/`available_h`/`expanded_heights`）。
- 动效（A8）：`ui.animate_with(key, target, Motion::new(secs).cubic_bezier(...))`、`ui.spring_with(key, target, Spring::critically_damped().frequency(...))`、`ui.snap_spring`；`theme.motion=0`/`MotionEffect` 关闭（theming §7）；删 `Presence`/`Spring`/`CardSpring`/`OutlineFollow`/`fold`/`hover` 封装的自管时钟。
- 提示/反馈（A25）：`ui.tooltip(&response, ...)`/`.tooltip(...)`、`ui.badge(...)`、`ui.alert(...)`、`ui.progress(...)`、`ui.spinner()`、`ui.kbd(...)`、`ui.empty(...)`（feedback.rs）替换自造文本/胶囊。

### 5.3 导航与布局

- 侧栏树（A7）：`ui.tree(&mut selected).expanded(&mut expanded).children(|tree| tree.item(value, label).icon(...).default_open(...).children(...))` 支持选择/展开绑定、键盘导航（↑↓←→/Home/End/Enter）、读屏、虚拟化（tree.rs 文档）。当前行含分组头、行尾 `+`、右键菜单、展开进度动画；若 `ui.tree` 不能完全覆盖，按 widgets §1-§3 用官方基础控件组合行内容（`ui.row()` + `ui.icon` + `ui.text().truncate()` + `ui.button(...).icon_only()`），**不得继续用 canvas 手绘整行 + 自造 Presence**；若保留 canvas 行，必须按 widgets §5 补 `.focusable().keys(&[...]).aria_role/.aria_label` 并用 `ui.key_pressed_on`，折叠进度用 `ui.animate_with`。`truncate_text` 改 `.truncate()`。
- 导航行（A12）：`ui.sidebar_item(&mut app.settings_section, section, label).icon(section.icon())`（sidebar.rs 自带 hover/选中动画、Link role、`AriaCurrent::Page`）；文档侧栏底部设置入口同样用 `sidebar_item` 或 `button(...).ghost()`。
- 面包屑（A10/A23）：`ui.breadcrumb().children(|path| { ... path.item(name).clicked() ... path.current(name); })`；官方自带 chevron 分隔、导航 landmark、current page、换行（breadcrumb.rs）；需截断用 `layout_priority`（layout §3）或接受换行。
- 目录面板（A14）：保留“页边停靠/悬浮”自定义布局，但宽度/透明度动画改 `ui.animate_with`/`ui.reveal`；阴影改官方 `.shadow_lg()`（删 `popover_shadow_layer`；若圆角残影仍在，作为上游候选记录并接受偏差）；条目改 `ui.sidebar_item`/`ui.button(...).ghost()`；滚动跟随用 `ui.animate_with` 驱动 `ui.set_scroll_offset` 或 `ui.list` + `scroll_to_row`（`scroll_smooth`）；滚动条已是官方 `ui.scroll`，保留。

### 5.4 浮层与弹窗

- 快速打开（A9）：改 `ui.dialog("quick-open")`（模态/scrim/Esc/焦点陷阱/自动滚动）或 `ui.overlay_for(&anchor, Place::Center)` + `ui.reveal("quick-open", open)`；输入已用官方 `ui.text_input(&mut query).autofocus()`；列表用 `ui.list(hits.len()).row_height(44).show(...)` + `ui.scroll_to_row(&list, selected)`；行内容用 `ui.button(...).ghost().w_fill()` 或 `ui.column().hover(...)` + `children_with_response`；命中高亮用 `ui.rich_text` 按区间切片段 `.text_color(accent)`；淡入用 `ui.animate`/`ui.reveal`；删手写遮罩/手算位置/滚动目标/`request_repaint`。
- 图片 lightbox（A20）：遮罩/关闭用 `ui.dialog("lightbox")` 或官方 `ui.overlay(Place::Fill)` + `theme.scrim`；缩放用 `ui.pinch_on(&response)`（触屏/触控板捏合/Ctrl+滚轮）；平移用 `ui.grab(&response)`/官方 drag；按钮用官方 `button`；颜色用 `theme`；删 `overlay_button`/`hover_shown`/裸 `Color::hex`。
- 重命名/移动/删除（`shell/prompts.rs`）已用官方 `ui.dialog`；删除确认可改 `ui.alert_dialog("delete", title).description(...).confirm(...).danger().confirmed()`（guide §7 示例），自动获得标准按钮/危险样式/焦点/Esc。
- 编辑页右键菜单（A3/A18）：改用 `ui.context_menu(&canvas).children(|ui| ...)`；上下文（剪贴板/代码块/表格/callout/行内对象）在 `canvas.secondary_clicked()` 帧记录（或闭包内按需查询）；分组用 `ui.submenu(...)`；命令项绑定 `Action` 或 `.clicked()`；删共享 `menu_system::context` 与 `app.menu`。
- 选区工具栏/斜杠菜单/行内编辑浮层/块操作胶囊（A9/A18）：位置来自选区/光标/对象矩形，用官方 `ui.overlay(Place::At(x, y))` 是允许的（独立位置浮层）；锚定控件优先 `ui.overlay_for(&response, Place)`；内部按钮改官方 `ui.button(...).icon_only().ghost().small()`（保持编辑器焦点用 `.tab_stop(false)` 或在 canvas 上按 widgets §5 补齐 `.focusable().keys()`/aria，不得再自造 `ButtonResponse`）；列表用 `ui.list`；阴影 `.shadow_md()/shadow_lg()`；键盘用 `ui.take_key`/`key_pressed_on`；激活态用官方 `button(...).primary()/outline()` 或容器 `.active/.hover`。
- 通知：`ui.toast` 已官方（`notice.rs`），保留；可加 `.action(...)`（guide §7）替代自定义提示动作。

### 5.5 列表/表格/宫格

- 列表视图（A10）：`ui.table(&columns, rows.len()).row_height(48).sortable(...).sort(...).selected(...).show(|row, i| { row.text(...); ... })`（table.rs 支持列宽/对齐/排序/选择/横向滚动/虚拟化/键盘）；行内按钮/右键菜单用 `row.response()` 或 `row.cell(...)`；若自定义单元不够用，退回 `ui.list(n).row_height(48).row_key(...)`，仍用官方虚拟化。删除手算 `start/end` 与 `gallery_scroll` 手写窗口化。
- 宫格（A16/A17）：二维网格槽位与纸张/文件夹造型属自定义视觉，按 widgets §3 保留自绘；滚动容器已是官方 `ui.scroll`；卡片悬停/按钮/弹簧按 A4/A8/A16 改；`gallery/display_menu.rs` 改官方 `dropdown_menu`/`popover` + `menu_item(...).checked(...)`；`gallery/breadcrumb.rs` 改官方 `ui.breadcrumb`。
- 转场（A15）：官方 `ui.image(&bitmap)` 支持 `&Bitmap`（image.rs），容器 `.opacity/.scale/.translate`（layout §3），`ui.animate_with`/`ui.spring_with` 驱动；删 `custom_area` + `App::paint` 位图直通（`paint_layer.rs` 可删）或简化为 `ui.reveal`/`animate` 淡入淡出（接受视觉简化）。若保留离屏快照，捕获用官方 `Offscreen`/`Context`（testing 篇），合成走官方 `ui.image`。

### 5.6 设置页与模型页

- 左侧导航 `ui.sidebar_item`/`sidebar_label`；卡片 `ui.card()`；行组合 `ui.row()` + `ui.text()`/`.muted().text_sm()` + 控件；间距用 `theme.spacing`。
- 下拉：普通选项 `ui.select(&mut value, &[(v, "…")])`（官方无图标）；带 logo/图标用 `ui.button(label).icon(&bitmap).outline()` 触发 + `ui.popover(&trigger).w(width)` 内 `ui.menu_item(...).icon(logo).checked(...)`（`provider_select`/`icon_select` 均如此），不再自造菜单面板。
- 模型编辑对话框已用 `ui.dialog`（官方；宽度固定 512，按新口径接受；如需大面板可改 `ui.sheet(key).size(960)`，交互形态会变，列为可选）。
- 折叠 `ui.collapsible(title).open(&mut edit.advanced)`；模型列表用 `ui.list` + `ui.checkbox`（已用）/`ui.text_input`（已用）；开关 `ui.switch`（已用）。
- 输入框外框 `input_frame`（`settings_editor.rs:572-590`）用 `text_input().unframed()` + 容器 `.focus_within` 是官方推荐用法（research/22 §4），保留；可补 `.hover` 官方反馈。

### 5.7 文档阅读/编辑画布（合理自绘，但语法要官方）

- 阅读/编辑主画布（`md_base/paint.rs`、`workspace/reading_base/overlay.rs`、`richtext/mod.rs`、`editor/view/mod.rs`）：官方明确允许 `ui.canvas`/`custom_area` 自绘（guide §9、widgets §3/§6）；Markdown 块级排版无法用 `ui.rich_text`，保留 `Scene` → `Painter` 路线。
- 但编辑页输入必须按 widgets §6：`ui.ime_on(&canvas)` 取提交文本/`ime.preedit()`，绘制内用 `p.ime()`/`p.ime_caret`；按键用 `ui.key_pressed_on(&canvas, Key::X)`，不要遍历 `ui.input().keys`；`Tab` 等需拦截时用 `ui.take_key`（已做）。`richtext/mod.rs:247` 直接读 `ui.input().preedit` 应改为 `ui.ime_on` 的 `ime.preedit()`。
- `md_base/paint.rs:261` 的 `icons::paint_doc` 改 `p.icon(cpui_icon(icon.name), abs, color)`。
- 文档内命中层（链接/任务/操作胶囊/图片）属于自绘内容叠加层，保留 `ui.canvas` + `ui.overlay` 透明命中区是合理自定义；但须按 widgets §5 补齐 `.focusable()`/`.keys(&[...])`/`ui.key_pressed_on`/`.aria_role/.aria_label/.aria_value`，并用官方 `.hover/.active` 或 `ui.animate` 替代手写 hover 缓存/`request_repaint`；可封装成小 `Widget` 统一处理。
- 查找条（`editor/find_replace.rs`、`richtext/find.rs`）已用官方 `text_input`/`button`；`HIGHLIGHT_CURRENT` 裸色移入 `document_theme` 常量；查找条是应用自定义功能（官方无内置），保留逻辑。
- 源码编辑器右键菜单（`editor/view/mod.rs:147-261`）改官方 `ui.context_menu(&canvas)` + `menu_item(...).action(...)`（已有 `Action::Copy/Cut/Paste/SelectAll/Undo/Redo/Bold` 等绑定；无对应 Action 用 `.clicked()`）。

### 5.8 主题 token、裸值与视觉规范

- `ui/tokens.rs` 的 `app_theme`（`with_font_size(13.0)` + `secondary`/`radius*`/`row_height` 覆盖）是官方主题定制方式，保留；但删除 `SPACE_1..4`/`ICON_SM/MD`/`nav_fill`/`row_fills`/`SETTINGS_*` 与 `theme.spacing` 并行的刻度，统一 `theme.spacing`（theming §2）与主题具名方法；`.text_size(11/13/15/20)` 改 `.text_sm()`/`theme.font_size*`/`ui.heading`/`ui.title`（theming §3）；UI 控件 `Color::hex` 改主题语义字段/`Color::mix`；文档阅读区 ArcMD 色板与品牌 logo 品牌色保留在 `document_theme`/`provider_logo` 常量并注明边界；`.shadow(16, 4, theme.shadow)` 改 `.shadow_md()`/`.shadow_lg()`（若圆角残影仍存在，记录上游候选并接受偏差）；侧栏/设置页自定义行高/圆角（`row_height=30`、`radius=8/12/16`、`SETTINGS_*`）由 `app_theme` 字段集中定义或接受官方默认值，页面内不再散落裸值。
- 需同步修订的视觉规范（因所有者接受偏差）：`docs/design/ui/typography.md`（界面字号以 `theme`/官方默认为准）；`icon-system.md`（图标用官方 `IconName`/`Painter::icon`，取消 1.25px 封顶与 More 自绘点）；`visual-baseline.md`（界面/目录面板/状态栏中的自绘阴影、自造按钮盒改官方；文档阅读区 ArcMD 基准不受影响）；`gallery-cards.md`（卡片造型保留，hover/按钮/弹簧/菜单按官方机制）；`layout-standards.md`（间距改 `theme.spacing` 口径）；`ADR-0012` 与 `research/22`（文件对话框/自造控件旧结论——若确认回官方 `FileDialog`，按 ADR 只增原则新增 ADR 或标注 superseded，并更新 research/22 追加“2026-12-23 新原则覆盖”）。

### 5.9 无障碍与测试

- 官方组件（`button`/`sidebar_item`/`tree`/`breadcrumb`/`segmented`/`select`/`menu_item`/`dialog`/`list`/`table`/`text_input`/`switch`/`checkbox`）自带 Role/名称/焦点/键盘；替换自造组件后自动补齐。
- 自绘保留区（文档命中层、宫格卡片命中层、侧栏若保留自绘）必须按 widgets §5 补齐：`.focusable()`、`.keys(&[...])`、`ui.key_pressed_on`、`.aria_role/.aria_label/.aria_value/.aria_range`、`Style::focus_ring`；`Response::clicked()` 只含指针点击，键盘激活需用 `key_pressed_on`（canvas 示例见 widgets §5 `Stars`）。
- 测试：现有 `cpui_test::Harness`/`Setup`/`Role` 是官方测试台，保留；重构后断言跟随官方 Role/名称（`sidebar_item` 的 Link/current page、`menu_item` 的 MenuItem、`segmented` 的 RadioButton、`breadcrumb` 的 Link/current、`table` 的行/表头），补 Harness 行为测试与 `shot` 截图。

## 6. 官方正确语法速查（本仓可直接照抄）

```rust
// 图标按钮（替代 ui::buttons）
ui.button("").icon(IconName::Refresh).ghost().icon_only().small().tooltip("刷新").disabled(!enabled);

// 分段（替代 ui::segmented）
ui.segmented(&mut value).aria_label("主题").w_fill().children(|g| {
    g.item(Theme::System, "跟随系统"); g.item(Theme::Light, "浅色"); g.item(Theme::Dark, "深色");
});

// 下拉菜单 + 官方 Action（替代 ui::menu_system）
let trigger = ui.button("").icon(IconName::More).icon_only().ghost().response();
ui.dropdown_menu(&trigger).children(|ui| {
    ui.menu_item("保存").icon(IconName::Save).action(Action::Save);
    ui.menu_separator();
    ui.menu_item("删除").icon(IconName::Trash).danger().disabled(!can_delete);
});

// 右键菜单（替代 menu_system::context）
ui.context_menu(&target).children(|ui| {
    ui.menu_item("重命名").icon(IconName::Edit);
    ui.submenu("转换").children(|ui| { ui.menu_item("标题 1"); });
});

// 导航项 / 树 / 面包屑（替代 nav_row、自绘侧栏行、自绘面包屑）
ui.sidebar_item(&mut app.settings_section, Section::General, label).icon(IconName::Settings);
ui.tree(&mut selected).expanded(&mut expanded).children(|tree| {
    tree.item(path.clone(), name).icon(IconName::Folder).default_open(true)
        .children(|tree| { tree.item(child.clone(), "child.md").icon(IconName::File).show(); });
});
ui.breadcrumb().children(|path| {
    if path.item("主页").clicked() { /* 回退 */ }
    path.current("当前目录");
});

// 可拖宽分栏（替代自造 sidebar_drag）
ui.resizable(&mut app.sidebar_width).min(240).max(800).first(|ui| sidebar(ui)).second(|ui| main(ui));

// 悬停/按下（替代 hover_shown/hover_commit）
let card = ui.column().w_fill().p(12).rounded_md().border(1, border)
    .hover(|s| s.bg(t.muted)).active(|s| s.bg(t.secondary));
let (_, card) = card.children_with_response(|ui| { ui.text(name); });

// 折叠 / 动效（替代 fold_vertical、Presence、Spring）
ui.collapsible("高级设置").open(&mut edit.advanced).children(|ui| { ui.text_input(&mut edit.base_url); });
let t = ui.animate_with("panel", if open { 1.0 } else { 0.0 }, Motion::new(0.2));
let x = ui.spring_with("card", target_x, Spring::critically_damped().frequency(30.0));

// 弹层 / 淡入 / 对话框 / 提示框（替代手写遮罩、overlay）
ui.reveal("tools", open).restore_focus(&trigger).children(|ui, shown| { ... });
ui.popover(&trigger).side(Side::Bottom).align(Align::End).w(216).children(|ui| { ... });
ui.dialog("quick-open").title("快速打开").children(|ui| { ... });
ui.alert_dialog("delete", "删除文件？").description("...").confirm("删除").danger().confirmed();

// 官方文件对话框（替代 rfd / Dialogs）
if ui.button("打开…").clicked() {
    ui.show_file_dialog("open", FileDialog::open_file().filter("Markdown", &["md", "markdown"]));
}
if let Some([path]) = ui.file_dialog_result("open") { app.open_document(path.clone()); }

// 列表 / 表格（替代手算窗口化）
let list = ui.list(rows.len()).row_height(48).row_key(|i| rows[i].id.clone())
    .show(|ui, i| { ui.text(&rows[i].name).truncate(); });
ui.scroll_to_row(&list, selected);
let columns = [TableColumn::new("标题").w_fill(), TableColumn::new("修改时间").w(160)];
ui.table(&columns, rows.len()).row_height(48).show(|row, i| { row.text(&rows[i].name); });

// 编辑画布 IME/按键（官方 widgets §6 写法）
let editor = ui.canvas(Sizing::FILL, h).ime()
    .aria_role(Role::MultilineTextInput).aria_label("编辑器").aria_value(&*value)
    .paint(|p| {
        p.text(font, pos, text, ink);
        if let Some(ime) = p.ime() { /* 画 preedit 下划线 */ p.ime_caret(caret); }
    });
if let Some(ime) = ui.ime_on(&editor) { /* ime.text() / ime.preedit() */ }
if ui.key_pressed_on(&editor, Key::Backspace) { ... }

// 图片缩放（lightbox）
if let Some(pinch) = ui.pinch_on(&image_response) { zoom = (zoom * pinch.factor).clamp(1.0, 3.0); }

// 窗口控制（自绘标题栏）
if ui.button("").icon(IconName::Minus).icon_only().ghost().clicked() { ui.minimize_window(); }
let max = ui.button("").icon(if maximized { IconName::Shrink } else { IconName::WindowMaximize })
    .icon_only().ghost().maximize_button();
if max.clicked() { ui.set_window_maximized(!maximized); }
if ui.button("").icon(IconName::Close).icon_only().ghost().clicked() { ui.request_close(); }
```

## 7. 建议重构顺序（确认后按阶段立项）

| 阶段 | 范围 | 主要删除/替换 | 验收 |
|---|---|---|---|
| R0 文档/ADR 先行 | 修订 §5.8 视觉规范；文件对话框回官方则新增/更新 ADR；更新 `research/22` 结论记录 | — | 所有者确认本报告 §8 决策点 |
| R1 基础组件层 | `ui/buttons.rs`、`ui/icons.rs`、`ui/segmented.rs`、`ui/menu_system/menu_panel/menu_row`、`hover_shown/hover_commit`、`ui/components.rs` 的 nav_row/icon_select/card/setting_row、`ui/tokens.rs` 并行刻度 | 换官方 `button`/`icon`/`Painter::icon`/`segmented`/`dropdown_menu`/`context_menu`/`popover`/`sidebar_item`/`card`/`select`/`hover/active` | `cargo test --workspace`；Harness Role/行为测试更新；`shot` 截图对照（允许偏差） |
| R2 窗口壳/导航/布局 | `shell/title_bar.rs`（侧栏拖宽、窗口按钮、面包屑）、`workspace/sidebar/tree.rs`+`paint.rs`、`gallery/breadcrumb.rs`、`settings/mod.rs` 导航 | 官方 `resizable`/`breadcrumb`/`sidebar_item`/`tree`（或官方组合行 + `animate_with`） | 侧栏拖宽/键盘/读屏 Harness；截图 |
| R3 浮层/菜单/对话框 | `shell/dialogs.rs`（+删 rfd）、`shell/quick_open.rs`、`shell/prompts.rs`（删除确认改 alert_dialog）、`preview/lightbox.rs`、`richtext/{context_menu,selection_toolbar,slash_menu,inline_edit,popup_list,blocks}.rs`、`editor/view/mod.rs` 右键菜单 | 官方 `FileDialog`/`dialog`/`alert_dialog`/`popover`/`context_menu`/`overlay`/`reveal`/`pinch_on`/`list` | 对话框/右键/快速打开/lightbox 行为测试；`shot` |
| R4 设置页/模型页/列表/宫格 | `settings/*`、`gallery/list.rs`、`gallery/display_menu.rs`、`gallery/card/mod.rs`、`gallery/motion.rs`、`gallery/transition.rs`、`paint_layer.rs` | 官方 `table`/`list`/`collapsible`/`dropdown_menu`/`popover`/`spring_with`/`animate_with`/`image`；删自造转场直通（或改 `ui.image`） | 列表/设置/宫格 Harness；性能回归（`performance` 篇预算） |
| R5 文档画布/编辑页/动效收尾 | `richtext/input.rs`、`richtext/mod.rs`、`editor/view/input.rs`、`workspace/reading_base/overlay.rs`、`workspace/outline.rs`、`ui/motion/*` | `key_pressed_on`/`ime_on`/`p.ime()`；删 `Presence`/`Spring`/`OutlineFollow`/`fold_vertical`/`scroll_motion` 自管时钟；补无障碍/键盘 | 编辑输入/IME/选区 Harness；`shot`；真机验收（standards/10） |
| R6 收尾 | 删除死代码与文档同步；`check-size`/`check-secrets`；构建安装版 | — | 门禁全绿 + 所有者验收 + 重建安装版 |

每阶段按 standards/07 补 Harness 行为测试、按 standards/10 视觉交付循环（所有者目测）；不顺手做任务外功能；超出项记 backlog。

## 8. 待所有者确认的决策点

1. **文件对话框**：按“严格对齐官方”回到 `ui.show_file_dialog` + 删 `rfd`（Windows 上是传统对话框，观感会变旧），还是保留 `rfd` 作为例外？（与 ADR-0012 / research/22 旧结论冲突，需要明确。）
2. **高度自定义视觉的去留**：宫格卡片纸张/文件夹造型、目录面板停靠/悬浮、自绘标题栏——保留自绘外观，只把交互/动效/按钮/菜单换成官方 API（本报告默认建议）；还是连外观也改用官方 `ui.card`/`ui.tree`/`ui.sidebar_item`/`ui.list` 默认观感（变化更大，但代码最简）？
3. **转场快照**：保留离屏快照转场但改 `ui.image` + 官方动画；还是直接删除快照转场，改 `ui.reveal`/`animate` 淡入淡出（更简单，视觉简化）？
4. **模型编辑对话框**：保留官方 `ui.dialog`（固定 512 宽，视觉偏差可接受）；还是按 research/22 改 `ui.sheet(key).size(960)` 大面板（交互形态变化）？
5. **文档阅读区色板**：保留 `preview/document_theme.rs` 的 ArcMD 色板作为文档内容常量（不当作 UI 主题），确认其不受“UI 层主题必须走 cpui theme”约束。

## 9. 本轮范围声明

- 本轮只新增/更新文档，不改 `crates/` 代码，不删除任何自研模块；报告中的官方 API 均已对照 `third_party/cpui` 0.4.3 源码与随包中文文档核对。
- 下一步：所有者确认 §8 后，按 §7 阶段立项（每阶段先写计划/设计稿，再改代码，逐阶段验收）。
