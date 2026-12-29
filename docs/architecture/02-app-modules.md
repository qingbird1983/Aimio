# 02-aimio-app 模块分区

- 状态：定稿
- 日期：2026-12-14
- 关联：[overview](overview.md)（01 总览） · [standards/01 §2](../design/standards/01-repo-structure.md) ·
  [research/09](../design/research/09-app-backend-layering.md)（后端职责排查） · [crates/aimio-app/AGENTS.md](../../crates/aimio-app/AGENTS.md)
- 何时读：在 `aimio-app` 里新增文件、找某个界面功能的实现位置、或调整目录结构之前

## 定位与职责

`aimio-app` 是全仓唯一接触 cpui 的 crate，只做窗口、组件组装与界面编排；逻辑行为在零 UI 依赖的逻辑 crate
（Phase-12 M1/M2a/M2b/M2c 起 Markdown 后端总 crate `aimio-markdown`（`parse`/`document`/`semantic`/`render`/`typeset`/`scene`/`query`/`ports`）；Phase-14 起工作区/文件/文档域后端 `aimio-workspace`；
Phase-15 起编辑器后端 `aimio-editor`、宫格后端 `aimio-gallery`、平台无头能力 `aimio-platform`，并扩展
`aimio-translate` 承接翻译会话/窗口/导出/探测/解析；另 `aimio-config` / `aimio-i18n` / `aimio-update`）。

本篇规定 **crate 内部**的目录分区与新增文件落位规则，解决 54 个 `.rs` 平铺在 `src/` 下、
只能靠文件名前缀辨认职责的问题。

**目标是「可替换」而不是「好看」**：每个环节（解析 / 排版 / 渲染 / 表格 / 公式 / 代码 / 翻译源）
都要有明确的边界与交换数据，将来对某个依赖或实现不满意时，只换这一块，不动其余。
参考项目 plinth 的做法是：第三方只负责「文本 → 事件流」，从自有文档模型（`plinth-markdown`）、
排版结果（`plinth-typeset` 的 `LaidBlock`/`Item`）到绘制（`plinth-render`）全部自持；
表格、代码、公式在排版层各有子模块。

负范围（本篇不改变）：

- 不改 crate 边界、不新增 crate（见「风险与待决」）；
- 不拆、不并任何现有文件，不改行为与公开 API；
- 不重排 `App` 字段，不调整跨模块调用关系。

## 模块划分

按**产品领域**分组（与参考项目 plinth 的 `app/<领域>/` 同构），不是按技术层（model / view / theme）分——
一个功能基本落在一个目录内，改功能只在一个目录里跳转。

```mermaid
graph LR
    entry[入口<br/>lib / app / boot / single_instance]
    shell[shell<br/>窗口壳]
    ui[ui<br/>token / 控件 / 动效]
    ws[workspace<br/>侧栏 / 文档 / 正文区]
    preview[preview<br/>Markdown 渲染]
    editor[editor<br/>选区 / 查找替换]
    richtext[richtext<br/>所见即所得编辑页]
    translate[translate<br/>翻译会话与视图]
    settings[settings<br/>设置页与配置]
    files[files<br/>文件动作与保存]
    gallery[gallery<br/>宫格与卡片]

    entry --> shell
    shell --> ws
    shell --> settings
    shell --> gallery
    ws --> preview
    ws --> editor
    ws --> richtext
    ws --> translate
    ws --> files
    preview --> ui
    shell --> ui
    settings --> ui
    gallery --> ui
```

### 目标目录

组根统一用 `mod.rs`（原 `workspace.rs` / `translate.rs` / `settings.rs` / `gallery.rs` /
`gallery/card.rs` 改名为对应 `mod.rs`，模块路径不变）；`lib.rs` 只声明 10 个组与入口模块（app/boot/single_instance/paint_layer）。

