# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-017 三次返工：真窗口毛玻璃 + 返回动画 + 设置页布局**；看板 Q-001 ~ Q-012、Q-015、Q-016 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016 ✅**；**Q-017 🔄 三次返工待所有者复验**（初版、一版、二版返工均目测不通过）。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见 phase-2 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **① 真毛玻璃（第三次更正）**：删掉 `glass.rs` 里的壁纸贴图层，改回系统合成器（DWM Acrylic）。
  根因不是 "DirectComposition 挡住"，而是场景里盖了不透明层：一次是根/主区铺底，一次是后来自己贴的壁纸图。
  现在侧栏只铺 `rail_base().alpha(rail_alpha)` 一层，主区不透明；截图确认左栏透出壁纸的**模糊光带**。证据 P-016。
- **② 返回主页无动画**：`with_animation` 的动画状态按元素挂载缓存，"跳过第一帧"下一帧会从 0 重播；
  改用 `with_spring("rail-width", SpringConfig::new(576., 48., 1.))`——新挂载 `initial = target` 天然静止，
  折叠/展开仍从当前宽度平滑过渡。`skip_rail_anim` 字段整条删除。
- **③ 设置页布局收口到骨架**：`render_settings` 统一「左栏可见性 + 顶栏 + 内容列」；六个页面一律 `w_full()`，
  不再各写 `w(px(CONTENT_WIDTH))`（正是窄窗口被裁切的根因）。内容列上限 720，更窄时占满可用宽度（24/40/60 内边距）。
  左栏可见性复用主页 `sidebar_visible(window)`：窄于 760 自动隐藏、拉宽自动展开，不改写 `sidebar_open`。
- **④ 设置页收起左栏不跳主页 + 分区归属**：`PanelLeft` 只置 `sidebar_open = false`（原来同时把 `main_view` 切回文档页）；
  左栏不可见时顶栏左侧出现展开入口。「文档默认显示 / 翻译默认显示」从外观移到**通用**。

## 验收证据（分级，不混用）

- **passed**：`cargo fmt --check`、clippy `-D warnings`、工作区 test、check-size、check-secrets。
- **passed（截图）**：真机抓屏确认侧栏出现壁纸的模糊光带（放大后可辨斜向明暗带，不是清晰图案）。
- **blocked**：设置页两条布局修复的交互复验——所有者正在用机，点击会抢鼠标/焦点，未强行操作；
  逻辑改动明确（`max_w` + `when(!sidebar_open)`），待所有者目测。
- **not run**：真机 `Ctrl+,` 组合键（工具局限，历史遗留）。

## 下一步（按优先级，注明阻塞项）

1. **所有者复验 Q-017 三次返工**（非阻塞但不建议跳过）：毛玻璃透出程度（不透明度滑块 40~100 可调）、
   返回是否还有划入、设置页拉窄是否裁切、收起左栏后是否还在设置页。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
3. **backlog 候选**（无阻塞）：编辑后长帧 P95 44~80ms、侧栏宽度拖拽、侧栏树虚拟化与键盘导航、
   关窗时落盘进行中的翻译、自绘无边框窗口、下拉出场动效。

## 未决问题

- **Q-017 三次返工视觉验收 blocked**：待所有者目测（见上）。
- 毛玻璃透出程度取决于桌面壁纸：壁纸本身是浅色时（左栏底色也浅）对比弱，深色/彩色壁纸更明显；
  默认不透明度 72，觉得淡可往下调。
- 下拉出场动效未做（gpui-kit Popover 关闭即移除），已记已知限制。
- 侧栏树未虚拟化、无键盘导航 —— backlog。
- `Ctrl+,` 的自动化按键验证未做（工具局限）——真实键盘待所有者确认。
- 窗口标题不再显示在标题栏上；顶栏提示超长会被截断——已记为已知限制。
- 未来的所见即所得编辑模式接入时，翻译冻结规则要按同一口径补上。
- 编辑后长帧归属未定位 —— backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-016（本轮新增，最重要）**：① 毛玻璃必须"侧栏只有一层半透明、根不铺底、不贴图"，否则合成器的模糊被盖住；
  ② 判定要看**模糊光带**，清晰图案 = 还在贴图；③ `with_animation` 的状态按挂载缓存，跳过一帧无效，用 `with_spring`；
  ④ 抓屏验证：`Add-Type` 被拦时用 `New-Object System.Drawing.Bitmap` + `CopyFromScreen`，DPI 先 `SetProcessDPIAware`，
  `SetWindowPos(TOPMOST)` 置顶截图后复原；⑤ 所有者用机时不要抢鼠标做交互验证，标 blocked。
- **P-015**：坑 1（"DComp 挡住毛玻璃"）已作废，顶部有指路；坑 2 字号真源、坑 3 焦点环仍有效。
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
