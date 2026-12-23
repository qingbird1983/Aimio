# Q-197：cpui 官方语法对齐清单（保留自研组件与现有视觉）

- 状态：已完成（2026-12-24；仅语法对齐、不改视觉；C 三项待所有者确认保留现状）
- 日期：2026-12-23
- 口径（所有者确认，2026-12-24 再次明确）：**首要目标是对齐官方基础层语法**（视觉看不见的写法），不是把组件换成官方：
  1. **基础层语法（P0，首要）**：界面画法、容器用法（`row/column/stack/scroll/overlay` + `.hover/.active/.focus_within`/`children_with_response`）、布局语法（`.w/.h/.w_fill/.h_fill/.gap/.px/.py/.items_center/.justify_center/.absolute/.inset` 等）、主题语法（`theme` 语义色 + `.muted()/.text_sm()/.rounded_*/.shadow_*`，裸色/裸字号收敛）、状态/动效（`ui.local`/`animate_with`/`spring_with`）、键盘/无障碍/IME（`focusable/keys/key_pressed_on/aria/ime`）。
  2. **组件官方替换非首要**：视觉层已精修，组件换不换官方不是大问题；组件只检查**运行期隐患/漏洞/交互边界**（panic、越界、焦点丢失、性能、错误处理）。
  3. **官方达不到现有精修要求的地方保留自研**（如 More 三点官方太小、侧栏开关官方两态图标中心不齐），但自研实现按官方语法/示例写；不因"官方优先"退回有问题的视觉。
  4. 官方 API 能无视觉与交互变化替代的才替换（如按钮/分段/悬停高亮）；不能无感替代的留待确认或保留自研。
  5. 每项改完必须全量测试 + 截图/像素核查，再交所有者验收。

## 分层原则（依据 `widgets.md` §1~§6）

1. **函数组合（§1）**：界面片段优先提取为函数，参数传值。
2. **组合成 `Widget`（§2）**：复杂组件用官方原子件组合（`row`/`column`/`icon`/`text().truncate()`/`button`/`text_input`/`list`/`scroll` 等），整体响应指针时用容器 `.hover/.active/.focus_within` + `children_with_response`，不再自造 `ButtonResponse`/假响应/手写悬停轮询。
3. **局部自绘（§3）**：官方原子件画不出来的造型才用 `ui.canvas`/`custom_area`；颜色/圆角取 `p.theme()`；被动展示画布加 `pointer_events_none`；悬停设指针形状；拖动用 `ui.grab`；捏合用 `ui.pinch_on`；过渡在画布前用 `ui.animate`/`animate_with`。
4. **状态（§4）**：组件值放 `App` 字段；临时状态用 `ui.local`；过渡进度由 `ui.animate`/`animate_with`/`spring_with` 保存；焦点/光标/滚动由框架保存。
5. **键盘与读屏（§5）**：自绘交互控件补 `.focusable()`、`.keys(&[...])`、`ui.key_pressed_on(&response, Key::X)`、`.aria_role/.aria_label/.aria_value/.aria_range`、`.rounded(半径)` 焦点环；提示用 `ui.tooltip(&response, ...)`。
6. **文字与输入法（§6）**：自绘文本输入用 `.ime()` + `ui.ime_on(&response)` + `p.ime()`/`ime.preedit()` + `p.ime_caret(rect)`，编辑键用 `ui.key_pressed_on`。

## A. 基础原子层（严格对齐官方语法；允许官方默认观感的小偏差）

