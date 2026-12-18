# 方案：cpui 只作 UI 核心，非常规/难定制控件由 aimio-app 自研

- 状态：已确认并按阶段实施；**P0 完成、P1（NavRow 统一 + 应用层 Segmented）已验收、P2（按钮与图标）已完成
  （待验收）、P3（应用层菜单系统）已完成（待验收）、P4（自研行内富文本）已完成（待验收）、P5（编辑器共享编辑命令 +
  右键菜单）已完成（待验收，2026-12-18）**；全部阶段已提交，待所有者验收
- 日期：2026-12-18
- 关联：[Q-161 方案](q-161-cpui-official-alignment.md) · [research/22](../research/22-cpui-official-alignment.md) ·
  [ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [ADR-0011](../adr/ADR-0011-self-built-source-editor.md) ·
  [ADR-0012](../adr/ADR-0012-file-dialogs-via-rfd.md) · [architecture/02](../../architecture/02-app-modules.md) ·
  [roadmap Q-161](../roadmap/00-roadmap.md) · [ui/components.rs](../../../crates/aimio-app/src/ui/components.rs)
- 何时读：准备给 cpui 快照加补丁、设计/新增任何界面控件、决定“用官方组件还是自研”、或做 Q-161 后续迁移前

## 1. 背景与原则（所有者纠正记录）

前几轮把 Q-161 落成了“先留 10 个补丁，再按工作量劝接受官方默认”，并出现“先动一处设置导航、边做边谈”的做法。
所有者的真实原则是：

1. **cpui 是 UI 核心，这个定位不改**：窗口、事件循环、输入/快捷键、IME、焦点、无障碍树、布局/滚动/浮层定位原语、
   字体测量、CPU 渲染、canvas/Painter、剪贴板与平台桥接由 cpui 提供。
2. **通用常规控件可以用官方默认，但不改官方内部样式**：外观可接受的常规控件（输入框、复选/单选/开关、滚动/列表、
   标准对话框等）直接用官方默认实现。
3. **非常规、按本仓设计系统定制、或官方难定制的控件，一律在 aimio-app 用 cpui 核心公开能力自研**：
   包括左侧导航、分段控件、胶囊/图标/工具条按钮、菜单行与菜单面板、图标笔画、Markdown 行内富文本排版等。
   自研控件必须补齐与官方同等的契约：鼠标/键盘（含 Enter/Space/方向键）、焦点与焦点环、无障碍角色/名称/值、
   禁用/只读、提示、输入法（文本控件）、减少动效；不能只因“官方省事”或“改动小”而留快照补丁。
4. **只有真正的内核/公共 API 缺口才考虑临时补丁**：需 ADR 登记 + 上游候选 + 明确退出条件；视觉偏好不进入快照。
5. **Markdown 渲染排版既定全自研**：不仅是块布局，行内 run 排版（字号缩放、上下标基线、kbd 边框、高亮圆角等）
   也应归 `aimio-app/preview`，不再改 cpui `rich_text` 内部。
6. **流程**：先出系统方案与阶段边界，所有者确认后再动代码；不再东补一处西补一处。既有侧栏文件树/Opposite
   教训：官方组件省事，但不适合的组件就该完整推翻重做。

## 2. 现状盘点：哪些自研、哪些仍依赖官方

### 2.1 已自研（不依赖相关官方样式补丁）

- Markdown 解析、块分发/排版（`preview/*` 的表格、代码块、公式、Mermaid、SVG、Callout、HTML、脚注等）。
- 文档侧栏树（`workspace/sidebar/*`：`ui.list` + canvas 自绘行）、源码编辑器（`editor/*`：canvas + IME，ADR-0011）、
  宫格卡片/缩略图/转场（`gallery/*`）、设置卡片/行容器与主题 token（`ui/components.rs`、`ui/tokens.rs`）。

### 2.2 仍依赖官方组件 / 剩余快照补丁（0 个源码文件；P4 完成时点）

| 补丁/依赖 | 应用里实际用到的地方 | 当前性质 | 目标处置（阶段） |
|---|---|---|---|
| `ui/rich_text.rs` + `rich.rs` + tests | `preview/` 5 文件 9 处 `ui.rich_text`：正文段落、表格单元格、HTML、代码行、脚注 | 官方缺逐 run 字号/基线/圆角/内边距/边框 | **已完成 P4**：应用层 `preview/inline_text/` 自研行内富文本替换，补丁已删 |
| `ui/button.rs` | 24 处 `ui.button(...)`（常规文字按钮）+ 代码块胶囊 6 覆写 | 外观偏好 + 胶囊/工具条覆盖 API | **已完成 P2**：常规按钮恢复官方默认；胶囊/图标/工具条按钮改 `ui/buttons.rs` 自研，补丁已删 |
| `ui/menu.rs` + `style.rs`（`Style::item`） | 17 处 `ui.menu_item`、5 处 `dropdown_menu`、3 处 `context_menu`；菜单行与设置左导航行高/底色 | 菜单行外观/图标档/`icon_lit`；`Style::item` 行高/底色 | **已完成 P3**：应用层 `ui/menu_system.rs` + `ui/menu_row.rs` 替换全部菜单/下拉/右键菜单，补丁已删 |
| `ui/segmented.rs` | 10 处 `ui.segmented`：顶栏布局、设置主题/侧栏/译文/宽度、更多菜单宽度等 | 标签颜色偏好 | **已完成 P1**：应用层 `ui/segmented.rs` 自研组件替换全部 10 处，补丁已删 |
| `ui/icon.rs` | 62 处 `ui.icon(...)`（实际调用 21 处）+ 官方控件内部图标 | ≤20px 笔画封顶 1.25px | **已完成 P2**：应用自绘 `ui/icons.rs::paint`（`shapes()`/`placement()` + Painter），补丁已删；菜单图标 P3 自研后回到 1.25，其余官方控件内部图标保持官方默认（18px 线宽 1.5） |
| `ui/popup.rs`（仅 `open_context_menu_at`） | 宫格卡片右键/装饰层、悬停 More 按钮点开菜单，2 处 | 官方菜单只能在目标自身右键打开 | **已完成 P3**：应用层 `MenuSystem::open_at` 替代，补丁已删 |
| `ui/sidebar.rs` | 设置页左侧 8 项导航（原 `ui.sidebar_item`） | 外观/图标档偏好 | **已完成 P1**：统一 `ui/components.rs::nav_row`，补丁已删 |
| `ui/components.rs::nav_action_row` | 设置返回、文档侧栏底部设置入口 | 自研行但无键盘/读屏语义 | **已完成 P1**：已并入 `nav_row`（`Role::Link`、Enter/Space、焦点环） |
| 下拉/菜单宿主 | `icon_select` / `provider_select` 触发器自绘，面板改走应用层 `menu_system`（`MenuBuilder::custom` + 固定宽）；`more_menu` 头部使用应用层 `segmented` | 自研触发器 + 自研菜单壳 | **已完成 P3**：全部迁入 `ui/menu_system.rs`，无官方菜单调用残留 |

### 2.3 源码编辑器与右键菜单（本次问题专项）

- 源码编辑器是 ADR-0011 的**完全自研 canvas 编辑器**（`editor/view` + `editor/model`），没有用 cpui 编辑器/textarea：
  使用的是 cpui 内核的 `canvas`/`Painter`、IME（`ime_on`/`set_ime_caret`）、焦点、无障碍角色/值、剪贴板/上下文宿主原语。
- 当前右键菜单 `editor/view/mod.rs::context_menu` 通过 `ui.context_menu(&canvas)` 声明，子项是应用层自己给的，
  目前只有：粗体、行内代码、链接、翻译选区；**确实缺**剪切/复制/粘贴/全选/撤销/重做及其禁用态。
- 键盘侧已有 Copy/Cut/Undo/Redo/SelectAll（`editor/view/input.rs`），粘贴经 IME；菜单与键盘逻辑尚未抽成同一命令层。
- **结论**：给编辑器右键菜单加复制/剪切/粘贴/全选/撤销/重做是应用层声明菜单项与命令，不需要给 cpui 打补丁；
  在 P3 换成应用层菜单系统、并在 P5 抽共享编辑命令（键盘与菜单同路径）。

### 2.4 允许继续直接用的官方组件（默认外观可接受）

`TextInput`（含 unframed 用法）、`Checkbox`/`Radio`/`Switch`、`Scroll`/`List`、官方 `Dialog`/`Alert`/`Sheet`
模态壳、tooltip、标准按钮（仅普通文字按钮，默认样式）以及 cpui 的定位/浮层/字体测量/平台原语。
若这些以后需要非标准外观，也按本方案在应用层包壳/自研，不改官方内部。

## 3. 目标架构与模块设计

```text
cpui（UI 核心，干净上游，零样式补丁）
  ├─ 窗口/事件/输入/快捷键/IME/焦点/无障碍树/布局/滚动/浮层定位/canvas/Painter/字体测量/剪贴板
  └─ 通用常规控件（默认外观）：TextInput / Checkbox / Radio / Switch / Scroll / List / Dialog / Alert / Sheet / Tooltip / 标准 Button

aimio-app
  ├─ ui/tokens.rs                  唯一视觉 token
  ├─ ui/components.rs · controls   自研设计系统控件（P1~P3）
  │    ├─ NavRow                  导航行（设置左导航、底部设置入口、设置返回统一）
  │    ├─ Segmented               分段控件（roving focus / 方向键 / Home-End / Enter-Space）
  │    ├─ Button / PillButton / IconButton / ToolbarButton
  │    ├─ icons::paint            基于 cpui-icons 公开 Shape 数据的自绘图标（可设笔画上限）
  │    └─ MenuModel / MenuPanel / MenuRow / MenuHost
  ├─ preview/inline_text          自研行内富文本引擎（P4：run 解析→测量→折行→绘制→链接命中/选区）
  ├─ preview/*                    既有自研块排版/表格/代码/公式/Mermaid/HTML/脚注（不改官方）
  ├─ editor/*                     自研源码编辑器 + 共享编辑命令（P5）+ 右键菜单（用应用层 Menu）
  └─ 各领域视图（workspace/gallery/settings/shell）
```

### 3.1 自研控件统一契约（每个控件必须满足）

- 交互：hover/pressed/disabled/selected；鼠标点击；键盘 Tab 聚焦、Enter/Space 激活；分组控件支持方向键/Home/End。
- 无障碍：`aria_role`、`aria_label`/`aria_value`、当前项语义、禁用态；焦点环（键盘聚焦可见，遵循 theme ring）。
- 反馈：tooltip、快捷键提示、只读/禁用原因；必要时 reduced motion 直接到位。
- 文本类必做 IME；所有自研控件走 `canvas`/公开控件原语，不访问 cpui 私有内部。
- 每控件配套 Harness 测试：指针路径、键盘路径、aria 名称/角色、禁用态、像素布局标准（如 `sidebar_standard`）。

### 3.2 P1：导航行与分段控件

- `NavRow`：以 `settings_nav_row` 为基线抽成通用 `nav_row(ui, icon, label, selected, ...)`，统一设置左导航、设置返回、
  文档侧栏底部设置入口；保留 28 行高 + 上下 1 留白、`nav_fill`、`nav_icon_slot`、`NAV_GAP`；支持 Enter/Space 与 `Role::Link`。
- `Segmented`：应用层自研（track + items，自绘高亮滑块/底色），支持左右/Home/End 移动、Enter/Space/点击选中、
  disabled、aria radio 组角色与名称；替换 10 处 `ui.segmented`（含 `more_menu` 头部）。自研过程中不再改 `ui/segmented.rs`。
- **P1 落地记录（2026-12-18）**：`nav_row` 已统一设置左导航 8 项、设置返回与文档侧栏底部设置入口；
  `ui/segmented.rs` 已替换全部 10 处，`third_party/cpui/.../ui/segmented.rs` 恢复上游 0.4.0 原样；
  `ui/segmented` 两条 Harness 单测 + `sidebar_standard` 键盘激活测试通过；门禁 `fmt` / `clippy` / `test` /
  `selfcheck --shots` / `check-size` / `check-secrets` 通过，9 张离屏图已重出。

### 3.3 P2：按钮与图标

- 常规文字按钮（取消/保存/更新等）改用官方 Button 默认外观（接受官方 hover/文字色默认），删除 6 个覆写调用。
- 应用层 `PillButton`（代码块标题栏语言/复制胶囊）、`IconButton` / `ToolbarButton`（顶栏、侧栏、设置行尾等）：
  canvas + Painter 或透明交互壳 + 自绘视觉，保留焦点/键盘/aria/tooltip/加载态；替换 `icon_button`/`toolbar_button`/`more_button`
  对官方 Button 内部样式的依赖。
- 图标：`ui::icons::paint(name, rect, color, max_stroke)` 用 `cpui_icons::IconName::shapes()` + `placement()` 在
  `Painter` 上绘制 Line/Circle/Arc，统一笔画上限；替换应用 62 处 `ui.icon`（官方控件内部图标保持官方默认）。
  先做 W0 小验证：确认 `Shape` 数据覆盖全部应用所用图标与像素对齐，再替换。
- **P2 落地记录（2026-12-18）**：
  - W0：`ui/icons.rs::paint` 对全部 `IconName::ALL` 构图描边无异常；与补丁版官方 `p.icon` 对照（16px：Close 4/52、
    Check 6/41、Refresh 7/83 像素仅抗锯齿/交点微差），形状、位置、1.25 线宽一致。
  - 新增 `crates/aimio-app/src/ui/icons.rs`：`paint(p, name, rect, color, scale)` 用 `shapes()` + `placement()`
    构造单条 Path（圆头圆角描边、物理像素对齐、≤20px 封顶 1.25），`icon(ui, name, size, color)` 占位控件替换
    应用全部 21 处 `ui.icon`；`nav_row`/`segmented`/侧栏树行/首页行内自绘图标同步切换。
  - 新增 `crates/aimio-app/src/ui/buttons.rs`：`icon_button`（24）/ `toolbar_button`（32，含 More 三点）/
    `sidebar_toggle_button`（32）自研 canvas 按钮，统一 `Role::Button` + tooltip 作名称/提示（`ui.tooltip`）、
    `focusable` + Enter/Space 键盘激活、焦点环、圆形气泡 hover/pressed、disabled 样式（当前调用点无禁用/加载）；
    `pill_button` 自研代码块胶囊（自绘底色/`icons::paint`/文字，颜色/尺寸由 `preview/code.rs` 传入），
    `language_pill` 非交互胶囊仍用 row/text 容器。
  - `ui/components.rs` 保留 `icon_button`/`toolbar_button`/`sidebar_toggle_button` 路径 re-export；`icon_select`、
    `provider_select` 等图标改 `icons::icon`；`preview/code.rs` 6 个 Button 覆写调用移除。
  - 恢复 `third_party/cpui/.../ui/button.rs`、`ui/icon.rs` 上游 0.4.0 原样：补丁 **8 → 6 文件（+200/−10）**；
    常规文字按钮走官方默认（含官方图标默认线宽 1.5，菜单图标待 P3 自研回到 1.25）。
  - 测试：`ui::icons` 3 条单测（线宽封顶/全部图标墨迹/占位控件）；`ui::buttons` Harness 测试（role 名称、
    指针点击、Enter/Space 激活胶囊按钮）；全量测试与 9 张离屏图通过，另出代码块/顶栏 hover 图目测。待所有者验收。

### 3.4 P3：应用层菜单系统（已完成，2026-12-18 待验收）

- 模块：`ui/menu_system.rs`（或 `ui/menu/`）：
  - `MenuModel`：`MenuEntry`（label/icon/shortcut/checked/toggled/danger/disabled/separator/自定义头部）+ 触发方式
    （`AtPoint` 右键/More 按钮、`Anchored` 下拉）。
  - `MenuHost`/`MenuPanel`：在 cpui 公开 `overlay`/定位原语上用应用 `MenuRow` 自绘面板与行；
    支持 Up/Down/Home/End/Enter/Space/Esc、外部点击关闭、焦点进入/归还、hover/按压、禁用、快捷键标签。
  - 应用状态挂 `App`（或 `ui.local` 状态 + App open 字段），不再依赖 cpui 的 `context_menu`/`dropdown_menu` 内部状态，
    因此自然获得“在任意点打开菜单”（替代 `open_context_menu_at`）。
- 迁移所有现有菜单：顶栏更多菜单（含宽度分段头部）、卡片右键/More 菜单、侧栏行菜单、编辑器右键菜单、设置服务商菜单、
  `icon_select`/`provider_select` 下拉面板。范围不含子菜单（当前应用未使用）；若未来需要再在模型上扩展。
- 删除 `ui/menu.rs`、`style.rs`、`popup.rs` 三补丁。
- **P3 落地记录（2026-12-18）**：
  - 新增 `crates/aimio-app/src/ui/menu_system.rs`（`MenuSystem` 挂 `App::menu`、`MenuBuilder`、`Item`、`dropdown`/`context`、
    `MenuSystem::open_at`、`MenuPanelWidget`）与 `ui/menu_row.rs`（`MenuRowWidget`：18px 图标盒、`icons::paint` 1.25 笔画、
    `nav_fill` 高亮、快捷键/勾选/危险/禁用、`Role::MenuItem` + focusable + keys），测试在 `ui/menu_system_tests.rs`；
    菜单系统单测覆盖指针选中、禁用不触发、键盘 Home/End/Enter、Esc、外部点击不穿透、焦点归还与 `Role::Menu`。
  - 全量迁移：`shell/more_menu.rs`（`MenuBuilder::custom` 页宽分段 + 固定 216 宽）、`shell/title_bar.rs`、`shell/menu.rs`
    （新增 `fill_entries`/`shortcut_text`）、`workspace/sidebar/tree.rs`、`gallery/mod.rs` + `gallery/grid.rs` +
    `gallery/card/mod.rs` + `gallery/snapshot.rs`、`editor/view/mod.rs`、`settings/settings_provider.rs`、
    `ui/components.rs::icon_select`、`ui/provider_select.rs::select`、`settings/mod.rs`、`settings/settings_translation.rs`；
    删除 `workspace/sidebar_row.rs`；应用层已无 `menu_item`/`dropdown_menu`/`context_menu`/`menu_separator`/
    `close_popover`/`open_context_menu_at` 调用。
  - `third_party/cpui/.../ui/menu.rs`、`style.rs`、`ui/popup.rs` 恢复上游 0.4.0 原样：快照补丁 **6 → 3 文件（+141/−4）**；
    菜单图标回到 1.25 笔画。编辑器右键菜单动作在 P3 曾过渡为执行前临时置 `source_editor.focused = true`，P5 已改共享命令层并移除。
  - 验收：fmt/clippy/test --workspace/selfcheck --shots/check-size/check-secrets 通过；9 张离屏图重出，另出
    `tmp/shots/more-menu.png` 目测菜单面板/分段头部正常。
  - 回归修复（合入 main 后，2026-12-18）：`shell/more_menu.rs` 的 `m.custom` 闭包曾 `move` 捕获 `width`（`BodyWidth`）
    副本，页宽四档点击只改副本不写回配置；已改为借用外层 `width` 并新增四档点击单测。

### 3.5 P4：预览行内富文本引擎

- 新 `preview/inline_text/`：输入为样式化 run（weight/italic/mono/scale/baseline_shift/bg/bg_radius/pad_x/border/
  text_color/underline/strike/link key），输出折行后的段落布局并绘制。
- 复用 cpui 核心：`FontSystem::measure/metrics`、`Painter::text/rounded/line/stroke_path`、`canvas` 焦点/aria/选区；
  折行支持中英混排与现有换行边界，处理双向文本策略（至少不劣于当前 `ui.rich_text`）；链接命中/点击沿用
  `LinkClick`/`clicked_key` 语义，可选文本保留选区与复制。
- 替换 5 个文件 9 处 `ui.rich_text`（`md_view`、`table`、`html`、`code`、`footnote`）；分批：先段落→表格/HTML→代码/脚注；
  每批对照离屏图与测试，最终删除 `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs` 三个补丁。
- 这是风险最高阶段（折行/双向/选区/链接命中/缓存），需独立测试（含 CJK/英文/超链接/脚注上下标/kbd/行内代码/高亮/表格）。
- **P4 落地记录（2026-12-18）**：
  - 新增 `crates/aimio-app/src/preview/inline_text/`：`mod.rs`（`InlineUi`/`InlineRun` 构建器与 `InlineParagraph`
    放置；`w_fill`/`w`/`line_height`/`text_size`/`text_color`/`text_align`/`truncate`/`selectable`/`clicked_key`）、
    `layout.rs`（run 样式解析、`Measure`、片段/链接几何、`hit` 字节映射、双向行 clusters 重排）、
    `wrap.rs`（与 cpui 同口径的测量与折行：`icu_segmenter` UAX#14 + 中英混排 + 全角标点夹挤 + 行首禁则 +
    字素拆分 + 硬换行 + 截断省略号）、`paint.rs`（背景/边框/选区/字形/删除线/省略号/链接下划线）、
    `state.rs`（全局单例选区：拖选、双击选词、三击/Ctrl+A 全选、Ctrl+C/Copy 复制）；测试在 `tests.rs`。
  - 替换 5 文件 9 处 `ui.rich_text`：`md_view.rs`（2）、`table.rs`（1）、`html/mod.rs`（4）、`code.rs`（1）、
    `footnote.rs`（1）；`md_inline.rs` 的 `render_children`/`render_cell_runs`/`render_runs_weighted`、`html::inline_runs`/
    `push_piece`、`code::push_line_runs` 改用 `InlineUi`/`InlineRun`；`code.rs`/`table.rs`/`footnote.rs`/`md_view.rs` 接入模块。
    链接仍返回 `Option<String>` 键（点击命中 + Enter/Space 键盘激活 + `Role::Link`；每链接首片段为可聚焦/无障碍热点，
    其余行片段只接鼠标）；可选文本经画布手势拖选与复制，段落 `Role::Label` + `aria_value` 全文。
  - `third_party/cpui/.../rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs` 恢复上游 0.4.0 原样：
    快照补丁 **3 → 0 源码文件**（`third_party/cpui` 与上游 0.4.0 一致；后续升级 = 替换快照 + 跑门禁）。
  - 依赖：`aimio-app` 直接依赖 `icu_segmenter = 2`（`compiled_data`）与 `unicode-segmentation = 1`，与 cpui 同版本同特性，
    均为 Cargo.lock 既有包（无新增包）；已登记 `standards/02` 附录 A。新增模块登记 `architecture/02`。
  - 测试：`ui::inline_text` 9 条（中英折行不超宽、CJK 禁则标点不居行首、截断省略号、上下标字号/基线偏移、命中字节映射、
    双向混合行、Harness 链接点击/Tab+Enter/Space、拖选+Ctrl+C 复制、双击/Ctrl+A 全选与剪贴板）；全量测试通过；
    `selfcheck --shots` 9 图通过，`document`/`preview` 图目测：kbd 边框圆角、行内代码胶囊、H₂O 下标、x² 上标、链接与表格正常
    （与旧图差异为新版本按设计样式正确渲染上标/kbd 边框；`gallery` 缩略图因 `xtask samples` 重写样本目录顺序而变化，
    新图卡片/缩略图正常）。已知边界：双向行以段落基础字体 clusters 近似混合字体宽度；跨行链接仅首片段可键盘聚焦。
  - 回归修复（交付后）：不可选段落（缩略图等纯展示）的正文画布改为 `pointer_events_none()`（passive）且不建链接
    热点——否则画布盖住卡片命中层，点缩略文字打不开文档；与 cpui `rich_text` 不可选时不注册 widget 同口径。
    新增 `tests/gallery_card_click.rs` 回归。可选正文的拖选/链接交互不变。
  - 回归修复（合入 main 后，2026-12-18）：`InlineParagraph` 折行宽度改用 `ReadingStyle.content_width`（不再依赖
    `ui.available_width()` 首 pass 回退窗口宽）：表格列宽/单元格、md 段落/标题、HTML 段落/标题/表格、代码块行宽
    全部显式传入；引用/列表/callout/脚注按缩进递减、缩略图用缩略内容宽。消除长表格/长文档向上跳页与滚到底回弹
    （窗口化高度表回填不再逐 pass 振荡）；新增 `workspace/panes_tests.rs` 两条回归，9 张自检截图逐字节不变。

### 3.6 P5：编辑器共享编辑命令与右键菜单

- 新增 `editor/commands.rs`（命名待定）：`cut/copy/paste/select_all/undo/redo/toggle_wrap/insert_link/translate_selection`，
  统一处理选区、只读、dirty、复制写剪贴板（`ui.copy_text`）、粘贴读 `ui.clipboard_text()`/IME 文本；
  键盘路径（`editor/view/input.rs`）与右键菜单共用这一份实现，消除两份逻辑。
- 右键菜单项（应用层 `MenuRow`）：撤销/重做（看可用栈）、剪切/复制（有选区且可写/可读）、粘贴（可写且剪贴板有文本或允许尝试）、
  全选、分隔、粗体/行内代码/链接、翻译选区；右键保留选区/移动光标规则沿用现有逻辑。
- 新增 Harness 测试：右键菜单条目/禁用态、执行后编辑内容与剪贴板输出、只读文档禁用、键盘快捷键同路径回归。
- **P5 落地记录（2026-12-18）**：
  - 新增 `crates/aimio-app/src/editor/commands.rs`：`EditorCommand`（Cut/Copy/Paste/SelectAll/Undo/Redo/Bold/Code/Link/
    Translate）与 `App::run_editor_command(ui, command, pasted)`——集中门控 `available`（运行中/只读、选区、撤销/重做栈、
    翻译 inflight）与执行（`ui.copy_text`、`ui.clipboard_text()`/IME 粘贴文本、`editor_replace`、`wrap_plan`/`link_plan`、
    选区恢复、dirty 刷新、选区翻译后台任务）；`EditorState::can_undo/can_redo`。
  - 键盘路径（`editor/view/input.rs`）：`Key::Undo/Redo/Copy/Cut/SelectAll` 与 IME 粘贴统一走 `run_editor_command`；
    `editor/editor_commands.rs` 的全局快捷键包装（`toggle_selection_wrap`/`insert_selection_link`/`translate_selection`）
    保留聚焦门控并委托到共享命令层（`wrap_selection`/`link_selection`）；移除全局快捷键与菜单两份逻辑。
  - 编辑器右键菜单（`editor/view/mod.rs::context_menu`）补全为：撤销/重做、剪切/复制/粘贴/全选、加粗/行内代码/插入链接、
    翻译选区；各项由 `EditorCommand::available` 驱动禁用态，图标 `Undo/Redo/Scissors/Copy/Clipboard/SquareCheck/...`，
    快捷键提示 `Ctrl+Z`/`Ctrl+Shift+Z`/`Ctrl+X`/`Ctrl+C`/`Ctrl+V`/`Ctrl+A`；去掉 P3 过渡的 `source_editor.focused = true`
    hack（菜单关闭时由 P3 `MenuSystem` 把焦点归还编辑器画布）。新增 i18n 文案 `menu-undo`/`menu-redo`/`menu-cut`/
    `menu-copy`/`menu-paste`（zh-CN + en-US）。
  - 修复：编辑器 `handle_input` 的鼠标按下开始选区改为检查 `canvas.pressed()`（画布自身接到按下），否则点击覆盖在
    画布上的菜单项时会把选区折叠成光标（菜单存在于画布上方时必须按命中目标判断）。
  - 测试：`editor::commands` 3 条单测（可用性/只读/运行中、包裹选区与恢复、粘贴换行与替换选区）；新增
    `crates/aimio-app/tests/editor_menu.rs` 3 条 Harness 测试（菜单条目/禁用态/复制/剪切/撤销/重做/全选/焦点归还、
    加粗/行内代码/链接经菜单执行并保持选区、键盘 Ctrl+C/X/Z/Y 与输入同路径）；既有 `source_editor`/`layout`
    `editor_context_menu_offers_selection_commands` 等全量通过。fmt/clippy/test --workspace/selfcheck --shots/
    check-size/check-secrets 通过。
  - 说明：离屏 Harness 的 `ui.clipboard_text()` 回退到系统剪贴板（cpui offscreen 平台行为），菜单粘贴的跨帧读剪贴板
    不在 Harness 断言（`paste_text` 已单测；剪贴板输出由 Copy/Cut 测试覆盖）；只读/运行中禁用由命令层单测覆盖
    （菜单禁用态与其共用 `EditorCommand::available`）。

## 4. 阶段计划与完成定义

| 阶段 | 范围 | 删除的快照补丁 | 验收 |
|---|---|---|---|
| P0 | 冻结：不再加控件样式补丁；确认本方案；决定 `4f7fb2d` 保留或回退 | 无 | 所有者确认方案 |
| P1 **（已完成）** | `NavRow` 统一（含设置导航/返回/底部入口）+ 应用层 `Segmented` 替换 10 处 | `ui/segmented.rs`（`ui/sidebar.rs` 已删） | Harness 指针/键盘/aria/禁用 + `sidebar_standard` + shots |
| P2 **（已完成，待验收）** | 自研 `PillButton`/`IconButton`/`ToolbarButton` + 应用图标绘制；常规按钮走官方默认 | `ui/button.rs`、`ui/icon.rs`（已删，补丁 8→6 文件 +200/−10） | `ui::icons`/`ui::buttons` 单测（角色名称/点击/键盘/线宽）+ 代码块/顶栏截图目测 |
| P3 **（已完成，待验收）** | 应用层菜单系统（模型/面板/行/状态）+ 迁移全部 17 menu_item/5 dropdown/3 context/编辑器/更多菜单/下拉选择 | `ui/menu.rs`、`style.rs`、`ui/popup.rs`（已删，补丁 6→3 文件 +141/−4） | 键盘上下/Enter/Esc/外部点击/焦点归还/禁用/aria + 菜单截图 |
| P4 **（已完成，待验收）** | 自研 `preview/inline_text/` 行内富文本引擎替换 9 处 `ui.rich_text` | `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`（已删，补丁 **3→0** 文件） | 折行/链接/选区/双向/上下标/kbd/表格/脚注测试（9 条新增 + 全量）+ 全页面 shots |
| P5 **（已完成，待验收）** | 编辑器共享编辑命令 + 右键菜单补齐（剪切/复制/粘贴/全选/撤销/重做 + 现有项） | 无（依赖 P3 菜单） | 右键菜单/只读/剪贴板/快捷键单测（`editor::commands` 3 + `tests/editor_menu.rs` 3 + 既有全量） |

**完成定义**：`third_party/cpui/` 只剩干净上游 0.4.0（0 个本地补丁文件，或最多一个已登记退出条件的上游内核 API 临时补丁）；
后续升级 = 替换快照 + 跑门禁，不再手工重放样式 diff；所有自研控件有键盘/读屏/禁用契约测试。

每阶段单独提交、单独验收（fmt/clippy/test --locked/selfcheck --shots/check-size/check-secrets + 所有者 UI 目测），
不一次性大爆炸重写；阶段未验收前保留前一版可用。

## 5. 风险与缓解

- **行内富文本 P4**（最大风险）：折行、中英混排、双向文本、链接命中、选区复制与性能；先建独立模块与基准测试，
  按批替换、保留旧实现直到对照通过；必要时缓存按段落 key 命中（复用现有 math/inline 缓存思路）。
- **菜单 P3**：焦点归还、外部点击/Esc、浮层层级、滚动区域内的定位（侧栏/卡片）；模型与绘制分离，Harness 覆盖
  键盘与点击；先用 `MenuModel` 单测再上 UI。
- **按钮/图标 P2**：图标 `Arc`/`Circle`/`Line` 的像素对齐与笔画；用 `cpui_icons` 公开 `shapes()`/`placement()` 做小验证，
  对照现有截图；不达标就接受官方线宽并删除 `icon.rs` 补丁（不恢复改官方内部）。
- **可访问性/键盘/IME 一致性**：每个自研控件落 `role/aria_label/aria_value/current/disabled` 与焦点环、Enter/Space、
  方向键；测试写入 `sidebar_standard`/`input_and_dialogs`/专门控件测试。任何控件缺契约不能算完成。
- **临时补丁**：P4/P2 完成前保留的官方补丁仅作过渡，已登记在本方案与快照清单，不能新增样式修改。

## 6. 所有者确认记录

- 2026-12-18：所有者确认按本方案作为 Q-161 后续正式实施设计（P0→P5），并保留 `4f7fb2d` 设置页左导航自研作为 P1 起点。
- 常规文字按钮接受官方默认外观；P3 菜单自研；P4 行内富文本与 P5 编辑器右键菜单纳入同一计划。
- 每阶段单独提交、单独验收；P1 已验收（2026-12-18 所有者“其它通过”），P2/P3/P4/P5 已完成并提交、待验收。