```text
crates/aimio-app/src/
├── lib.rs                  crate 入口：模块树 + offscreen/theme
├── app.rs                  App 状态体、MainView/Layout、ui() 根组装
├── bg_pool.rs              固定大小后台工作池（目录读盘/文件夹摘要共用，审计 36）
├── boot.rs                 启动链：参数 → 配置 → 工作区 → 首帧
├── single_instance.rs     进程单实例（Phase-15 P4 起互斥/命名管道 IPC/路径转发归 `aimio-platform`，此处保留 MessageBoxW 与路径落工作区适配）
├── paint_layer.rs         custom_area 位图分发（转场/编辑页图片，App::paint 委托）
├── shell/                  窗口壳
│   ├── mod.rs · dialogs.rs 组入口 · 系统文件对话框（ADR-0012：rfd + 线程 + mpsc + Waker；mock 测试缝）
│   ├── title_bar.rs        顶栏与根布局编排
│   ├── menu.rs             菜单卡片与右键菜单
│   ├── menu_actions.rs     菜单动作分发
│   ├── shortcuts.rs        快捷键定义与录制
│   ├── prompts.rs          文件操作确认对话框
│   └── notice.rs           toast 通知
├── ui/                     通用界面基础（不读 App）
│   ├── tokens.rs           应用主题 token
│   ├── components.rs · segmented.rs  通用自研容器/行控件（NavRow 等）· 自研分段控件（键盘/aria/disabled）
│   ├── buttons.rs · icons.rs · menu_system.rs · menu_panel.rs  自研按钮族 · 图标绘制 · 菜单/下拉面板（overlay + 遮罩；分组标题/勾选/二级子菜单，面板绘制拆 menu_panel）
│   └── motion/             动效标准库（不读 App）
│       ├── mod.rs          时长规格表 + 预设 fold / hover / reveal / fold_vertical
│       └── spring.rs       Spring 物理弹簧 + spring_curve
├── workspace/              分组侧栏、工作区扫描、文档与正文区（Phase-14 起扫描/路径/侧栏行模型/面包屑/过滤/文档会话规则/链接解析/大纲提取纯逻辑归 `aimio-workspace`，此处重导出入口并保留 UI 适配与 App 编排）
│   ├── mod.rs              重导出 `aimio-workspace` 公开入口（扫描/路径/面包屑/条目类型）+ 适配模块声明
│   ├── filter.rs           显示格式过滤的 App 适配：收集 epoch/格式/定位目录并写回 `WorkspaceFilter` 句柄（Q-156；剪枝纯逻辑在 `aimio-workspace::filter`）
│   ├── section.rs          侧栏分组 UI 映射（标题/图标）与右栏表面切换（纯枚举 `SectionId` 在 `aimio-workspace`）
│   ├── home.rs · library_overview.rs  主页简单页 · 资料库概览占位
│   ├── sidebar/            侧栏（自研虚拟树行）
│   │   ├── mod.rs          扫描调度、拖宽、同步 sync_to、底部设置
│   │   ├── model.rs        重导出 `aimio-workspace::sidebar` 行模型（纯逻辑）
│   │   └── paint.rs · tree.rs  截断文本/折叠箭头原语 · `ui.list`+canvas 行/命中/菜单
│   ├── document.rs · links.rs  文档按类型分派（Markdown 管线 / `Document::Viewer` 只读查看器）/清空编排/未保存事务/窗口标题文案 · 任务勾选与链接动作执行（加载/缓存/作用域/链接解析归 `aimio-workspace`）
│   ├── viewer/              Phase-28 非 Markdown 只读查看器：`mod.rs`（会话/后台读取/错误页/文本加载）、`text.rs`（文本/代码只读页：复用源码编辑器只读路径 + 只读状态栏）、`image.rs`（图片页：适应/缩放/平移/GIF/状态栏；几何纯函数在 `aimio-markdown::media::image::viewer`）
│   ├── outline.rs · panes.rs · status_bar.rs  目录面板/滚动跟随 · 正文区容器 · 阅读状态栏
├── md_base/                Phase-12 统一 Markdown 基座门面（M2c 后薄适配）：核心负责 RichDoc→Scene/DrawOp/HitRegion/A11yNode 与查询；此处仅 LayoutCache 端口适配（cpui 测量/媒体/文案）、PaintBackend（CpuiPaint：cpui 画布+图片/GIF/SVG 元素）、`paint_ops`/`paint_media`、本地化门面与类型重导出、远程媒体需求从核心排版结果派生；M4d 起编辑页显示统一走 `LayoutCache`/`scene`/`paint_ops`/`paint_media`（与预览一比一）；阅读/译文/缩略/编辑均只消费核心 Scene/query；禁止自算排版
├── preview/                共享支撑区（Phase-12 M4c-2 后旧渲染外壳/窗口化/旧表格/旧 HTML/行内富文本已删除）：基座/编辑页/覆盖层共用的主题、字体、图片解码、公式图表引擎与查看器适配
│   ├── mod.rs
│   ├── body_width.rs       正文列宽四档（像素只在 UI 层；核心 column_width 映射）
│   ├── document_theme.rs   阅读区配色（DocumentColors/SyntaxColors cpui 适配）+ ReadingStyle 门面；typography.rs 重导出核心 Typography；diagram_theme.rs 图表规格/配色
│   ├── fonts.rs            随包字体：20 个 KaTeX 字体 → 8 个自定义字体栈（固定顺序）
│   ├── highlight/          Phase-12 M2a 高亮门面：重导出核心 render::highlight（语言表/词法/Token/行状态），编辑器源码高亮消费
│   ├── lightbox.rs         图片 lightbox（W5）：全窗遮罩 / 1x~3x 缩放 / 拖动平移（App 根层覆盖）
│   ├── math/               公式适配：TeX 子集解析 tex/ + 盒子布局 layout/ + paint/ 绘制适配 + MathCache；draw_box 供基座/编辑页公式盒；旧行内混排渲染已删
│   ├── mermaid/            图表适配：flowchart / sequenceDiagram / pie / classDiagram / stateDiagram-v2 / erDiagram（parse/ + layout/ + paint/）+ MermaidCache；draw_layout_at 供基座绘制
│   ├── md_image/           图片适配：decode（base64/data URL/魔数/GIF 多帧/缩小）、svg 子集、gif 播放状态、remote 远程会话（mpsc+waker+磁盘缓存）、ImageContent；绘制经核心 Scene + PaintBackend（旧 ImageCache 已随 M4d 删除）
│   ├── footnote.rs         脚注索引（编号/定义块/引用块，供阅读与译文跳转；旧定义渲染已迁核心块族）
│   └── typography.rs       ReadingStyle（cpui 颜色 + 核心 Typography 排版规格）
├── editor/                 自研源码编辑器（Phase-9：model/layout/highlight/view）与编辑命令（Phase-15 P2 起模型/布局/高亮/查找状态/命令计划/源码框纯计算/富文本查找状态归 `aimio-editor`，此处保留视图、命令门控/执行与输入适配）
│   ├── mod.rs              App 编辑替换统一入口（刷新 dirty）；model_tests.rs 单测
│   ├── editor_commands.rs · commands.rs  选区命令/包裹链接计划（快捷键门控）与共享编辑命令层（P5：键盘/右键菜单统一门控与执行；纯计划在 `aimio-editor::commands`）
│   └── find_replace.rs     查找替换（共享查找条外壳 `render_find_bar` + 源码命中状态；查找状态/步进/替换计划在 `aimio-editor::find`）
├── richtext/               所见即所得编辑页（Phase-10/11 交互基础；Phase-12 M4d 起只保留编辑覆盖层，ADR-0017）
│   ├── mod.rs · bridge.rs  会话状态（持 `md_base::LayoutCache`/`LaidDoc`）/基座渲染入口（LayoutCache→scene→paint_ops+paint_media）/锁与投影同步
│   ├── overlay.rs · input.rs · input_source.rs  选区/光标/IME 覆盖层（核心 query::caret/selection_rects）· 基础文本类输入/鼠标/导航/滚动跟随 · Mermaid/图片/HTML 源码框输入（RichDoc 判型 + edit_source_block；块公式浮层见 inline_edit）
│   ├── clipboard.rs · command.rs  复制/剪切/粘贴（Markdown/TSV，只读属性块拒绝剪切粘贴）· 格式/块转换/链接快捷键命令
│   ├── find.rs  编辑页查找/替换状态（复用模型 search 与共享查找条、核心 query 高亮矩形/跳转滚动、替换当前/全部撤销）
│   ├── links.rs  链接面板顶部条（核心 `document::link_context` 预填/拒绝 + `RichEditor::apply_link` 写入；链接内判定/移除）
│   ├── inline_edit.rs  行内公式锚定浮层（TeX 输入 + 预览复用 `preview::math`）与图片/引用图顶部条（`Scene.hits` 锚点定位 + 行内对象事务）
│   ├── selection_toolbar.rs · popup_list.rs · command_choices.rs  选区浮动工具栏（核心 `selection_rects` 定位 + `selection_activity` 激活态）· 共用非聚焦弹层列表 · 转换/插入候选目录（核心 `can_convert_target`/`can_insert_block`）
│   ├── context_menu.rs · lang_bar.rs · slash_menu.rs  右键菜单（`menu_system::context` + 核心 `block_at`/命令层，含表格行列·对齐）· 代码块语言顶部条 · 斜杠命令（核心 `caret_rect` 定位 + 17 候选 + 清理一步事务）
│   ├── blocks.rs  M2a 属性块交互层：编辑页持久交互态与 `UiState`、消费 `Scene.hits` 的代码卡/表格操作按钮与复制反馈、横向滚轮 `scroll_x`、表格结构与对齐菜单执行、callout 右键上下文
│   ├── callout_bar.rs  M2b callout 类型/标题顶部面板（核心 `parse_head` 回显 + `set_callout_head` 一步撤销，去类型转普通引用）
│   └── tests.rs / tests_regressions.rs / tests_m1a.rs / tests_m1b.rs / tests_m1c.rs / tests_m2a.rs / tests_m2b.rs / tests_m3.rs  基础行为、IME/模式滚动回归、M1a~M3 测试
├── translate/              翻译流程与视图（Phase-15 P3 起窗口/目标选择、导出/缓存清理判定、会话线程调度/事件/缓存节流、探测/目录、文档解析成单元归 `aimio-translate`，此处保留视图、事件循环与通知适配）
│   ├── mod.rs              翻译单元/缓存/会话编排与 EngineFingerprint（解析/目标选择归 `aimio-translate::{parse,window}`）
│   ├── translate_run.rs    会话执行适配（线程调度在 `aimio-translate::session`，此处注入 `ui.waker()`、轮询事件、回填视图/缓存）
│   ├── translate_export.rs 导出适配（判定/清理在 `aimio-translate::export`）
│   ├── translate_group.rs  分组与失败重试
│   ├── translate_view.rs   译文视图
│   └── translate_window.rs 对照窗口化适配（窗口/可见源块纯逻辑在 `aimio-translate::window`）
├── settings/               设置页与配置持久化
│   ├── mod.rs              设置页框架；settings_display.rs 显示分区（Q-156）
│   ├── settings_editor.rs  模型编辑对话框
│   ├── settings_editor_models.rs
│   ├── settings_probe.rs   连接测试/模型列表/目录拉取的线程+mpsc 适配与事件映射（请求/目录规则在 `aimio-translate::probe`）
│   ├── settings_provider.rs
│   ├── settings_shortcuts.rs
│   ├── settings_translation.rs；reading.rs W2 字号/行距/四档正文宽
│   └── config_store.rs     配置写回 + provider 重建
├── files/                  文件动作与保存（磁盘动作/路径映射/写盘与另存规则归 `aimio-workspace::{files,save}`，此处保留状态刷新与提示编排）
│   ├── mod.rs
│   ├── file_ops.rs         文件动作编排（确认后状态迁移/刷新/toast；纯磁盘动作在 `aimio-workspace`）
│   ├── file_ops_fs.rs      重导出 `aimio-workspace::files` 仍在用的入口（目标枚举/缓存迁移）
│   └── save.rs             保存/另存编排与关窗保存确认（原子写/另存规划/外部修改判定在 `aimio-workspace`）
└── gallery/                文档库宫格（Phase-15 P4 起卡片模型/目录装配/前纸、缩略预算与任务规划、缩放规格归 `aimio-gallery`，此处保留渲染/转场/缩略缓存与预取会话）
    ├── mod.rs              网格渲染与交互（绝对定位槽位，按即时几何每帧重排）
    ├── data.rs             卡片/列表数据重导出与 App 数据入口/快照状态（卡片模型/装配/排序在 `aimio-gallery::index`/`sort`）
    ├── display_menu.rs     顶栏显示菜单（Phase-16：视图 宫格/列表、排序字段/方向/文件夹优先/仅此文件夹，写配置并落盘）
    ├── list.rs             列表视图（Phase-16：表头四列 + 行 + 可见行窗口化；与宫格共用点击/菜单/转场）
    ├── list_snapshot.rs    列表转场快照与本地时间换算（Windows FileTime 平台适配）
    ├── layout.rs           宫格即时布局（列数/卡宽/行高当帧计算 + 可见行窗口化）
    ├── memory.rs           离开宫格后的空闲工作集回收（Q-166）
    ├── motion.rs           卡片弹簧常数与 CardSpring（业务）
    ├── rebuild.rs          宫格周期后台重建（卡片列表 stale-while-revalidate）
    ├── snapshot.rs         宫格快照来源（视图键 + 离屏渲染；转场骨架的场景实现）
    ├── thumb/             缩略图专用模块（Phase-7.1 / Q-158）：scale 缩放适配（规格在 `aimio-gallery::scale`）/ state 当前目录缓存与淡入状态机 / skeleton 固定骨架 / prefetch 当前目录按需后台加载（任务规划在 `aimio-gallery::thumb`）/ base_render 首屏渲染
    ├── transition.rs       页面转场骨架（场景无关：意图 / 位图合成 / 降级）
    └── card/               卡片绘制（mod 卡面与缩略元素层叠 / folder 文件夹卡 / paper 纸堆 / thumb 纸与标题）
```