| 编号 | 现状 | 官方写法 | 视觉/行为影响 | 优先级 |
|---|---|---|---|---|
| A1 按钮/图标 | `ui/buttons.rs` 自造 `ButtonResponse`/canvas 悬停/手写键盘与 Role；`ui/icons.rs` 自绘图标/More/侧栏开关 | `ui.button("").icon(IconName::X).icon_only().ghost().small()/.tooltip/.aria_label/.disabled`；`ui.icon`；`Painter::icon`；`Sidebar`/`SidebarCollapsed`/`More` | 官方笔画/尺寸/图标几何轻微变化 | **已完成（2026-12-24）**；More/侧栏开关因官方图标缺陷保留自绘（按 §5 语法，悬停高亮用官方容器 `.hover/.active`） |
| A2 分段 | `ui/segmented.rs` 468 行自造轨道/键盘/aria | `ui.segmented(&mut value).aria_label(...).w_fill().children(|g| g.item(...))` | 官方分段默认间距/圆角 | **已完成（2026-12-24）** |
| A3 菜单 | `ui/menu_system.rs` + `menu_panel.rs` + `menu_row.rs` 自造菜单/子菜单/遮罩/键盘 | `ui.dropdown_menu`/`ui.context_menu`/`ui.popover`/`ui.menu_item`/`ui.submenu`/`ui.menu_separator`；条目可绑定 `Action` | 官方菜单外观/动画；保留调用处视觉尽量靠主题 | **保留自研（2026-12-24）**：组件替换非首要（试做已回滚）；已补 Esc `take_key`、`dropdown` 画布触发器 `activated`、行键盘/aria/overlay；官方菜单外观会改视觉 |
| A4 悬停/按下 | `hover_shown`/`hover_commit` + 手动 `request_repaint` | 官方容器 `.hover/.active/.focus_within` + `children_with_response`；自绘局部读 `p.response().hovered()`/`ui.animate` | 过渡改按 `theme.motion` 缓动 | **大部分完成（2026-12-24）**：图标/分段按钮、卡片悬停按钮、列表行/表头、lightbox 按钮、下拉选项行、侧栏拖宽、窗口按钮已改官方 `.hover`/`p.response().hovered()`；仅面包屑文本变色（官方容器 hover 不能改文本色）暂留 `hover_shown` |
| A5 文件对话框 | `shell/dialogs.rs` + `rfd`（ADR-0012） | **待确认**：回官方 `ui.show_file_dialog`/`file_dialog_outcome` 并删 `rfd`（Windows 观感变旧），或保留 rfd | 官方传统对话框观感 | 待确认 |
| A6 窗口按钮/标题栏拖拽 | `title_bar.rs` 自造窗口按钮（`hover_shown` + canvas 图标）；侧栏拖宽自造 grab | 窗口按钮 `ui.button("").icon(...).icon_only().ghost()` + `.maximize_button()`；空白 `ui.show_window_menu`/`ui.window_focused()`；侧栏拖宽保留自研布局但用 `ui.grab`/cursor/键盘 | 窗口按钮官方尺寸 32×32；布局不变 | **已完成（仅语法对齐，2026-12-24）**：窗口按钮已补 `focusable/keys/aria` + 官方容器 hover；`.drag_window()` 已内置右键系统菜单；拖宽用官方响应 `hovered/pressed` + `set_cursor`；`window_focused` 失焦变暗会改视觉，不改 |
| A12 折叠/提示/反馈 | `fold_vertical` 手测高度；自造文本胶囊/空态 | `ui.collapsible`/`ui.accordion`；`ui.tooltip`/`ui.badge`/`ui.alert`/`ui.progress`/`ui.spinner`/`ui.empty` | 折叠动画由官方驱动；视觉微调 | **已完成（仅语法对齐，2026-12-24）**：`ui.tooltip` 已用；折叠 `fold_vertical` 由官方 `animate_with` 驱动；`collapsible/accordion/empty/badge` 等会改视觉，保留自绘并记录 |
| A13 主题 token | 裸 `Color::hex`/`text_size(11/13/15/20)`/手写阴影；`ui/tokens.rs` 并行刻度 | theme 语义色/`.text_sm/.muted/.rounded_*/shadow_*`；品牌色/ArcMD 文档色板集中为常量；搜索高亮入 `document_theme` | 颜色/字号轻微收敛 | **已完成（2026-12-24）**：裸字号/圆角首批收敛；lightbox 遮罩/前景色集中 `scrim()/overlay_fg()`；剩余 `Color::hex` 仅在造型阴影/品牌色/主题定义/搜索高亮常量；卡片纸张软阴影与目录 popover 自绘阴影保留（官方 shadow 会改视觉）；`Font::ui` 在文档排版层保留 |
| A24 快捷键文本 | `shortcuts.rs` 自造 `beautify`/`shortcut_text` | 官方 `Shortcut` 显示/`to_text()` | 文本格式轻微变化 | **保留自研（2026-12-24）**：官方 `Shortcut` 文本格式会改视觉，保留现有文案 |

