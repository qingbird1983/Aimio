# 22-cpui 官方优先对齐调研（2026-12-18）

- 状态：定稿
- 日期：2026-12-18
- 关联：[research/21](21-cpui-0.4-upgrade-evaluation.md) · [Q-161 方案](../plans/q-161-cpui-official-alignment.md) ·
  [ADR-0007](../adr/ADR-0007-cpui-dependency-for-remote.md) · [settings-models](../ui/settings-models.md) ·
  [roadmap](../roadmap/00-roadmap.md) Q-160 / Q-161
- 何时读：准备改 cpui 快照、给 cpui 加方法、做模型配置/添加服务面板、文件对话框、或评估
  “官方控件做不出这个外观”之前

## 1. 结论摘要

1. **“模型配置弹窗限制 512 宽”是调研不充分得出的误判**：当时只看了 `Ui::dialog`（固定
   `DIALOG_WIDTH = 512`），没有继续查官方 `Sheet` / `Drawer` / `FloatingPanel` / `Overlay` 与自定义组件路径。
2. **Winc 和 plinth 的大面板设置不是靠某个固定宽度对话框**：两者都有自己的渲染/布局层，
   设置页整块卡片由应用自己按常量与窗口尺寸计算（Winc：独立设置窗口默认 800×560，最小 660×480；
   plinth：窗口内居中卡片 720×520、外边距 32，可改独立设置窗口，最小 620×410），配置子页直接在卡片内切换。
3. **文件选择窗口同理**：Winc / plinth 没有走 cpui 的 `FileDialog`，而是应用层直接调 `rfd`
   （Windows 上是 `IFileOpenDialog` / `IFileSaveDialog` COM 现代对话框，含选文件夹）。我们的调用语法本身是
   cpui 官方示例写法，但选错了工具；应改用/对齐 `rfd` 方案，删掉给 cpui 打的 `IFileDialog` 补丁。
4. cpui 0.4.0 仍然是开放的：除了内置组件，还有 `Sheet`（可设尺寸的模态大面板）、`Drawer`、`FloatingPanel`、
   `overlay` 与 `canvas` / 自定义 `Widget`。**官方优先**的顺序应是：
   官方现成组件 → 官方另一种机制 → 应用层自定义组件 → 最后才是快照补丁/上游。
5. 本地补丁按此重新归因：`Slider::label`、文件对话框、输入框焦点环、下拉宽度、胶囊按钮、未使用的内置控件
   样式等多数可以删除或改应用代码；真正需要保留/推上游的是富文本逐 run 样式等少数官方公共接口缺口。

## 2. cpui 0.4.0 官方能力事实（源码核对）

| 能力 | 公开 API / 行为 | 关键限制 |
|---|---|---|
| 模态对话框 | `ui.dialog(key).title(...).children(...)`；scrim、Esc、焦点陷阱、`open_dialog/close_dialog/dialog_dismissed` | 宽度由 `popup.rs` `DIALOG_WIDTH = 512.0` 固定（`theme.wider(512)` 只随文字缩放），无公开宽度方法；只有 `title / children / children_with_viewport` |
| 模态侧面板 | `ui.sheet(key).title(...).description(...).side(Side).size(Length).children(...)` | 与 `dialog` 共用同一 dialog key 状态；宽度（左右侧）或高度（上下侧）可设，默认 384/320，最大受窗口 − 边距限制；从窗口边滑入，不是居中卡片；内容列不自带滚动，需要自己套 `ui.scroll()` |
| 模态底部面板 | `ui.drawer(key).title(...).description(...).w(Length).children(...)` | 内容列默认宽 480、可设 `.w(...)`；全窗宽底部面板 + 居中内容列，高度随内容，可拖拽关闭；适合较矮任务 |
| 浮动面板 | `ui.floating_panel(&mut at).title(...).w(Length).resizable(&mut size).min_size(...).closable()` | 应用保存位置/尺寸；可拖动/缩放、内容自动滚动；**非模态**（源码文档明说 “Unlike a dialog, it blocks nothing”） |
| 自由浮层 | `ui.overlay(Place::...)` / `ui.overlay_for(&anchor, place)` + 自定义容器/`canvas` | 可任意定位/设宽；但公开 API 没有通用模态原语（scrim + 焦点陷阱 + `Role::Dialog` + modal 标记只在私有 `modal()` 里），需要自己补齐 |
| 自定义组件 | 组合 `Widget`；`canvas` / `custom_area` 自绘；`Element::aria_label/aria_description/aria_role/aria_value`、`.focusable().keys()`、`Canvas::ime()` | 官方指南允许；复杂控件需自己实现键盘、焦点、读屏、IME、状态 |
| 输入框去边框 | `TextInput::unframed()` + 外层容器 `focus_within(|s| s.border/ring)` | 官方文档明确给应用自绘边框/焦点框的用法；带框输入框没有关焦点环开关 |
| 下拉/弹出 | `ui.popover(&trigger).w(width)`、`ui.dropdown_menu(&trigger)`、`ui.context_menu(&target)` | Popover 可设宽度，文档说明内选 `menu_item` 会关闭；DropdownMenu 无宽度；ContextMenu 只由目标自身右键触发 |
| 文件对话框 | `ui.show_file_dialog(key, FileDialog::open/save/folder)` | Windows 实现为传统 `GetOpenFileNameW/GetSaveFileNameW`，文件夹选择是旧式 `SHBrowseForFolderW`；无自定义文件选择器扩展点 |
| 富文本 | `ui.rich_text` + `TextRun::{font_weight, italic, mono, text_color, muted, underline, line_through, bg, tabular_nums}`；整段 `.text_size/.text_sm/.line_height` | 无逐 run 字号缩放、基线偏移、背景圆角/水平 padding/边框 |
| 图标 | `IconName` + `Painter::icon`；`cpui-icons` 固定几何/笔画 | 无笔画宽度、图标几何参数；自定义只能 canvas 重画 |