### 替换接缝（Phase-12 M4c-2 收口后）

| 环节 | 交换的数据 | 现状 | 落点 | 不动 |
|---|---|---|---|---|
| Markdown 解析 | `aimio_markdown::parse::Document`（块/行内 + 原文偏移 + 大纲） | `markdown` crate → 自有 `Node` 映射 | `crates/aimio-markdown/src/parse/` | 全部 UI |
| 语义/样式/排版/场景 | `RichDoc`/`SemanticDoc`/`RenderStyle`/`LaidDoc`/`Scene`/`HitRegion`/`A11yNode` | `aimio-markdown` 核心单源（L1 `semantic` → L2 `render` → L3 `typeset`（编辑态 Mermaid/图片/HTML 源码卡+渲染同显；块公式走浮层）→ L4 `scene`/`query`；无编辑专用排版层） | 核心各层；app 仅 `md_base` 端口/`CpuiPaint` 适配 | 核心零 cpui/零 app |
| 翻译源 | `aimio_translate::TranslationProvider` | OpenAI 兼容 / 免费源 / mock | 新 provider 实现 | 翻译会话与视图 |
| 阅读/译文/缩略覆盖层 | `md_base::LayoutCache`/`Scene`/`query` + `preview` 共享支撑 | 唯一基座路径（M4c-2 删除回退开关与旧渲染外壳；`reading_base`/`translate_base`/`thumb/base_render` 消费） | 覆盖层只做交互/命中转发/命中区消费 | 核心排版/场景 |
| 编辑页 | `LaidDoc`/`Scene`/`query::caret`（`RichDoc` 真源） | 显示与阅读共用基座（M4d/ADR-0017）；`richtext/` 只留编辑覆盖层（第一轮基础文本 + Mermaid/HTML 等源码框 + 公式浮层，属性块只读后期重设计） | `aimio_markdown::{typeset,scene,query::caret}` + app `md_base` 绘制/媒体 + `richtext/` 交互 | 编辑真源 `RichDoc` |
| 公式/Mermaid/图片引擎 | 核心 `MediaProvider` 资产与 `Scene` 资产表 | 引擎/解码仍留 app `preview/{math,mermaid,md_image}` 经端口与 `PaintBackend` 接入（M4c-2 删旧渲染分支；M4d 编辑页复用同一媒体元素绘制） | 换 TeX 改 `math/{tex,layout}`、换图改 `mermaid/{parse,layout}`、换图片编解码改 `md_image` | 核心布局/场景 |