## B. 复杂自研组件（保留自研视觉与交互；按 `widgets.md` 写法重写）

| 编号 | 组件 | 保留（自研/现有视觉） | 改法（官方语法） | 优先级 |
|---|---|---|---|---|
| B1 侧栏文件树（A7/A19） | `workspace/sidebar/{tree,paint}.rs` | 行高 30/高亮盒/缩进竖线/分组头/行尾 +/hover 换旋转箭头/单击展开折叠/行高折叠动画/右键菜单/空态 | 行内容改官方原子件组合（`row`+`icon`+`text().truncate()`+`icon_button`）；局部 canvas 只画旋转箭头；折叠进度改 `ui.animate_with`；行响应用透明命中 canvas 补 `.focusable().keys(&[Enter,Space]).aria_role(TreeItem).aria_label` + `ui.key_pressed_on`；删整行 canvas 手绘与树内 `Presence` | **样板已完成（待所有者目测）** |
| B2 宫格卡片（A16） | `gallery/card/*`、`gallery/motion.rs` | 纸张/文件夹造型自绘、悬停上浮/纸张弹跳/按压回弹、按钮位置 | 保留造型 canvas；命中/悬停/按钮用官方容器/`button`；弹簧改 `ui.spring_with`/`snap_spring`；颜色走 theme/集中常量 | **保留自研（仅语法对齐，2026-12-24）**：造型/纸张软阴影/弹簧保留（官方 `spring_with` 无按下冲量接口）；悬停/按钮/More 已走官方容器与 §5；菜单阴影仍为官方 `.shadow` API |
| B3 目录面板（A14） | `workspace/outline.rs` | 页边停靠/悬浮布局、条目视觉、滚动跟随 | 宽度/透明度改 `ui.animate_with`/`ui.reveal`；条目用官方原子件组合；滚动跟随进度改官方 `animate_with`（0→1 归一化，避免像素跨度放大时长）+ `ui.set_scroll_offset`；`OutlineFollow` 只留目标与打断检测；阴影按官方 `.shadow_lg()`（残影则保留自绘并记录） | **已完成（仅语法对齐，2026-12-24）**：宽度/透明度/滚动跟随走官方 `animate_with`；条目为官方原子件 `row+text().truncate()` + 透明覆盖 canvas（focusable/keys/aria/activated）；popover 自绘阴影保留（官方 `.shadow_lg()` 有残影风险） |
| B4 快速打开（A9/A17/A25） | `shell/quick_open.rs` | 640 宽/顶部 10% 卡片、行两行文本+命中高亮、空态/截断提示 | 遮罩/卡片用官方 `overlay`/`animate`；输入 `text_input`；列表 `ui.list`+`scroll_to_row`；行用官方原子件组合 + `rich_text` 高亮；删手算滚动/淡入时钟/手绘行 | **保留自研（仅语法对齐，2026-12-24）**：淡入已官方 `animate_with`、分组标题画布被动化+主题字号、结果行已有 aria；行自绘两行文本+命中高亮与输入框键盘主流程（上下/Enter）保留，换官方 list/rich_text 会改视觉 |
| B5 图片 lightbox（A20） | `preview/lightbox.rs` | 全窗遮罩/居中图片/底部缩放条/拖动平移 | 遮罩用官方 `overlay` + `theme.scrim`；按钮官方 `button`（或局部自绘按 §3/§5）；`ui.pinch_on`/`ui.grab`；覆盖层前景色集中常量，不散落裸 hex | **已完成（仅语法对齐，2026-12-24）**：按钮容器 hover 官方、覆盖层 canvas 补 focusable/keys/aria+activated；遮罩/前景色集中 `scrim()/overlay_fg()`；遮罩自绘（官方 overlay 会改层级/视觉）、拖动平移保留（改 grab/pinch 会改行为） |
| B6 编辑页浮层（A18/A9） | `richtext/{selection_toolbar,slash_menu,inline_edit,popup_list,blocks}.rs` | 选区工具栏/斜杠菜单/行内公式/链接/代码语言条的位置与视觉 | 遮罩用官方 overlay 响应；按钮用官方 `button`（保持编辑器焦点用 `.tab_stop(false)`/回焦或 canvas §5 补齐）；列表行用官方原子件组合；阴影 `.shadow_*`；键盘 `take_key`/`key_pressed_on` | **保留自研（仅语法对齐，2026-12-24）**：浮层已官方 `ui.overlay`、阴影已 `.shadow`+`theme.shadow`、Esc 已 `take_key`；工具栏/弹层行非聚焦 canvas 是保持编辑器焦点与选区的刻意设计，保留并记录；`blocks` 操作按钮补 focusable/keys+activated |
| B7 面包屑（A10/A23） | `shell/title_bar.rs`、`gallery/breadcrumb.rs` | 现有截断/布局与视觉 | **待确认**：保留自研布局但项用官方原子件/补 §5 语义，或接受官方 `ui.breadcrumb` 默认观感 | **已补键盘/aria（2026-12-24）**；是否换官方 `ui.breadcrumb` 待确认（C） |
| B8 标题栏/侧栏拖宽（A6） | `shell/title_bar.rs` | 自绘标题栏布局、侧栏浮层/宽度动画 | 窗口按钮走 A1；拖宽保留自研把手但用 `ui.grab`/`set_cursor`/键盘步进；`show_window_menu`/`window_focused` | **已完成（仅语法对齐，2026-12-24）**：同 A6；拖宽保留自研把手（官方响应 + set_cursor），`drag_window()` 已内置右键系统菜单 |
| B9 转场（A15/A27） | `gallery/transition.rs` + `snapshot.rs` | 现有快照转场视觉/阶段 | **待确认**：保留快照但合成改官方 `ui.image(&bitmap)` + `animate_with`（删 `custom_area`/`App::paint` 直通），或改官方淡入淡出（视觉简化） | 待确认 |
| B10 编辑页输入（A11） | `editor/view/input.rs`、`richtext/input.rs` | 自绘编辑器/源码框 | `.ime()` + `ui.ime_on` + `p.ime()`/`ime.preedit()`/`p.ime_caret`；编辑键改 `ui.key_pressed_on` | **已完成（仅语法对齐，2026-12-24）**：IME 已用官方 `.ime()`+`ui.ime_on`+`p.ime()`/`ime.preedit()`/`p.ime_caret`；编辑键按到达顺序遍历 `input.keys` 是 IME/多键序列需要，保留并记录 |
| B11 阅读区命中层/大纲（A19/A14） | `workspace/reading_base/overlay.rs`、`outline.rs` | 自绘链接/任务/操作命中层与大纲 | 补 `.focusable().keys()`/aria/`ui.key_pressed_on`；大纲见 B3 | **已完成（仅语法对齐，2026-12-24）**：链接/任务/操作命中已 `focusable/keys/aria/key_pressed_on`；图片命中补 `focusable/keys/activated`；大纲条目见 B3 |
| B12 首页（A17） | `workspace/home.rs` | 现有窄列布局/最近列表视觉 | 行改官方原子件组合或 canvas 按 §5 补齐；`truncate_text` 改 `.truncate()` | **已完成（仅语法对齐，2026-12-24）**：主页行 canvas 已 `focusable/keys/aria/activated`；`truncate_text` 自绘截断保留（换官方 text truncate 会改视觉） |