## 3. Winc / plinth 的做法（源码核对）

> 路径见 `local/paths.md`。Winc 为 GPL-3.0-or-later：只读参考思路，禁止复制代码；plinth 为 Apache-2.0，可参考。

### 3.1 大面板设置页

| 项目 | 形态 | 尺寸 | 实现 |
|---|---|---|---|
| Winc | **独立设置窗口**（`open_settings_window`，`settings_only` 窗口），非主窗口内模态 | 默认 `SETTINGS_W=800 × SETTINGS_H=560`（随 100% 缩放），窗口最小 `660×480`；卡片由 `settings_card(window, offset)` 取 `min(800, 窗宽−64) × min(560, 窗高−64)`，居中并可拖动偏移 | 自绘 UI（`winc-backend`/`cpui-render`）；左侧导航 + 右侧内容；子页（如字体/主题/扩展详情）在卡片内容区内切换；不依赖 cpui `Dialog` |
| plinth | **窗口内居中大卡片**（带背景 scrim，`view/settings.rs`），或独立设置窗口（`settings.standalone`） | 卡片默认 `SETTINGS_W=720 × SETTINGS_H=520`，边距 32，居中；最小卡片随窗口裁剪；独立设置窗口最小 `620×410` | 自绘 UI（`plinth-cpui`/`plinth-render`）；左导航 180 宽 + 右内容；字体/主题/Agent 等子页在卡片内切换；不依赖固定宽度对话框 |

两者的小型确认/表单弹窗也用各自 `DialogLayout` 自算宽度（Winc：询问 520、rebase 640、`DIALOG_W` 460；
plinth：询问 520、默认 `DIALOG_W` 460 等），并统一按窗口裁剪。**没有任何一处是“框架只给 512 所以只能 512”**。

### 3.2 文件选择窗口

- 两者在 `Cargo.toml` 的 `[target.'cfg(windows)'.dependencies]` 直接依赖 `rfd = { version = "0.15", default-features = false }`。
- 打开文件 / 另存为 / 选文件夹统一走 `rfd::FileDialog::{pick_file, pick_folder, save_file}`；
  Winc 在 `app/workspace/files/pick.rs` + `windows/file_dialog.rs` 里处理：独立 STA 线程初始化 COM、
  弹窗期间禁用并恢复主窗口、恢复前台、把 `main` 作为 dialog parent；plinth 在 `files/picker.rs` 里起线程、
  `set_parent` 并等待结果回传事件。
- 结论：cpui 内置文件对话框不是唯一道路；我们应改为应用层 `rfd`（可直接对齐 plinth 的 Apache-2.0 做法，
  Winc 的窗口/COM 经验只学习思路不抄代码），删掉 cpui 的 `folder → IFileDialog` 补丁。
- **2026-12-23 修订（ADR-0022，取代 ADR-0012）**：R1~R6 严格对齐 cpui 官方默认实现，所有者确认接受
  官方传统对话框观感；文件对话框回到 `ui.show_file_dialog` + `file_dialog_outcome`，删除 `rfd`。上述结论作废。

## 4. 本地补丁归因（按“先查官方”重排）

