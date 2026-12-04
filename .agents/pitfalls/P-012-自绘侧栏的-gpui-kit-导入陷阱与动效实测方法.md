# P-012-自绘侧栏的-gpui-kit-导入陷阱与动效实测方法

## 现象

Q-016 自绘侧栏 / 顶栏时连续踩到四类问题（T1 阶段 / Windows / gpui-kit 0.12 + gpui-pre 0.3.15）：

1. 一批 API「找不到」：`PathPromptOptions`、`.id()`、`IconName::FolderPlus`、
   `overflow_y_scrollbar()`、`cx.theme().destructive`。
2. 折叠 / 展开与侧栏收缩「看起来没有过渡」——截图里只有首尾两态。
3. computer-use 没有 `hover` / `move_mouse`，无法让两行同时出现高亮去量 2px 间隙。
4. 侧栏不透明度三档（40 / 72 / 100）实测只差 3 个色阶，设置项等于没有。

## 根因

1. **导入路径**：`gpui_kit::gpui` 就是 crate 自身（`pub use crate as gpui`），所以 gpui 的类型
   （`PathPromptOptions` / `Hsla` / `Animation`）要从 `gpui_kit::gpui` 导入；`StatefulInteractiveElement`
   在 `gpui_kit` 顶层；滚动是 `gpui_kit::component::scroll::ScrollableElement` 的
   `.overflow_y_scrollbar()`；语义色走 `cx.theme().semantic_tokens().colors.destructive`。
   **图标**：`gpui_kit::component::IconName` 只是 106 个默认子集，完整目录 1830 个在
   `gpui_kit::assets::IconName`，用 `Icon::default().path(name.path())`（`path()` 是 inherent method，
   不需要 `IconNamed` trait），并注册 `gpui_kit::assets::AllAssets`。
2. **过渡其实在跑**：`with_animation` 正常，只是 200ms 的动画被 ~300ms 的截图间隔整段跳过。
   另外 `PIL.ImageGrab`（GDI BitBlt）对 GPUI 这类 GPU 渲染窗口会返回**陈旧帧**——动画期间完全看不到
   中间态，静止后才更新；computer-use 的 Windows.Graphics.Capture 截图才是实时的。
3. computer-use 的工具集只有 `click / drag / scroll / press_key / type_text / set_value /
   perform_secondary_action / run_steps`，没有 hover。
4. 主题的 `sidebar` token 只比窗口背景浅 5 个色阶（250 vs 255），半透明混合后差异被压缩。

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

## 预防

- 写 gpui-kit 代码前先确认三件事：类型来自 `gpui_kit::gpui`（= crate 自身）、trait 在顶层还是
  `component::` 下、图标是默认子集还是 `assets::` 全量目录。
- **动效类交付不要凭单张截图判定「没有过渡」**：先确认截图工具是否会返回陈旧帧（GDI BitBlt 会），
  再把时长临时放大抓中间态，抓到后改回。
- 像素级验收用原生分辨率截图（`SetProcessDPIAware`），缩放截图（computer-use 会缩到 1155 宽）
  只能做目视，量不出 2px 这类数值。
- 颜色类设置项上线前先量三档极值的实际色值，确认跨度肉眼可辨——主题 token 之间可能只差几个色阶。

## （如复发）再次发生记录

- 2026-12-04：首次记录（Q-016 侧栏 + 顶栏视觉基线重做）。
