# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-016 翻译组重做：开关 + 下拉 + 布局/翻译解耦**；看板 Q-001 ~ Q-012、Q-015、Q-016 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015 ✅**（详见 roadmap 看板各行）。
- **Q-016 ✅ 侧栏与顶栏对齐 Quiet 基准**（2026-12-04 主体 + 2026-12-05 翻译组重做）：
  - 侧栏自绘树（行 30 + 高亮块 28、圆角 9 无边框、缩进 14、图标 18 / 文字 13、两态图标、
    折叠 / 收放过渡）、底色用 Quiet 基准 `#EFF0F1`、`rail_glass` / `rail_opacity` 可配。
  - 系统标题栏已隐藏：顶栏空白处拖拽、双击最大化 / 还原，右上角自绘最小化 / 最大化 / 关闭；
    底部状态栏已移除，提示改到顶栏面包屑右侧一行小字。
  - **布局与翻译是两组互不隶属的状态**：布局（源码 / 分栏 / 预览）管谁在场；翻译组管右栏显示原文还是译文。
    顶栏翻译组 = 进度（平时不占位）+ **「翻译」开关** + **显示方式下拉**（译文 / 对照，左图标 + 文字 + 右勾）。
    开关三态：点它翻译全文；**翻译中变停止按钮**（可随时停）；已开启时（完成或中途停止）再点回原文。
    **源码布局下翻译组整体冻结**（灰掉不可点）；**翻译进行中编辑器只读**（`Editor::readonly(running)`）。
  - 设置页「外观」新增**文档默认显示**（源码 / 分栏 / 预览）与**翻译默认方式**（译文 / 对照），
    写回 `config.json`、下次打开文档生效；`switch_to` 不再硬写 `Layout::Split`。
  - 代码结构：`title_bar.rs` 拆出 `translate_group.rs`（667 → 445 + 250 行，check-size 回到限内）。
  - 真机实测：下拉两项与勾选态、译文 / 对照切换、开关三态（翻译中红方块可停、停止后保留已译 126 段、
    再点回原文）、源码布局下按钮与下拉变灰、翻译中编辑器输入被拒、设置项写回并在重启后生效。
- **Q-017 ⏳ 未开始**：自绘设置页（内容列 960、说明强制一行 + 超长弹气泡、segmented 滑动滑块、
  外观分区新增毛玻璃 / 不透明度项）。方案在 `docs/design/plans/phase-2-workspace-and-settings.md` §10.3。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见同文档 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 按所有者澄清**重做翻译组的心智模型**：删掉自加的「右栏内容」维度（`RightContent`），改成
  布局组 + 翻译组两组互不隶属；下拉里的「Markdown 预览」删除（预览属于布局组）。
- 「翻译」按钮改成开关（三态：翻译 / 停止 / 回原文），下拉只留译文 / 对照两项（左图标 + 文字 + 右勾）。
- 加冻结规则：源码布局下翻译组灰掉不可点；翻译进行中编辑器只读（编辑与翻译互斥）。
- 设置页外观新增两项默认值（写回配置、重启保持）；`switch_to` 不再覆盖配置里的默认布局。
- 进度只在翻译组最左显示一处（面包屑去掉重复）；`title_bar.rs` 拆出 `translate_group.rs` 过 check-size。

## 下一步（按优先级，注明阻塞项）

1. **Q-017 自绘设置页**（无阻塞）：方案在 phase-2 §10.3；`rail_glass` / `rail_opacity` 的界面设置项
   在这一轮补上（当前只能改 `config.json`）。六分区功能需与 Q-015 等价。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
3. **所有者目测**（非阻塞）：各轮视觉均记 L1；顺带确认 `Ctrl+,` 在真实键盘上是否可用。
4. **backlog 候选**（无阻塞）：编辑后长帧 P95 44~80ms、侧栏宽度拖拽、侧栏树虚拟化与键盘导航、
   关窗时落盘进行中的翻译、自绘无边框窗口。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- 毛玻璃无真模糊（gpui 无 `backdrop_blur`）——已记为实现口径，不改。