## C. 待所有者确认（涉及观感变化）——已确认保留现状（2026-12-24，所有者验收通过）

1. 文件对话框（A5）：保留 `rfd`（不回官方 `FileDialog`）。
2. 转场（B9）：保留现有快照转场（不改官方淡入淡出 / `ui.image` 合成）。
3. 面包屑（B7）：保留自研布局 + 官方语法（不换官方 `ui.breadcrumb`）。

## D. 实施顺序与验收

1. **本轮**：B1 侧栏文件树样板（只改写法，视觉尽量不变）→ 编译 + `cargo test --workspace --locked` + 截图对照 → 所有者目测确认样板。
2. 确认样板后按 A1→A4→A6→A12→A13 基础层，再 B2~B12 逐项推进；每项单独提交、跑测试与截图对照；不改视觉（原子层仅允许官方默认小偏差）。
3. 每项完成后更新本清单状态与 CHANGELOG；收尾统一 `fmt`/`clippy`/`check-size`/`check-secrets`，验收后重建安装版。

## F. A1 实现记录：按钮/图标（2026-12-24）

- `ui/buttons.rs`：删自研 `ButtonResponse`/canvas 悬停气泡/手写 Enter+Space 激活；`icon_button` → 官方 `ui.button(tooltip).icon(icon).icon_only().ghost().small().tooltip(...)`（24×24）；`toolbar_button` → 官方 ghost medium（32×32，`.disabled(!enabled)`）；`sidebar_toggle_button` → 官方 `Sidebar`/`SidebarCollapsed` 图标按钮；返回 `Response`（官方 `clicked()` 已含键盘激活）。
- `ui/icons.rs`：删自研 `shapes_path`/笔画封顶/`paint_doc`；`paint` → 官方 `Painter::icon`，`icon` → 官方 `ui.icon(name).size(size).text_color(color)`；`md_base/paint.rs` 的 `DrawOp::Icon` 统一走 `p.icon`。
- 验收：`cargo test --workspace --locked` 全通过；截图 `tmp/shots/q197-a1-{doc-light,doc-dark,settings,gallery}.png` 目测正常（官方图标笔画略细、ghost 悬停为官方默认，属基础原子层允许的小偏差）。
- **A2 分段（同日）**：删除 `ui/segmented.rs`（468 行）与 `SEGMENT_INSET`；8 处调用点改官方 `ui.segmented(&mut value).aria_label(...).w_fill().children(|g| g.item(...))`。全量测试通过；截图 `tmp/shots/q197-a2-{appearance,translation}.png` 目测正常。

