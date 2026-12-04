# P-012-自绘侧栏的-gpui-kit-导入陷阱与动效实测方法

## 现象

Q-016 自绘侧栏 / 顶栏时连续踩到四类问题（T1 阶段 / Windows / gpui-kit 0.12 + gpui-pre 0.3.15）：

1. 一批 API「找不到」：`PathPromptOptions`、`.id()`、`IconName::FolderPlus`、
   `overflow_y_scrollbar()`、`cx.theme().destructive`、`on_double_click`。
2. 折叠 / 展开与侧栏收缩「看起来没有过渡」——截图里只有首尾两态。
3. computer-use 没有 `hover` / `move_mouse`，无法让两行同时出现高亮去量 2px 间隙。
4. 侧栏不透明度三档（40 / 72 / 100）实测只差 3 个色阶，设置项等于没有。
5. 隐藏系统标题栏后，自绘的最小化 / 最大化 / 关闭按钮点不动（如果整条顶栏都标了拖拽区）。
6. 图标没有悬停说明；`gpui-component` 的 `ManagedTooltipExt` 是 `pub(crate)`，外部挂不上 tooltip。

## 根因

1. **导入路径**：`gpui_kit::gpui` 就是 crate 自身（`pub use crate as gpui`），所以 gpui 的类型
   （`PathPromptOptions` / `Hsla` / `Animation` / `WindowControlArea`）要从 `gpui_kit::gpui` 导入；
   `StatefulInteractiveElement` 在 `gpui_kit` 顶层；`on_double_click` 在 `gpui_kit::base`
   （`InteractiveElementExt`，只对 `Stateful<E>` 实现）；滚动是
   `gpui_kit::component::scroll::ScrollableElement` 的 `.overflow_y_scrollbar()`；语义色走
   `cx.theme().semantic_tokens().colors.destructive`。
   **图标**：`gpui_kit::component::IconName` 只是 106 个默认子集，完整目录 1830 个在
   `gpui_kit::assets::IconName`，用 `Icon::default().path(name.path())`（`path()` 是 inherent method，
   不需要 `IconNamed` trait），并注册 `gpui_kit::assets::AllAssets`。窗口控制图标是
   `WindowMinimize` / `WindowMaximize` / `WindowRestore` / `WindowClose`。
2. **过渡其实在跑**：`with_animation` 正常，只是 200ms 的动画被 ~300ms 的截图间隔整段跳过。
   另外 `PIL.ImageGrab`（GDI BitBlt）对 GPUI 这类 GPU 渲染窗口会返回**陈旧帧**——动画期间完全看不到
   中间态，静止后才更新；computer-use 的 Windows.Graphics.Capture 截图才是实时的。
3. computer-use 的工具集只有 `click / drag / scroll / press_key / type_text / set_value /
   perform_secondary_action / run_steps`，没有 hover。
4. 主题的 `sidebar` token 只比窗口背景浅 5 个色阶（250 vs 255），半透明混合后差异被压缩。
5. **hit test 是「先注册者胜」**：Windows 的 `WM_NCHITTEST` 回调遍历
   `window_control_hitboxes`（注册顺序 = 元素树顺序，父先子后），返回**第一个**覆盖该点的区域。
   整条顶栏标 `WindowControlArea::Drag` 的话，子按钮即使自己标了 `Min` / `Max` / `Close` 也会被父容器
   的 Drag 抢先 → 系统当成 `HTCAPTION`，按钮点不动。
6. **tooltip 用 gpui 原生 API**：`InteractiveElement::tooltip(build)`（`build: Fn(&mut Window, &mut App)
   -> AnyView`）+ `tooltip_show_delay(Duration)`，默认延迟 `DEFAULT_TOOLTIP_SHOW_DELAY = 500ms`。
   内容用 `gpui_component::tooltip::Tooltip::new(text).build(window, cx)`，要显示真实快捷键就
   `.action(&Save, None)`（内部走 `Kbd::binding_for_action` 读实际绑定）。
   `gpui-component` 的 `ManagedTooltipExt` 是 `pub(crate)`，只有组件自己的 `Button::tooltip()` 可用——
   自绘按钮不要为了 tooltip 换成 `Button`（会丢掉 Quiet 几何）。

## 修复

1. 导入按上面四类归位；图标改走 `assets::IconName` + `AllAssets`（`boot.rs`）。
2. **验证动效的手法**：临时把 `FOLD_MOTION` / `RAIL_MOTION` 改成 2000ms，用 computer-use 连拍
   6 张（每张 ~400ms）看中间态，确认渐进后改回 200 / 260ms。实测折叠底边 168 → 157 → 132 → 120 → 0，
   展开反向，侧栏宽度 277 → 235 → 152 → 65 → 12 → 2.5——三条过渡全部生效。