注：

- Phase-12 M4c-2 已删除旧 `preview/{md_view,md_window,md_extra,md_inline,md_list,table,callout,code,html/,inline_text/,link_action.rs}` 与旧 `math/inline*.rs`、旧 `gallery/thumb/render.rs`、`md_base/shadow_tests.rs`、`richtext/tests_baseline.rs`；阅读/译文/缩略图入口无条件走基座，回退开关 `ReadingBase.enabled`/`AIMIO_MD_LEGACY_PREVIEW` 已移除。
- `preview/` 仅保留共享支撑：`document_theme`/`typography`/`diagram_theme`/`fonts`/`highlight`/`footnote`/`lightbox`/`body_width`/`md_image`/`math`/`mermaid`；主题/字体/映射只做核心真源门面，图片/GIF/SVG 绘制统一经核心 `Scene` 资产 + `md_base::CpuiPaint`。
- 结构守卫：`crates/aimio-app/tests/structure_guard.rs` 6 条 + `phase15_structure_guard.rs` 1 条（覆盖层消费核心 `Scene`/`query`、旧预览模块与回退符号不得回潮、M4d 起核心 `edit/` 与 richtext 自造排版模块/符号不得回潮、编辑页必须走 `md_base::scene`/`paint_ops`/`paint_media`、工作区域逻辑归 `aimio-workspace`、Phase-15 P2~P4 逻辑归 `aimio-editor`/`aimio-translate`/`aimio-gallery`/`aimio-platform`）；`crates/aimio-markdown/tests/dependency_guard.rs` 6 条（零 UI/禁读 AST/单向分层）；`aimio-editor`/`aimio-gallery`/`aimio-platform` 各自 `tests/dependency_guard.rs` 2 条。
- 详见 [Phase-12 后端分层设计](../design/specs/phase-12/01-md-backend-layering.md)、[M4c 阶段报告](../design/specs/phase-12/m4c-report.md)、[M4d 阶段报告](../design/specs/phase-12/m4d-report.md)、[ADR-0017](../design/adr/ADR-0017-editor-display-uses-base.md)、[语法覆盖矩阵](../design/specs/phase-12/02-syntax-coverage-matrix.md)。