## E. 样板实现记录：侧栏文件树（2026-12-23）

- 文件：`crates/aimio-app/src/workspace/sidebar/paint.rs`（`render_row` 取代 `draw_row`）、`tree.rs`（`animate_with` 折叠 + 行调用 + 键盘激活）。
- 官方写法落点：
  - 行内容 = 官方原子件组合：`row` + 图标槽（`icons::icon`）+ `text().truncate()` + 截断后缀 `text_sm().muted()` + 官方 `icon_button`（行尾 `+`）；空态行 = `text_sm().muted().truncate()`。
  - 局部自绘仅两处：图标槽悬停时的旋转箭头（18×18 局部 canvas，`pointer_events_none`）；缩进竖线（1px `column` 色条，颜色取 `theme.accent.alpha`）。
  - 行响应 = 透明命中 canvas：`.focusable().keys(&[Key::Enter, Key::Space]).rounded(radius_sm).aria_role(Role::TreeItem).aria_label(...)`；键盘激活用 `ui.key_pressed_on(&response, Key::Enter/Key::Space)`；悬停/选中高亮取 `response.hovered()` + `nav_fill`。
  - 折叠进度：`ui.animate_with(("sidebar-fold", path), target, Motion::new(fold_seconds(motion)))` + 资料库 `sidebar-library-fold`；树内 `Presence` 与手写 `request_repaint` 已删除。
- 保留视觉：行高 30、高亮盒左右 14/内高 28/圆角 `radius_sm`、缩进（depth 2 起每级 +16）、图标槽 18 + 间距 4、hover 图标换旋转箭头、分组头/空态、行尾 `+` 位置、竖线位置与颜色、行高折叠裁剪。
- 验收：`cargo test --workspace --locked` 全通过；`scripts/check-size` / `check-secrets` 通过；截图对照
  `tmp/shots/q197-tree-light.png`、`tmp/shots/q197-tree-dark.png`（亮/暗侧栏树外观与基线一致）。测试适配：树行文本成为官方 Label 后与主区/面包屑同名 Label 重名，相关断言改按区域过滤（`layout.rs`、`gallery_list_view.rs`、`roots_tests.rs`、`phase17_home_quick_open.rs`）。
- 自检补强（同日）：首次提交只做目测未做像素核查，图标槽缺 `justify_center` 导致图标贴顶、与文字错位约 4.5px。已修 `paint.rs` 图标槽垂直居中，并新增像素回归测试
  `sidebar_tree::tree_row_icons_and_labels_align_vertically`（亮/暗两主题、主页/资料库/子目录/文件 4 行，按行背景差测图标与文字墨迹中心，断言差 ≤1.5px；已反向验证移除 `justify_center` 时测试失败）。

## G. A4 基础层悬停/按下 + 自绘图标恢复（2026-12-24）

