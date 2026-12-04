# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-017 设置页按主页面规格返工**；看板 Q-001 ~ Q-012、Q-015、Q-016 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016 ✅**；**Q-017 🔄 返工已交付、待所有者复验**（初版目测不通过）。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见 phase-2 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（返工，3~5 条）

- **基准改回项目自己的主页面**（截图只作参考）：把主页 `render_row` / `rail_base` / `hover_fills` /
  `ink,ink2,muted` / `SEG_*` / `menu_item` 提为 `pub(crate)`，设置页直接复用，删掉自造的第二套色阶与几何。
- **左栏同构**：280 宽、`rail_base().alpha(rail_alpha)` 底色、48 顶区、13px 文字，导航行直接调
  `App::render_row` → 30 行容器 + 28 高亮块，**相邻高亮 2px 由结构保证**；设置页改成
  「左栏从顶到底 + 主区顶栏只在右侧」。
- **下拉全局统一**：与主页翻译菜单共用 `menu_item`（左文字或图标+文字、右 ✓ 勾位）；
  去掉搜索框与点击焦点圈、不给选中项加高亮；触发器显示中文文案（英文枚举只用于比较）。
- **毛玻璃改走窗口层**：`boot.rs` 按 `rail_glass` 设 `WindowBackgroundAppearance::Blurred`，
  `App::render` 用 `applied_glass` 去重、配置变化才调 `set_background_appearance`；
  根元素在 Blurred 时不铺底、主区各自铺不透明底，只有侧栏透出模糊。设置项对左栏（含设置页左栏）即时生效。
  推翻初版「框架做不出毛玻璃」的误判（详见 P-014）。
- 清理 `settings_query` / `settings_search` / `InputKey::Search` 残留；`DropdownCurrent` 合并参数过 clippy。

## 验收证据（分级，不混用）

- **passed**：`cargo fmt --check`、clippy `-D warnings`、全工作区 test、check-size、check-secrets 全绿。
- **passed**：`cargo check -p loommd-app` / release 编译（见本轮工具输出）；窗口层 API 由
  `gpui-pre 0.3.15` 源码 + 参考项目 `gpui_windows/src/window.rs:1666` 双向核实。
- **blocked**：GUI 视觉 / 交互验收（左栏一致性、2px 间隔、下拉无搜索框/无焦点圈、中文显示、
  毛玻璃实际观感与不透明度即时反馈）——本会话无桌面交互工具，安全策略拦截 UI 自动化程序集加载。
- **not run**：真机 `Ctrl+,` 组合键（工具局限，历史遗留）。

## 下一步（按优先级，注明阻塞项）

1. **所有者复验 Q-017 返工**（非阻塞但不建议跳过）：重点看设置页左栏是否与主页一致、
   下拉是否还有搜索框 / 点击焦点圈、当前值是否中文、相邻高亮是否 2px、毛玻璃开关与滑块对左栏是否即时生效。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
3. **backlog 候选**（无阻塞）：编辑后长帧 P95 44~80ms、侧栏宽度拖拽、侧栏树虚拟化与键盘导航、
   关窗时落盘进行中的翻译、自绘无边框窗口、下拉出场动效。

## 未决问题

- **Q-017 返工视觉验收 blocked**：待所有者目测；Windows DWM Acrylic 的观感受系统版本 / 深浅色影响，
  若 `Blurred` 在目标机器不可用，退路是 `MicaBackdrop` / `MicaAltBackdrop`（同枚举，Win11 22621+）。
- 下拉出场动效未做（gpui-kit Popover 关闭即移除、无出场），已记已知限制。
- 侧栏树未虚拟化、无键盘导航 —— backlog。
- `Ctrl+,` 的自动化按键验证未做（工具局限）——真实键盘待所有者确认。
- 窗口标题不再显示在标题栏上；顶栏提示超长会被截断——已记为已知限制。
- 未来的所见即所得编辑模式接入时，翻译冻结规则要按同一口径补上。
- 编辑后长帧归属未定位 —— backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-014（本轮新增，最重要）**：① 已有成型 UI 时新页面必须复用主页真源，禁止另造第二套几何 /
  色阶 / 控件；② 「框架没有 X」的结论要同时查元素级 API、窗口/平台层 API、参考实现源码——初版只 grep
  `backdrop_blur` 就写「毛玻璃做不出」，误导一整轮；③ 窗口 Blurred 时根元素不能铺不透明底，
  主区各自铺底，且 DWM 调用要 `applied_glass` 去重；④ 用户说「选中态」先确认是选中项高亮还是焦点环；
  ⑤ 视觉硬指标（2px）落到结构（30/28 双层行），不靠常量凑；⑥ 下拉比较值与显示文案必须分离。
- **P-013**：① `Styled::w/h/min_h` 收 `Length`，必须 `px(...)`；② `cx.subscribe` 回调 4 参数
  `|this, entity, event, cx|`；③ `.on_click/.hover` 需 `StatefulInteractiveElement` 导入；
  ④ 返回 `impl IntoElement` 的辅助函数不能链式 `.child()`；⑤ `component::Input` 无 placeholder；
  ⑥ `base::Popover::trigger_with` 是 FnOnce、`content` 是 Fn，捕获变量 clone 两份；
  ⑦ `segmented<T>` 非 Copy 类型用 `Clone + PartialEq`；⑧ 自绘 UI 要及时拆分守 600 行。
- **P-012**：① 导入路径——gpui 类型来自 `gpui_kit::gpui`，`StatefulInteractiveElement` 在
  `gpui_kit` 顶层，滚动是 `component::scroll::ScrollableElement` 的 `.overflow_y_scrollbar()`；
  `on_double_click` 在 `gpui_kit::base::InteractiveElementExt`。② 动效不要凭单张截图判定
  （PIL 抓到陈旧帧）——临时放大时长到 2000ms 连拍。③ 像素级验收用原生分辨率。
  ④ computer-use 无 hover，用 scroll / drag 进目标行触发。⑤ 颜色类设置项先量三档极值。
  ⑥ 自绘下拉用 `base::Popover::trigger_with`；受控 `.open(bool)` + `.on_open_change(...)`。
  ⑦ `Editor` 只读用 `.readonly(bool)`。
- **P-011**：① 带 `&App` 的回调先问是否在 render 期间被调用；② 组件文案走组件自己 i18n 表
  （`zh-CN` / `en`），切换时显式 `set_locale`；③ 键位用 `Kbd::binding_for_action` 判定。
- **P-010**：① 带 session 的后台任务作废与落盘分离；② 持有 `&mut App` 的 listener 里不能
  `entity.read/update`；③ 路径经 `workspace::native()` / `absolute()` 归一。
- **P-009**：改 README 前按代码核实；Edit 匹配含全角标点的长表格行偶发 0 匹配——换短锚点。
- **P-008 ~ P-001**：见各文件（HUD MAX 陷阱 / 落盘取编辑器当前值 / 字节偏移 / release trait 等）。
- 旧实例占用 `target/{debug,release}/loommd.exe` 会让链接失败——重编前 `taskkill //F //IM loommd.exe`。
- `cargo xtask` alias 固定 release；gpui-fps HUD 锚右下并设 `frame_budget`。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖；不引入 tokio；网络只在 translate。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃真实 exit code。
- 单文件 600 行是 check-size 硬上限：持续长大的模块按职责拆（Q-017 拆出 widgets / values）。