3. **触发 hover 的替代**：`scroll` 到目标点（滚轮注入会带鼠标移动，gpui 的 hover 随之更新）；
   `drag` 从行外拖到行内也能移动指针且**不触发行的 click**（down / up 不在同一 hitbox）。
   量像素用原生分辨率：`SetProcessDPIAware()` + `GetWindowRect` + `ImageGrab.grab(bbox)`（窗口静止时可靠）。
4. 侧栏底色改用 Quiet 基准 `#EFF0F1`（`sidebar.rs::rail_base`，暗色仍用主题 token）：
   三档实测 100 → `(239,240,241)`、72 → `(243,244,245)`、40 → `(249,249,249)`，跨度 10 个色阶。
5. **隐藏系统标题栏**：`WindowOptions { titlebar: Some(TitlebarOptions { appears_transparent: true, .. }) }`
   （默认是 `appears_transparent: false` → 系统标题栏保留）。之后三件事必须自绘：
   - 拖拽区**只覆盖空白处**（面包屑 + 消息那一条 `flex_1` 容器），按钮区域不标 Drag；
   - 控制按钮自己画图标，标记 `WindowControlArea::Min` / `Max` / `Close`——系统认领后负责按下态与动作，
     关闭仍会走 `on_window_should_close`（未保存确认不会被绕过）；
   - 双击最大化：Windows 由 `HTCAPTION` 交给系统，**不要**再自己加 `on_double_click`（会双触发）；
     macOS 没有这套机制，用 `cfg!(target_os = "macos")` 分支补 `window.titlebar_double_click()`。
   设置页整页替换主区（没有文档顶栏），拖拽区与控制按钮要在它的顶栏里补一份。
   实测：拖拽窗口位移与注入量一致、双击最大化到 2816×1248、双击还原、最小化 `IsIconic` 为真、
   关闭弹出「保存改动？」。
6. **图标气泡**：自绘按钮直接挂原生 `.tooltip(|window, cx| Tooltip::new(text).build(window, cx))`，
   需要快捷键就 `.action(&Save, None)`；`icon_button` 参数因此超过 7 个，加
   `#[allow(clippy::too_many_arguments)]`（与 `render_row` 同例）。

7. **自绘下拉菜单**：组件版 `Popover::trigger` 要求 trigger 实现 `Selectable`，自绘按钮做不到；
   用 `gpui_kit::base::Popover::new(id).anchor(Anchor::TopRight).open(bool).on_open_change(...)` +
   **`.trigger_with(impl FnOnce(bool, &Window, &mut App) -> AnyElement)`** 传自绘 trigger。
   content 签名 `FnOnce(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> E`。
   菜单条目要「左图标 + 文字 + 右勾」时，勾选位固定宽度并 `justify_center`，未选中留空以保持文字对齐。
   **菜单打开时不要在 trigger 上挂 tooltip**——气泡会盖住菜单右上角（用 `.when(!is_open, ...)` 包住）。
8. **只读编辑器**：gpui-kit 的 `Editor` 是 `.readonly(bool)`（不是 `read_only` / `disabled`），
   光标仍可移动但输入被拒——实测翻译进行中注入 `ZZZTEST` 无效。
9. **状态维度别自己加**：本项目曾自作主张加了「右栏内容（预览 / 译文）」一维，与布局组职责重叠，
   所有者指出「预览归布局组，翻译只管译文」——**新增状态维度前先问它属于哪个已有分组**。

## 预防

- 写 gpui-kit 代码前先确认三件事：类型来自 `gpui_kit::gpui`（= crate 自身）、trait 在顶层 /
  `component::` / `base::` 哪一层、图标是默认子集还是 `assets::` 全量目录。
- **动效类交付不要凭单张截图判定「没有过渡」**：先确认截图工具是否会返回陈旧帧（GDI BitBlt 会），
  再把时长临时放大抓中间态，抓到后改回。
- **像素级验收用原生分辨率截图**（`SetProcessDPIAware`），缩放截图（computer-use 会缩到 1155 宽）
  只能做目视，量不出 2px 这类数值。
- 颜色类设置项上线前先量三档极值的实际色值，确认跨度肉眼可辨——主题 token 之间可能只差几个色阶。
- 隐藏系统标题栏属于「一处改动牵三处」：拖拽区、控制按钮、双击分支；改动后逐项实测
  （拖拽位移、最大化 / 还原、最小化、关闭是否仍走确认），不要只看截图。

## （如复发）再次发生记录

- 2026-12-04：首次记录（Q-016 侧栏 + 顶栏视觉基线重做）。
- 2026-12-05：补充自绘 Popover 下拉、编辑器只读、状态维度归属（Q-016 翻译组重做）。