| 归因 | 补丁 | 处理方向 |
|---|---|---|
| **A. 官方已有接口，我们用错/另造** | `Slider::label` | 改调用点为官方 `.aria_label(...)`，删补丁 |
| | `ui/text.rs` 仅注释差异 | 直接删 |
| **B. 官方另有机制或指南可做，改应用代码** | 模型配置/添加服务 512 弹窗 | 官方 `Sheet`（`.size(960)`）等大面板，见 Q-161 方案；不再把 512 当限制 |
| | 文件夹/文件对话框补丁 | 应用层 `rfd`（对齐 Winc/plinth），删 cpui `IFileDialog` 补丁 |
| | `TextInput::focus_ring(false)` | 官方 `unframed()` + 容器 `focus_within`；设置编辑器已有此用法 |
| | `DropdownMenu::width` | 官方 `Popover::w(width)` + 菜单项，或接受默认宽度 |
| | `open_context_menu_at` | 让接收右键的响应直接配 `context_menu(&target)`；More 菜单让触发控件在菜单期间保持挂载走 `dropdown_menu/popover`；仍不行再考虑 `overlay` 自绘菜单或上游 |
| | `Button` 6 个覆写方法 / 图标档 | 代码块胶囊等按官方自定义组件指南在 `aimio-app` 写小 `Widget`/canvas（含焦点/键盘/读屏），或退回官方按钮变体 |
| | 内置控件默认色/间距/图标盒（Menu/Segmented/Button 等） | 先删未直接使用的（Tabs/Collapsible/Breadcrumb/Tree/Table/Sidebar 的补丁）；仍要的用主题 token、应用自定义组件或上游 |
| **C. 官方 0.4.0 真缺，或属自定义视觉** | RichText 逐 run 样式（font_scale/baseline_shift/bg_radius/pad_x/border） | 官方无；选项：接受简化、canvas 自绘行内、或留最小补丁并提上游 |
| | 图标笔画 1.25px、More 图标点几何 | 官方固定；自绘图标/上游/接受官方 |
| | 内置复杂控件内部样式 | 官方无逐实例开关；主题/自写控件/上游，不建议长期改快照内部 |

## 5. “模型配置 512”复盘

- `docs/design/ui/settings-models.md` §5 当时写的是：cpui `Dialog` 宽度固定 512、公开方法只有
  `title/children`，所以“先用 512 宽实现，下一轮再做两栏”。这只核对了 `Dialog` 一个 API，就得出
  “cpui 不支持大面板”的结论，漏查了 `Sheet` / `Drawer` / `FloatingPanel` / `overlay` / 自定义组件，
  也没看 Winc / plinth 如何做设置大面板。
- 修正：512 只是 `Ui::dialog` 的缺省/固定宽度；大面板可选官方 `Sheet::size`（模态、可配宽），
  或像 Winc/plinth 那样在应用层设计设置页子页/自定义卡片；如坚持“居中 960 模态”，还可以给上游提
  `Dialog` 宽度参数（小改动、对社区有价值）。
- 具体选型与布局见 [q-161 方案](../plans/q-161-cpui-official-alignment.md) §3（备选留档）。
- **2026-12-18 所有者裁决**：模型配置与添加模型商面板已经精修、当前满足需要，**暂不重构替换**；这两个案例
  只作为“很多限制不是框架的、是没仔细研究方法”的例子。§3 方案转为后期需要时再单独立项重评；
  本次保留的是“先查官方”的方法原则与更正记录。

## 6. 未决/风险

- 模型配置最终形态：已裁决暂不重构，方案留档顺延（见 §5 末尾）；不阻塞当前工作。
- 引入 `rfd` 属于新增依赖，按 `adr/README` 门槛 #3 已立项并写 ADR-0012；Windows 线程/COM/主窗口恢复按
  Winc/plinth 经验实现（只学思路不抄 GPL 代码）；**2026-12-18 所有者已启动迁移：W2 已落地、W3 部分完成**
  （见 [q-161 方案 §4.3](../plans/q-161-cpui-official-alignment.md)），所有者实机验收通过（无明显变化），
  安装版已重建（0.1.0 未升）。
- 自绘控件必须补齐官方指南 §5/§6 的键盘、焦点、屏幕阅读器、IME；不能只为外观省事。
- 其余修复性补丁（文件对话框/焦点环/下拉宽/按钮等）的收敛候选见 q-161 W2~W5，待所有者决定是否实施/排期。
- 本轮只完成调研与设计，不改应用代码、不改 main；Q-160 分支上的 cpui 快照仍是待验收状态。
