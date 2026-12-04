# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-017 设置页二次返工：五条外观硬要求**；看板 Q-001 ~ Q-012、Q-015、Q-016 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016 ✅**；**Q-017 🔄 二次返工已交付、待所有者复验**（初版与一版返工均目测不通过）。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见 phase-2 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（五条反馈逐条落地）

- **① 返回动画与左栏顶部**：`App.skip_rail_anim: Cell<bool>` 让从设置页返回时跳过侧栏宽度动画，不再从左侧划入；
  设置页左栏顶部改成与主页顶栏同位置（右上角返回按钮 + 后面 `PanelLeft` 展开/隐藏图标），
  「设置」文字移到导航分组上方（13 SEMIBOLD）。
- **② 输入框焦点环**：三处 provider 输入框（base_url / model / api_key）加 `.focus_bordered(false)`，
  点击后不再有一圈选中焦点。
- **③ segmented 加深并统一**：主页与设置页 segmented 轨道底色统一为
  `title_bar::SEG_TRACK_ALPHA = 0.85`（原 0.5 太浅），不再各写各的。
- **④ 毛玻璃（第二次更正）**：真机实测证明 DWM 窗口层方案在本机**无效**——`Blurred` / `MicaBackdrop` /
  `DWMWA_USE_HOSTBACKDROPBRUSH` 调用都成功，但把窗口移到蓝色壁纸区后侧栏仍是纯色；
  gpui-pre 0.3.15 的 DirectComposition 把内容输出为不透明。改走确定性方案：`glass.rs` 启动时读一次系统壁纸，
  侧栏叠「壁纸贴图 + 半透明着色层」，开关与不透明度即时可见；窗口层 `Blurred` 保留待框架修复。
  实测方法与证据见 P-015。
- **⑤ 全局字体规划**：新增 `typography.rs` 作为唯一真源——正文 13 / 次要 12 / 分组 13 / 页标题 22，
  行标题 MEDIUM、分组与标题 SEMIBOLD（原设置页 15 SEMIBOLD 行标题过粗）。主页 `ROW_TEXT`、
  主页菜单 `MENU_TEXT`、设置页全部 `text_size` 均改为引用它。依据 quiet-md `theme.rs`/`settings.rs`/`sidebar.rs`。

## 验收证据（分级，不混用）

- **passed**：`cargo fmt --check`、clippy `-D warnings`、全工作区 test、check-size、check-secrets 全绿。
- **passed**：真机截图定位毛玻璃失效点（窗口移到壁纸区仍纯色）；DWM 三种模式逐一试过。
- **blocked**：GUI 视觉 / 交互的最终复验（本会话无桌面交互工具，安全策略拦截 UI 自动化程序集加载）；
  壁纸贴图毛玻璃的实际观感必须由所有者在自己机器上目测。
- **not run**：真机 `Ctrl+,` 组合键（工具局限，历史遗留）。

## 下一步（按优先级，注明阻塞项）

1. **所有者复验 Q-017 二次返工**（非阻塞但不建议跳过）：返回动画、顶部图标位置、输入框焦点环、
   segmented 深浅、字体粗细、毛玻璃开关与滑块对左栏的即时反馈。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
3. **backlog 候选**（无阻塞）：编辑后长帧 P95 44~80ms、侧栏宽度拖拽、侧栏树虚拟化与键盘导航、
   关窗时落盘进行中的翻译、自绘无边框窗口、下拉出场动效、真 DWM 模糊（框架修复后）。

## 未决问题

- **Q-017 二次返工视觉验收 blocked**：待所有者目测；壁纸贴图毛玻璃依赖当前壁纸，换壁纸后自动跟随
  （启动时读一次，需重启应用才会更新）。
- 窗口层 `Blurred` 保留但当前不产生可见效果——框架修复后可叠加，见 P-015。
- 下拉出场动效未做（gpui-kit Popover 关闭即移除），已记已知限制。
- 侧栏树未虚拟化、无键盘导航 —— backlog。
- `Ctrl+,` 的自动化按键验证未做（工具局限）——真实键盘待所有者确认。
- 窗口标题不再显示在标题栏上；顶栏提示超长会被截断——已记为已知限制。
- 未来的所见即所得编辑模式接入时，翻译冻结规则要按同一口径补上。
- 编辑后长帧归属未定位 —— backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-015（本轮新增，最重要）**：① DWM API 调用成功 ≠ 看得见毛玻璃，必须真机截图 + 把窗口移到有辨识度的背景上验证；
  ② gpui-pre 0.3.15 DirectComposition 会挡住 DWM backdrop，确定性替代是壁纸贴图 + 半透明着色层；
  ③ 字号 / 字重必须全局真源（`typography.rs`），正文不要 SEMIBOLD；
  ④ "选中态"先分清是选中项高亮还是点击焦点环（输入框 `focus_bordered` / 触发器 `is_open` 边框）。
- **P-014**：① 已有成型 UI 时新页面必须复用主页真源，禁止另造第二套几何 / 色阶 / 控件；
  ② 「框架没有 X」要同时查元素级 API、窗口层 API、参考实现源码；
  ③ 视觉硬指标（2px）落到结构（30/28 双层行），不靠常量凑；④ 下拉比较值与显示文案必须分离。
- **P-013**：① `Styled::w/h/min_h` 收 `Length`，必须 `px(...)`；② `cx.subscribe` 回调 4 参数；
  ③ `.on_click/.hover` 需 `StatefulInteractiveElement`；④ 返回 `impl IntoElement` 的辅助函数不能链式 `.child()`；
  ⑤ `base::Popover::trigger_with` 是 FnOnce、`content` 是 Fn；⑥ 自绘 UI 及时拆分守 600 行。
- **P-012**：① 类型路径——gpui 在 `gpui_kit::gpui`，`StatefulInteractiveElement` 在顶层，滚动在
  `component::scroll::ScrollableElement`，`on_double_click` 在 `base::InteractiveElementExt`；
  ② 动效不要凭单张截图判定；③ 像素级验收用原生分辨率；④ 颜色类设置项先量三档极值；
  ⑤ 自绘下拉用 `base::Popover::trigger_with` + 受控 `.open(bool)`。
- **P-011**：① 带 `&App` 的回调先问是否在 render 期间被调用；② 组件文案走组件自己 i18n 表；
  ③ 键位用 `Kbd::binding_for_action`。
- **P-010**：① 带 session 的后台任务作废与落盘分离；② 持有 `&mut App` 的 listener 里不能 `entity.read/update`；
  ③ 路径经 `workspace::native()` / `absolute()` 归一。
- **P-009**：改 README 前按代码核实；Edit 匹配含全角标点的长表格行偶发 0 匹配——换短锚点。
- **P-008 ~ P-001**：见各文件（HUD MAX 陷阱 / 落盘取编辑器当前值 / 字节偏移 / release trait 等）。
- 旧实例占用 `target/{debug,release}/loommd.exe` 会让链接失败——重编前 `taskkill //F //IM loommd.exe`。
- `cargo xtask` alias 固定 release；gpui-fps HUD 锚右下并设 `frame_budget`。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖；不引入 tokio；网络只在 translate。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃真实 exit code。
- 单文件 600 行是 check-size 硬上限：持续长大的模块按职责拆。