### 动效层（组件化边界）

动效按三层组织：**驱动原语**（`Spring` / `spring_curve`；时长类直接用 cpui `animate_with`）、**预设**（`fold` / `hover` /
`panel` / `reveal` / `fold_vertical` / `glide` / `scroll_jump` / `scroll_follow` / `snap` 与时长档位表）、**场景**（卡片姿态、页面转场）。只有前两层是
「可直接调取」的组件；场景定制留在业务组。

- 原语不带业务参数；物理驱动与时长驱动分开；展开/收起与出现/消失统一走官方 `animate_with`（原 `Presence` 已删）；所有时长预设与进度对齐只经 `ui::motion` 出口，业务模块不得手写 `Motion::new` / `animate_with`（守卫唯一白名单 `ui/motion/mod.rs`）；不预造抽象。
- 完整盘点、接口草案、`reduce_motion` 开关与迁移顺序见 [03-motion-library](03-motion-library.md)。

Phase-2 W1 已拆 `ui/motion/{mod,spring}`、宫格常数与 `CardSpring` 归 `gallery/motion.rs`、
接入 `reduce_motion`；W2 卡片按钮参数化、转场骨架按「视图键 + 快照渲染函数」解耦（宫格来源在
`gallery/snapshot.rs`）；W3 原布局过渡（`ui/motion/layout.rs` 原语 + `gallery/layout.rs` 槽位状态机）
已于 2026-12-23 按所有者反馈移除（Q-194），宫格改即时布局（`gallery/layout.rs` 每帧即时算几何 +
可见行窗口化）。