- 不透明度 / 毛玻璃的**界面**设置项未做（Q-017 收）。
- 侧栏树未虚拟化、无键盘导航 —— backlog。
- `Ctrl+,` 的自动化按键验证未做（工具局限）——真实键盘待所有者确认。
- 窗口标题不再显示在标题栏上（任务栏仍有）；顶栏提示超长会被截断——已记为已知限制。
- 未来的所见即所得编辑模式接入时，翻译冻结规则要按同一口径补上（编辑模式冻结翻译）。
- 编辑后长帧归属（Editor 高亮 vs TextView 重排版）未定位 —— backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-012**：① **导入路径**——gpui 的类型来自 `gpui_kit::gpui`（它就是 crate 自身 `pub use crate as gpui`），
  `StatefulInteractiveElement` 在 `gpui_kit` 顶层，滚动是
  `gpui_kit::component::scroll::ScrollableElement` 的 `.overflow_y_scrollbar()`，语义色走
  `cx.theme().semantic_tokens().colors.*`；**图标**默认子集只有 106 个，完整 1830 个在
  `gpui_kit::assets::IconName` + `Icon::default().path(name.path())` + 注册 `AllAssets`。
  ② **动效不要凭单张截图判定**——`PIL.ImageGrab`（GDI BitBlt）对 GPUI 窗口返回陈旧帧；手法是临时把时长
  放大到 2000ms 用 computer-use 连拍抓中间态，确认后改回。③ **像素级验收用原生分辨率**
  （`SetProcessDPIAware` + `GetWindowRect` + `ImageGrab.grab(bbox)`）。
  ④ computer-use 无 hover，用 `scroll` 到目标点或从行外 `drag` 进目标行触发悬停。
  ⑤ 颜色类设置项上线前先量三档极值色值。⑥ **自绘下拉**用 `gpui_kit::base::Popover` 的
  `trigger_with`（组件版 `Popover::trigger` 要求 trigger 实现 `Selectable`，自绘按钮做不到）；
  受控模式 `.open(bool)` + `.on_open_change(...)`；菜单打开时别再挂 trigger 的 tooltip（会盖住菜单）。
  ⑦ `Editor` 只读用 `.readonly(bool)`（不是 `read_only`）。
- **P-011**：① 签名带 `&App` / `&mut App` 的回调先问是不是在 render 期间被调用（是就不能碰当前实体）；
  ② 组件自带文案走组件自己的 i18n 表（键名 `zh-CN` / `en`），语言切换处显式 `set_locale`；
  ③ 键位是否生效用 `Kbd::binding_for_action` 读实际绑定判定。
- **P-010**：① 带 session / generation 的后台任务，作废与落盘要分离；② 持有 `&mut App` 的 listener 里
  不能 `entity.read` / `entity.update`；③ 路径一律经 `workspace::native()` / `absolute()` 归一。
- **P-009**：改 README 前先按代码核实每条说法；Edit 匹配含全角标点的长表格行偶发 0 匹配——换更短唯一锚点。
- **P-008**：gpui-fps HUD 的 MAX 是启动期累计值（空闲全 0）；后台结果必须带序号；隐藏的 TextView 不刷新。
- **P-007**：落盘取编辑器当前值（防抖会让 `source` 落后 200ms）；`AlertDialog` 自定义 footer 后默认按钮
  与 `on_ok` 都不生效；computer-use 的 a11y `element_index` 每次快照都变。
- **P-006 ~ P-001**：见各文件（DeepSeek 接口事实 / 主题与体量预算 / observe 噪声 / 防抖与性能结论 /
  字节偏移与表格范围 / release 编译与 trait 显式引入）。
- 旧实例占用 `target/{debug,release}/loommd.exe` 会让链接失败——重编前先 `taskkill //F //IM loommd.exe`。
- `cargo xtask` alias 固定 release；gpui-fps HUD 锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖；不引入 tokio；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。
- 单文件 600 行是 check-size 硬上限：顶栏这类会持续长大的模块要按职责拆（本次拆出 `translate_group.rs`）。
