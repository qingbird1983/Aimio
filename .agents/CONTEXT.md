# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-016 侧栏 + 顶栏视觉基线重做**；看板 Q-001 ~ Q-012、Q-015、Q-016 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015 ✅**（详见 roadmap 看板各行）。
- **Q-016 ✅ 侧栏与顶栏对齐 Quiet 基准**：`sidebar.rs` 重写（自绘树：行 30 + 高亮块 28、圆角 9 无边框、
  缩进 14、图标 18 / 文字 13、两态图标、收起时保留子行播完高度过渡、侧栏宽度用 `with_animation` 收放）+
  `title_bar.rs` 重写（面包屑 + 布局 segmented 滑动滑块 + 1px 竖线 + 图标组 + 窗口控制，去背景 / 下边框 /
  文字按钮）+ `loommd-config` 加 `rail_glass` / `rail_opacity` + `workspace.rs` 加 `absolute()` +
  `boot.rs` 注册 `AllAssets`。
  **系统标题栏已隐藏**（`appears_transparent`）：顶栏空白处拖拽移动窗口、双击最大化 / 还原，右上角自绘
  最小化 / 最大化 / 关闭；**底部状态栏已移除**，提示改到顶栏面包屑右侧一行小字。
  **正文布局与右栏内容是两个维度**：顶栏三布局（源码 / 分栏 / 预览）+ 右栏顶部两内容（预览 / 译文对照）；
  **所有图标都有悬停气泡**（gpui 原生 `.tooltip()`，默认延迟 500ms，「保存」带真实快捷键 `Ctrl+S`）。
  真机实测：相邻高亮间隙 **2px**（原生 1:1 截图：hover 块 139–166、间隙 167–168、选中块 169–196）、
  三条过渡渐进（折叠 168 → 157 → 132 → 120 → 0、展开反向、侧栏宽 277 → 235 → 152 → 65 → 12 → 2.5）、
  不透明度三档 40 / 72 / 100 → `(249,249,249)` / `(243,244,245)` / `(239,240,241)` 且重启保持、
  拖拽位移与注入量一致、双击最大化到 2816×1248 再双击还原、最小化 `IsIconic` 为真、
  关闭按钮仍弹「保存改动？」、设置页同样可拖拽、三布局与两内容切换均真实生效。
- **Q-017 ⏳ 未开始**：自绘设置页（内容列 960、说明强制一行 + 超长弹气泡、segmented 滑动滑块、
  外观分区新增毛玻璃 / 不透明度项）。方案已写在 `docs/design/plans/phase-2-workspace-and-settings.md` §10.3。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见同文档 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 先落方案（phase-2 §10：能力边界表 + Q-016/017/018 设计 + 动效清单）→ 看板建三行 → 再写码。
- Q-016 代码落地并**逐项实测**：① 相邻高亮间隙 2px ② 顶栏无背景 / 下边框 / 文字按钮 ③ 图标两态
  ④ 三条过渡渐进 ⑤ 不透明度可配且重启保持 ⑥ 门禁三连 + check-size + check-secrets 全绿。
- **实测暴露并修掉 7 个问题**：① 标题行 34px 整块 hover 与下一行高亮之间没有间隙 → 改成与树行同构；
  ② 主题 `sidebar` token 太浅，不透明度三档只差 3 个色阶 → 侧栏底色改用 Quiet 基准 `#EFF0F1`；
  ③ 相对路径启动时同一目录在侧栏出现两次 → 工作区 / 参数 / `recent` / `LastDocument` 四处一律 `absolute()`；
  ④ 隐藏系统标题栏后控制按钮点不动 → 拖拽区收窄到顶栏空白处（hit test 先注册者胜）；
  ⑤ 状态栏移除后提示无处可去 → 提示改到顶栏面包屑右侧一行小字；
  ⑥ **正文「只能分栏」**——`render_body` 恒渲染「编辑器 + 右栏」，四个按钮只换右栏内容 →
  拆成「顶栏三布局 + 右栏两内容」两个维度；
  ⑦ 图标无说明 → 全部补 gpui 原生悬停气泡（500ms 延迟，保存带真实快捷键）。
- 沉淀 P-012（gpui-kit 导入陷阱 + 动效实测方法 + 像素级验收手法 + 隐藏标题栏的三处连带改动 + 原生 tooltip API）。

## 下一步（按优先级，注明阻塞项）

1. **Q-017 自绘设置页**（无阻塞）：方案在 phase-2 §10.3；`rail_glass` / `rail_opacity` 的界面设置项
   在这一轮补上（当前只能改 `config.json`）。六分区功能需与 Q-015 等价。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
3. **所有者目测**（非阻塞）：各轮视觉均记 L1；顺带确认 `Ctrl+,` 在真实键盘上是否可用。
4. **backlog 候选**（无阻塞）：编辑后长帧 P95 44~80ms、侧栏宽度拖拽、侧栏树虚拟化与键盘导航、
   关窗时落盘进行中的翻译、图标按钮 tooltip、自绘无边框窗口。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- 毛玻璃无真模糊（gpui 无 `backdrop_blur`）——已记为实现口径，不改。
- 不透明度 / 毛玻璃的**界面**设置项未做（Q-017 收）。
- 侧栏树未虚拟化、无键盘导航；图标按钮无 tooltip —— backlog。
- `Ctrl+,` 的自动化按键验证未做（工具局限）——真实键盘待所有者确认。
- 窗口标题不再显示在标题栏上（任务栏仍有）；顶栏提示超长会被截断——已记为已知限制。
- 编辑后长帧归属（Editor 高亮 vs TextView 重排版）未定位 —— backlog。
- 许可证与开源方式未定；远端未建（push 需另行授权）。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-012（本轮新增）**：① **导入路径**——gpui 的类型来自 `gpui_kit::gpui`（它就是 crate 自身
  `pub use crate as gpui`），`StatefulInteractiveElement` 在 `gpui_kit` 顶层，滚动是
  `gpui_kit::component::scroll::ScrollableElement` 的 `.overflow_y_scrollbar()`，语义色走
  `cx.theme().semantic_tokens().colors.*`；**图标**默认子集只有 106 个，完整 1830 个在
  `gpui_kit::assets::IconName` + `Icon::default().path(name.path())` + 注册 `AllAssets`。
  ② **动效不要凭单张截图判定**——`PIL.ImageGrab`（GDI BitBlt）对 GPUI 窗口返回陈旧帧；验证手法是
  临时把时长放大到 2000ms 用 computer-use 连拍抓中间态，确认后改回。③ **像素级验收用原生分辨率**
  （`SetProcessDPIAware` + `GetWindowRect` + `ImageGrab.grab(bbox)`），缩放截图量不出 2px。
  ④ computer-use 无 hover，用 `scroll` 到目标点或从行外 `drag` 进目标行触发悬停。
  ⑤ 颜色类设置项上线前先量三档极值色值，主题 token 之间可能只差几个色阶。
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