- 悬停/按下统一官方语法（所有者确认换官方）：按钮类用官方 `ui.button` ghost 或官方容器 `.hover(|s| s.bg(theme.muted)).active(...)`；自绘 canvas 读 `p.response().hovered()`（官方 §3 示例），不再自管 `hover_shown`/`hover_commit` + `request_repaint`。
  - 落点：`ui/buttons.rs`（自绘 More/侧栏开关外层官方容器 hover/active）、`ui/components.rs`（下拉选项行 `.hover`）、`ui/provider_select.rs`、`gallery/list.rs`（行/表头 canvas `p.response().hovered()`）、`gallery/card/mod.rs`（悬停按钮 `.hover`）、`preview/lightbox.rs`（遮罩按钮 `.hover`）、`shell/title_bar.rs`（侧栏拖宽改 `motion::hover` 直接读 `grab.hovered()`；窗口控制按钮改 canvas `p.response().hovered()`）。
  - 仅剩 `gallery/breadcrumb.rs`、`shell/title_bar.rs` 面包屑文本变色保留 `hover_shown/commit`：官方容器 `.hover` 只能改 `Style`，不能改文本颜色（无视觉无感替代方案）。
- 恢复两处官方达不到精修要求的自绘图标（按官方 §5 语法：`canvas + focusable + keys + rounded + aria_role/aria_label + key_pressed_on + tooltip`；悬停高亮走官方容器 `.hover/.active`）：
  - 「更多」三点：官方 More 在 13~15px 下点太小几乎不可见，恢复自绘大三点。
  - 侧栏展开/收起按钮：官方 `Sidebar`/`SidebarCollapsed` 两态图标中心不齐，恢复自绘共用圆心；新增像素回归测试 `ui::buttons::sidebar_toggle_states_share_the_same_center`。
- 验收：`cargo test --workspace --locked` 全通过；截图 `tmp/shots/q197-a4-doc-{light,dark}.png` 目测正常。
- 后续微调（同日）：侧栏开关自绘外框上下压扁成矩形（宽 18 / 高 14，24 网格；竖线与三角同步收高），像素测试新增「宽 > 高」断言；自绘图标按钮的悬停/焦点高亮圆角由正圆改官方按钮同款 `theme.radius`（圆角矩形）；侧栏开关悬停色沿用原前景 0.06/0.10 叠加（侧栏底色即 `theme.muted`，官方 ghost `bg(muted)` 会不可见）。
- Bug 修复（同日，`gallery/card/mod.rs`、`ui/buttons.rs`、`shell/title_bar.rs`）：
  - 宫格卡片「⋯」点击中心无反应：内层自绘三点画布未设 `pointer_events_none`，点击中心被画布吃掉、只有容器边缘命中；已加 `pointer_events_none`，新增回归测试 `layout::card_more_button_opens_menu_from_its_center`（反向验证去掉该属性会失败）。
  - 锁按钮两态图标大小不一：官方 `Lock`/`Unlock` 外接尺寸不一致；新增 `ui::buttons::lock_button` 按官方 §5 自绘锁体+锁梁（解锁只去掉右腿），两态墨迹宽高一致；新增像素测试 `ui::buttons::lock_states_share_the_same_icon_size`。
- 运行期隐患快扫：app 非测试代码的 `unwrap/expect` 主要在测试模块；`unsafe` 仅 Win32 FFI（单实例/剪贴板/快照）；`command_choices::convert_spec` 的 `unreachable!` 为穷举分支，无新增运行期漏洞。
- 运行期隐患专项（同日）：
  - 修 `gallery/data.rs` 宫格快照窗口下溢：`first_row` 被钳到 `row_count` 且条目数不整除列数时 `entries.len() - start` 下溢（debug panic / release 切片越界）；新增 `grid_window` 钳制 start 到 len，回归测试 `gallery::data::tests::grid_window_clamps_past_last_row_without_underflow`；
  - 非测试 panic 源逐项复核（`transition`/`selection_toolbar`/`title_bar`/`translate`/`richtext` 的 expect 均有前置保证），字符串切片/下标/除零/下溢扫描其余均安全；
  - 新增回归测试 `tests/w5_table_lightbox.rs::lightbox_wheel_does_not_scroll_document_behind_it` 锁定 lightbox 打开时滚轮只缩放、不滚动背后正文。
