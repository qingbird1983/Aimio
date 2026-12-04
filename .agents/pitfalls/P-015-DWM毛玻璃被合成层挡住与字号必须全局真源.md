# P-015：DWM 毛玻璃被合成层挡住；字号必须全局真源

> **坑 1 的结论已被 [P-016](P-016-真窗口毛玻璃的三层判定与动画状态缓存.md) 推翻**：合成链可透，
> 真因是场景里盖了不透明层（根/主区铺底、壁纸贴图层）。这里的"DirectComposition 输出不透明"不作数，
> 保留原文只为记录误判过程；坑 2、坑 3 仍然有效。

**日期**：2026-12-05（Q-017 二次返工）

## 坑 1：DWM 调用成功 ≠ 用户看得见毛玻璃

`WindowBackgroundAppearance::Blurred` 在 Windows 后端确实调用
`set_window_composition_attribute(hwnd, Some((0,0,0,0)), 4)`，运行时 `set_background_appearance` 也可用；
我据此判定"毛玻璃做出来了"，但所有者复验依旧是纯色侧栏。

**真机定位方法**（比读源码更可靠）：
1. 用 ctypes/GDI 抓屏（本会话安全策略拦 `Add-Type`，改用 Python `ctypes` + `BitBlt` + `GetDIBits`，
   手写 BMP/PNG 头存盘，再用图片查看器看）。
2. **把窗口移到有辨识度的壁纸区域**——若背后是白色窗口/纯色，即使透明也看不出。
3. 分别试 `DWMWA_SYSTEMBACKDROP_TYPE = 2(Mica) / 3(Acrylic)`、`DWMWA_USE_HOSTBACKDROPBRUSH`、`SetWindowCompositionAttribute(state=4)`。
4. 结果：本机 build 26300 上述调用 `hr=0`，但侧栏仍是纯浅灰；`GetWindowCompositionAttribute` 返回 0。
   根因是 gpui-pre 0.3.15 的 DirectComposition 交换链把内容输出为不透明，DWM 背景透不出来。

**结论与做法**：
- 不要只凭"API 存在 + 调用成功"就宣布视觉完成，必须有真机截图证据。
- 确定性替代：`glass.rs` 启动时用 `reg query HKCU\Control Panel\Desktop /v Wallpaper` 读一次壁纸路径，
  侧栏叠 `img(path)` + 半透明着色层；开关与不透明度即时可见。窗口层 `Blurred` 保留，框架修复后自动叠加真模糊。
- 别再每帧调 DWM 或起子进程读壁纸——前者用 `applied_glass` 去重，后者只在 `App::new` 读一次。

## 坑 2：字号 / 字重跟着感觉给，全局必然不统一

初版设置页出现 15 SEMIBOLD 行标题、13 说明、14 按钮、13 分组、22 页标题混用，
中文 SEMIBOLD 明显发黑发粗；主页又是另一套。**参考项目的真源**是 quiet-md
`src/theme.rs` 的 `ui_font() = 13 / ui_font_small() = 12`、`src/settings.rs` 的页标题 22 / 分组 13、
`src/sidebar.rs` 的行文字常规。

**做法**：新建 `typography.rs` 定义 `TEXT=13 / TEXT_SMALL=12 / SECTION=13 / TITLE=22`
与 `ROW_WEIGHT=MEDIUM / HEADING_WEIGHT=SEMIBOLD`，主页 `ROW_TEXT`、主页菜单 `MENU_TEXT`、
设置页所有 `text_size` 全部改成引用它；正文不再用 SEMIBOLD。

## 坑 3："焦点环"要分清是选中项高亮还是点击焦点

所有者说的"选中态高亮"是**点击后的一圈焦点环**（focus ring），不是列表选中项高亮。
来源有两处：gpui-kit `InputState` 的 `focus_bordered`（构建输入框时关掉），
以及下拉触发器在 `is_open` 时改边框色（改成只换底色）。
定位关键词：`focus_ring` / `focus_bordered` / `is_open` / `border_color`。
