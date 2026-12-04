# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-017 自绘设置页**；看板 Q-001 ~ Q-012、Q-015 ~ Q-017 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016 ✅**；**Q-017 ✅ 自绘设置页**（2026-12-05）。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见 phase-2 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 弃用 gpui-kit `Settings`，自绘设置页：960px 居中内容列、卡片圆角 16 + 1px 边框、
  行内边距 18×17 / 最小高 62、标题 15 semibold、说明 13 muted 强制一行 + 超长气泡
  （`IconName::Info`，max-width 320）。
- 自绘控件：segmented 滑动滑块（复用 `with_animation`）、`Switch` 弹簧滑动、
  可搜索下拉（`base::Popover` + 共享搜索框）、不透明度 `Slider`（40~100）。
- 导航含「设置」标题与六个分区图标；六分区功能与 Q-015 等价（主题 / 语言 / 启动项 /
  provider 四项 / API key 遮罩 / 文档库增删与空态 / 快捷键真实键位 / 关于版本与许可证）。
- 外观分区新增毛玻璃开关与不透明度滑块，写回 `rail_glass` / `rail_opacity`，收掉旧未决。
- 模块拆分守 600 行硬上限：新增 `settings_widgets.rs` / `settings_values.rs`。

## 下一步（按优先级，注明阻塞项）

1. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
2. **所有者目测**（非阻塞）：Q-017 的 960 列、气泡、滑块 / 开关 / 下拉动画；顺带确认 `Ctrl+,`。
3. **backlog 候选**（无阻塞）：编辑后长帧 P95 44~80ms、侧栏宽度拖拽、侧栏树虚拟化与键盘导航、
   关窗时落盘进行中的翻译、自绘无边框窗口、下拉出场动效。

## 未决问题

- **Q-017 GUI 验收未执行（blocked）**：本会话无桌面交互工具（截图 / 点击 / 键盘注入），
  安全策略拦截 UI 自动化程序集加载；7 条视觉 / 交互验收待所有者目测。
- 下拉出场动效未做（gpui-kit Popover 关闭即移除、无出场），已记已知限制。
- 毛玻璃无真模糊（gpui 无 `backdrop_blur`）——已记实现口径，不改。
- 侧栏树未虚拟化、无键盘导航 —— backlog。
- `Ctrl+,` 的自动化按键验证未做（工具局限）——真实键盘待所有者确认。
- 窗口标题不再显示在标题栏上；顶栏提示超长会被截断——已记为已知限制。
- 未来的所见即所得编辑模式接入时，翻译冻结规则要按同一口径补上。
- 编辑后长帧归属未定位 —— backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-013**：① `Styled::w/h/min_h` 收 `Length`，必须 `px(...)`；② `cx.subscribe` 回调 4 参数
  `|this, entity, event, cx|`；③ `.on_click/.hover` 需 `StatefulInteractiveElement` 导入；
  ④ 返回 `impl IntoElement` 的辅助函数不能链式 `.child()`；⑤ `component::Input` 无 placeholder；
  ⑥ `base::Popover::trigger_with` 是 FnOnce、`content` 是 Fn，捕获变量 clone 两份；
  ⑦ `segmented<T>` 非 Copy 类型用 `Clone + PartialEq`；⑧ 自绘 UI 要及时拆分守 600 行。
- **P-012**：① 导入路径——gpui 类型来自 `gpui_kit::gpui`，`StatefulInteractiveElement` 在
  `gpui_kit` 顶层，滚动是 `component::scroll::ScrollableElement` 的 `.overflow_y_scrollbar()`；
  图标完整目录 1830 个在 `gpui_kit::assets::IconName` + `AllAssets`。② 动效不要凭单张截图判定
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
- 单文件 600 行是 check-size 硬上限：持续长大的模块按职责拆（本轮拆出 widgets / values）。