- A13 主题 token 首批（同日）：`ui/components.rs`、`ui/provider_select.rs`、`settings/{settings_editor,settings_editor_models,settings_provider}.rs`、`preview/lightbox.rs`、`shell/quick_open.rs`、`workspace/{outline,status_bar}.rs`：裸字号 10/11/13/14/15 改 `theme.font_size(_sm)` 派生；`rounded(8)` 改 `theme.radius`；`rounded(6)` 收进 `tokens::RADIUS_ROW`；视觉数值不变。
- 状态/动效官方化（同日）：删除自管时钟 `ui/motion/presence.rs`（`Presence` + `ui.local` + 手写 `request_repaint`）；设置页左导航、主侧栏折叠、目录面板三处改用官方 `ui.animate_with`（`motion::fold`），目录面板透明度用 `motion::reveal(share)`；自动补帧/中途反向/`theme.motion=0` 到终态由框架处理。
- 键盘/无障碍/容器语法（同日）：
  - `ui/components.rs` 新增 `activated(ui, &response)`（官方 §5：点击或聚焦 Enter/Space）；
  - `workspace/home.rs` 主页动作/最近/快速打开行画布补 `.focusable().keys(&[Enter, Space])` 并改用 `activated`；
  - `shell/title_bar.rs` 窗口控制按钮画布补 `.focusable().keys(&[Enter, Space]).aria_role(Button).aria_label(...)` 与键盘激活，新增 `window-minimize/maximize/restore/close` 中英文案；
  - `ui/menu_system.rs` Esc 改 `ui.take_key(Key::Escape)`；`shell/quick_open.rs` 分组标题画布补 `pointer_events_none` 且字号改 `theme.font_size_sm`；
  - `shell/quick_open.rs` 入场淡入改官方 `ui.animate_with("quick-open-fade", ...)`（key 常驻：关闭时目标 0、打开时从 0 过渡，自动补帧；删 `quick_open_just_opened`/`quick_open_opened_at` 字段与手算 `ui.elapsed` 时钟）；
  - 容器/布局审计：`Style::` 直接构造仅见于官方 `ui.overlay(...).style(...)` API 与文档基座绘制；未发现绕过官方容器/布局语法的自造容器；
  - `workspace/outline.rs` 目录滚动跟随改官方 `ui.animate_with` 驱动进度（0→1 归一化后映射 offset；`from + (target-from)*t`，不把像素值直接喂给 `animate_with`——官方时长按数值跨度缩放）；打断/完成时用 `Motion::new(0.0)` 对齐进度；删 `scroll_motion::{FOLLOW_DURATION,follow_offset}`，`OutlineFollow` 只留 `from/target/last_written`；缓动用参数三次贝塞尔 `(1/3,1,2/3,1)` 精确等价 easeOutCubic；
  - `workspace/reading_base/shell.rs` 正文/译文跳转改官方 `ui.animate_with` 归一化进度（`JUMP_KEY`，0→1 映射 offset；校正/打断/完成时对齐进度；删 `ScrollJump::started`/`Instant`、`ease_out_cubic`/`jump_offset`）；`docs/architecture/{02-app-modules,03-motion-library}.md` 同步删除 `Presence`/`presence.rs` 旧描述；
  - 组合控件键盘/无障碍补全（同日）：目录条目（`workspace/outline.rs`）、文档/宫格面包屑（`shell/title_bar.rs`、`gallery/breadcrumb.rs`）、`ui/components.rs::icon_select` 触发与选项、`ui/provider_select.rs` 触发与选项，统一用透明覆盖层 canvas 承载 `focusable/keys(Enter,Space)/aria_role/aria_label` 与 `activated`（视觉不变）；`ui/menu_system.rs::dropdown` 打开条件改 `components::activated`，支持画布触发器键盘打开；新增测试 `ui::menu_system::tests::canvas_dropdown_opens_with_keyboard_and_selects`；`reading_base::tests` 脚注测试按正文区筛选 Link（面包屑现为 Role::Link）；
  - 测试适配：`tests/layout.rs` 统计顶栏应用按钮时排除窗口控制按钮（Role::Button 新增）。