### 组职责与负范围

| 组 | 职责 | 不做什么 |
|---|---|---|
| entry | crate 入口、`App` 状态体、启动链、单实例 | 不放具体页面 |
| shell | 顶栏、菜单、快捷键、文件对话框、toast | 不放页面内容与渲染细节 |
| ui | 主题 token、通用控件、动效原语与预设 | 不读 `App`、不带业务参数、不渲染整页 |
| workspace | 分组侧栏与自研树行、主页简单页、资料库概览占位、文档打开/切换、正文区容器、大纲、状态栏、工作区扫描 | 不放 Markdown 渲染 |
| preview | 块级/行内渲染、窗口化、图片、阅读主题、列宽 | 不改文档状态 |
| editor | 自研源码编辑器（模型/排版/着色/视图）、选区命令、查找替换（共享查找条外壳 + 源码命中状态） | 不渲染预览正文（在 preview） |
| richtext | 解锁编辑页编辑覆盖层（M4d/ADR-0017）：基础文本类输入/IME/选区/光标/剪贴板/撤销/格式与块转换命令/查找替换/链接面板/行内公式与图片浮层/选区工具栏/右键菜单/斜杠命令/Mermaid/HTML 源码框输入、公式浮层（行内与块级统一）/代码块与表格编辑（M2a）/滚动跟随；显示层全部复用基座 `typeset`/`scene`/`md_base::paint`（与阅读一比一，图片/网络图/徽标按预览渲染）；第一轮属性块只读，属性块编辑后期重设计 | 不做 Markdown 往返/事务（在 `aimio-markdown::document`）、不自算排版/几何/绘制/场景、不改预览渲染 |
| translate | 翻译会话、译文视图、导出、对照窗口化 | 不做 Markdown 解析（在 `aimio-markdown::parse`） |
| settings | 设置八页（含显示，Q-156）、模型编辑、后台探测、配置写回 | 不碰文档内容 |
| files | 文件动作、fs 辅助、保存与关窗确认 | 不做界面布局 |
| gallery | 宫格网格、卡片绘制与动效、转场 | 不改侧栏树与文档正文；第二场景复用同一卡片组件 |

## 关键设计与约束

1. **一目录一领域**：每组 2~9 个文件；不预建空目录，单文件领域不单独立组
   （`editor` 为自研源码编辑器与编辑命令的独立组，Phase-9 起含模型/排版/着色/视图）。
2. **组根统一 `mod.rs`**：组内模块在组根声明为 `pub(crate) mod <名>;`；`lib.rs` 只保留
   `mod <组>;`（root 私有，crate 内可见）。
3. **引用路径**：跨组引用写全路径 `crate::<组>::<模块>::<项>`；组内文件之间优先
   `super::<模块>`（少一层组名前缀，移动组时不失效）。条目的 `pub(crate)` / `pub` 粒度保持现状。
4. **新文件落位**：先归入既有组；确属新领域、且预计 ≥3 个文件时才新建组，并在本篇登记。
   新增页面不会重新变回顶层平铺。
5. **后端边界（来自 research/09）**：判据按三层——**解析/领域（后端）**把文本变成结构（AST、块范围、
   大纲、翻译单元）；**排版**把结构 + 宽度/字体度量变成位置与尺寸；**渲染**把位置尺寸变成像素与交互。
   层与层之间的交换数据就是替换接口（见「替换接缝」）；当前缺「排版结果」中间层，自研表格/代码/公式
   前先补。结果只依赖标准库或逻辑层类型的可下沉为后端；依赖 cpui 文本测量与字体的排版留在 `preview/`，
   用布局测试锁定数字；像素/颜色/字号属 UI 层（standards/01 §2）。

   纯逻辑文件集中在本组内保持**零 cpui 依赖**（`workspace` 扫描/路径、`document_trail`、`file_ops_fs` 是未来「后端基座」crate 候选接缝，提升条件见「风险与待决」）；新增纯逻辑不得反向依赖 cpui；`find_replace` 匹配算法纯逻辑、查找条是 UI（接缝已留，拆分同列「风险与待决」）。
6. **依赖方向（软规则）**：`ui/` 不读 `App`、不依赖其它组；各组可读 `app::App`（immediate-mode
   现状）；不新增跨组私有耦合。`title_bar` 是根布局编排，依赖面最大（已知例外，见「风险与待决」）。
7. **体量**：单文件 ≤600 行（crates/aimio-app/AGENTS.md）；超限先拆组内模块，不拆组。

## 对外接口

- crate 外只有 `run` / `offscreen` / `theme` 三个入口，本篇全部保持不变；
  `examples/` 与 `tests/layout.rs` 无需改动。
- crate 内可见性：组根 `pub(crate) mod`；组内条目沿用现有 `pub(crate)`（少数 `pub` 为逻辑层迁移遗留）。

## 与其他模块的关系

- 依赖：`aimio-markdown`（Phase-12 总后端：`parse`/`document`/`semantic`/`render`/`typeset`/`edit`/`scene`/`query` 已迁入；app `md_base` 仅余端口适配/场景生成门面/绘制适配）、`aimio-translate`（切分/缓存/provider）、`aimio-config`（配置）、界面文案（`.ftl`）与 cpui；cpui 只在本 crate。
- 新 crate 边界：Phase-12 ADR-0015/0016 起允许独立逻辑 crate 收拢后端（`aimio-markdown` 已落；app 内其它纯逻辑按 `docs/design/specs/phase-12/03-app-backend-extraction-inventory.md` 排期分批下沉）。

## 风险与待决

- **`title_bar` 是根编排**：依赖侧栏、预览、翻译、设置、宫格等 20 个模块，是当前最大的耦合点；
  本篇只给它一个家，不解耦。若要做解耦，另立任务。
- **`settings` 组最大**（12 文件 / 3,727 行，含 Q-156 `settings_display.rs`）：后续若继续增长，优先拆 `settings` 内子目录
  （如 `settings/provider/`），而不是跨组搬文件。
- **新增 crate（待所有者批准）**：把 `workspace` + `document_trail` + `file_ops_fs` 提升为
  `aimio-workspace` 类 crate，属架构级变更（新依赖面 / 跨阶段影响），需 Phase 轨 + ADR；
  触发条件：出现第二个入口或复用方、或需要独立发布/独立测试隔离。批准前不做。
- **排版中间层（Phase-12 M1~M4 已解决）**：唯一排版/场景/查询已迁入核心 `aimio-markdown`
  （`typeset`/`scene`/`query`，编辑态 `edit`），app `md_base` 仅保留端口/`PaintBackend`/类型重导出；
  旧 `preview/md_view`/窗口化/旧表格/旧行内富文本与回退开关已于 M4c-2 删除，结构守卫防回潮
  （详见 [M4c 阶段报告](../design/specs/phase-12/m4c-report.md)）。
- **第二场景（项目仓库管理，后期规划）**：文件夹卡 = 仓库，点击进入简介 / Git / 代码；完整动效与
  浏览宫格相同，复用卡片、弹簧与 Enter / Exit 转场。业务文件未来可独立成 `repo/` 组（Git 集成先走
  ADR），卡片/动效/转场仍属 `gallery` 组件层。实现前：卡片按钮参数化、转场与「视图键 + 快照来源」解耦。
- **布局过渡（Phase-2 W3，已撤销）**：原 `ui/motion/layout.rs` 原语 + `gallery/layout.rs` 槽位弹簧/
  滑入滑出/交叉淡化已于 2026-12-23 按所有者反馈移除（Q-194）；`gallery/layout.rs` 现为即时布局
  （每帧按可用宽即时算列数/卡宽/行高 + 可见行窗口化），`gallery/mod.rs` 绝对定位渲染不变，
  卡片悬停/按压弹簧与页面转场保留（详见 [03-motion-library](03-motion-library.md)）。
- **动效组件化**：W1（`ui/motion` 子模块拆分、宫格常数归位、`reduce_motion`）、W2（卡片按钮
  参数化、转场骨架与快照来源解耦）已完成；W3 实现完成待目测，按
  [phase-2 合同](../design/plans/phase-2-motion-kit.md) 收尾。
- **迁移期路径改写**：全 crate `crate::` 引用约 319 处、`super::` 约 30 处；按「关键设计与约束」
  的路径规则机械执行（`git mv` → 组根声明 → 路径改写 → 门禁），门禁全绿才算完成。
