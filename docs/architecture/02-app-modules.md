# 02-aimio-app 模块分区

- 状态：定稿
- 日期：2026-12-14
- 关联：[overview](overview.md)（01 总览） · [standards/01 §2](../design/standards/01-repo-structure.md) ·
  [research/09](../design/research/09-app-backend-layering.md)（后端职责排查） · [crates/aimio-app/AGENTS.md](../../crates/aimio-app/AGENTS.md)
- 何时读：在 `aimio-app` 里新增文件、找某个界面功能的实现位置、或调整目录结构之前

## 定位与职责

`aimio-app` 是全仓唯一接触 cpui 的 crate，只做窗口、组件组装与界面编排；逻辑行为在零 UI 依赖的逻辑 crate
（Phase-12 M1/M2a/M2b/M2c 起 Markdown 后端总 crate `aimio-markdown`（`parse`/`document`/`semantic`/`render`/`typeset`/`scene`/`query`/`ports`），旧
`aimio-md` / `aimio-richtext` 为迁移期重导出门面；另 `aimio-translate` / `aimio-config` / `aimio-i18n` / `aimio-update`）。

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
├── boot.rs                 启动链：参数 → 配置 → 工作区 → 首帧
├── single_instance.rs     进程单实例（平台壳）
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
│   ├── buttons.rs · icons.rs · menu_system.rs  自研按钮族 · 图标绘制 · 菜单/下拉面板（overlay + 遮罩）
│   └── motion/             动效标准库（不读 App）
│       ├── mod.rs          时长规格表 + 预设 fold / hover / reveal / fold_vertical
│       ├── spring.rs       Spring 物理弹簧 + spring_curve
│       ├── presence.rs     Presence 出现/消失状态机
│       └── layout.rs       布局过渡原语：LayoutSpec / hysteresis_cols / Slide
├── workspace/              分组侧栏、工作区扫描、文档与正文区
│   ├── mod.rs              文件夹扫描、路径规范化（零 UI）
│   ├── filter.rs           显示格式过滤（零 UI）：可见树缓存 / 目录剪枝 / 新建与当前目录例外（Q-156）
│   ├── section.rs          侧栏分组注册表与右栏表面切换（主页/资料库）
│   ├── home.rs · library_overview.rs  主页简单页 · 资料库概览占位
│   ├── sidebar/            侧栏（自研虚拟树行）
│   │   ├── mod.rs          扫描调度、拖宽、同步 sync_to、底部设置
│   │   ├── model.rs        可见行扁平化（纯逻辑）
│   │   └── paint.rs · tree.rs  截断文本/折叠箭头原语 · `ui.list`+canvas 行/命中/菜单
│   ├── document.rs · document_trail.rs · links.rs  文档状态/打开/切换/未保存事务 · 面包屑链（零 UI） · 任务/锚点/相对文档动作
│   ├── outline.rs · panes.rs · status_bar.rs  目录面板 · 正文区容器 · 阅读状态栏
├── md_base/                Phase-12 统一 Markdown 基座门面（M2c 后薄适配）：核心负责 RichDoc→Scene/DrawOp/HitRegion/A11yNode 与查询；此处仅 LayoutCache 端口适配（cpui 测量/媒体/文案）、PaintBackend（CpuiPaint：cpui 画布+图片/GIF/SVG 元素）、本地化门面与类型重导出、远程媒体需求从核心排版结果派生；阅读/缩略/译文覆盖层消费核心 Scene/query；模式层禁止自算排版
├── preview/                渲染演化区：块分发 + 各环节（Phase-3 W0 起；Phase-12 逐步迁入 md_base 并退役）
│   ├── mod.rs
│   ├── md_view.rs          块分发器 + 通用块布局（段落/标题/引用/链接/脚注/HTML align 传播；W3 拆出 md_list.rs 任务框、W4 拆出 callout.rs Callout）
│   ├── callout.rs          W4 GitHub Callout 五调（默认/自定义标题 + 子块）
│   ├── md_extra.rs         通用块辅助：frontmatter/块间距/系统浏览器打开（W4 自 md_view 拆出）
│   ├── md_window.rs        预览窗口化
│   ├── md_inline.rs        行内样式 → runs（`==高亮==` / 引用式链接图片 / 脚注上标 / 表格单元格富文本）
│   ├── inline_text/        自研行内富文本（Q-161 P4）：mod 构建/放置；layout 样式+片段+链接几何；wrap 测量/UAX#14 折行；paint 绘制；state 选区与复制
│   ├── table.rs            表格环节：自研布局/内容量权重列宽/行间列竖线/富文本单元格；W3 复制 TSV；W4 公式单元格与大表行虚拟化（table_tests.rs 测试拆分）
│   ├── lightbox.rs         图片 lightbox（W5）：全窗遮罩 / 1x~3x 缩放 / 拖动平移
│   ├── md_image/           图片环节（W3：SVG 子集 / GIF 首帧 / 远程图片会话；W5 点击开 lightbox）
│   │   ├── mod.rs          来源分派（data/本地/远程）+ ImageCache + 绘制/占位
│   │   ├── decode.rs       base64/data URL/魔数分派 + GIF 多帧合成；gif.rs 播放状态（W3 可见播放/暂停/reduce_motion）
│   │   ├── svg/            SVG 子集：geom/parse/css/style/gradient/marker + canvas 绘制 + tests（W5 圆弧/CSS/use/渐变/marker）
│   │   └── remote.rs       远程图片会话：后台线程 + mpsc + waker + 失败去重不重试
│   ├── code.rs             代码环节：标题栏/高亮/行号/复制/折行↔横滚 + 会话状态（W1）
│   ├── highlight/          自研词法高亮（plinth-syntax Apache-2.0 裁剪适配；lang/ + lexer/，W1）
│   ├── math/               数学环节（W2 自研 TeX 子集 + KaTeX 字体）
│   │   ├── mod.rs          块级渲染 + MathCache（源码+样式 LRU）+ 行内分派
│   │   ├── inline*.rs      W4 行内公式混排/选区：inline.rs 入口、inline_source 原文偏移、inline_layout 折行绘制、inline_select 选区命中
│   │   ├── paint.rs        MathBox → cpui Painter（文字/矩形/线段路径）
│   │   ├── tex/            TeX 子集解析（plinth-markdown Apache-2.0 适配；parser/ + table.rs）
│   │   └── layout/         盒子布局（plinth-typeset Apache-2.0 适配；scripts/accent/support）
│   ├── fonts.rs            随包字体：20 个 KaTeX 字体 → 8 个自定义字体栈（固定顺序）
│   ├── mermaid/            图表环节：flowchart / sequenceDiagram / pie；W5 增 classDiagram / stateDiagram-v2 / erDiagram
│   │   ├── mod.rs          渲染入口 + MermaidCache（源码+亮暗+宽度+底色 LRU）
│   │   ├── parse/          Mermaid 子集解析（plinth-markdown Apache-2.0 适配；flow/sequence/class/state/er）
│   │   ├── layout.rs       绘制项/文本折行/自适应缩放/分派；graph.rs + class/state/er.rs（W5 三新图与分层布局）
│   │   ├── flow.rs         flowchart 分层布局与形状/连线/子图
│   │   ├── sequence.rs     时序图参与者/消息/注释/框
│   │   ├── pie.rs          饼图扇区与图例
│   │   └── paint.rs        DiagramLayout → cpui Painter
│   ├── html/               HTML 环节（旧预览回退）：纯解析/构树/缓存改消费 `aimio-markdown::semantic::html`（`typeset::html` 已删除），此处只留 cpui 渲染与 HTML 表格（build_tests 随核心）
│   ├── footnote.rs         脚注环节（W4）：编号索引/全部引用块/`↩` 多回链/定义多段列表块级渲染
│   ├── document_theme.rs   阅读区配色 + 语法色表；typography.rs 单一排版规格表（TYPOGRAPHY / ReadingStyle）；diagram_theme.rs 图表规格/配色
│   └── body_width.rs       正文列宽四档（像素只在 UI 层）
├── editor/                 自研源码编辑器（Phase-9：model/layout/highlight/view）与编辑命令
│   ├── mod.rs              App 编辑替换统一入口（刷新 dirty）；model_tests.rs 单测
│   ├── editor_commands.rs · commands.rs  选区命令/包裹链接计划（快捷键门控）与共享编辑命令层（P5：键盘/右键菜单统一门控与执行）
│   └── find_replace.rs     查找替换（共享查找条外壳 `render_find_bar` + 源码命中状态；匹配算法在 `aimio-richtext::search`）
├── richtext/               所见即所得编辑页（Phase-10 W2~W7：解锁态；锁/两态状态机与桥）
│   ├── mod.rs · bridge.rs · preview.rs  会话状态/渲染入口/目录定位 · 锁与投影同步 · 公式/Mermaid 预览缓存
│   ├── display.rs · display_meta.rs · display_stamp.rs · boxes.rs · layout.rs · layout_inline.rs · inline_html.rs · layout_code.rs · layout_estimate.rs  展示项/脚注·callout·定义·图片源码元信息/修订戳哈希/几何盒 · 块布局/代码卡·源码框（含 pill/复制/折叠 chrome 矩形）· 行内样式/同源折行/行盒基线 · kbd/sub/sup 标签 · 大文档估算
│   ├── table_layout.rs · table_scroll.rs · geometry.rs · chrome.rs  表格智能列宽/行等高/行网格与块外间距/callout/引用几何 · 宽表每表横向偏移/滚动条绘制·拖动·滚轮/单元格最小可见 · 命中与光标 · 代码 chrome/callout 头/frontmatter 展开折叠/行内对象胶囊命中与矩形
│   ├── paint.rs · paint_inline.rs · paint_code.rs · paint_table.rs · image.rs  自绘与预览 · 行内富文本（表格单元格视口字形裁剪）· 代码卡/源码框与复制按钮/折叠图标 · 表格网格与视口裁剪 · 独占图片预览
│   └── input.rs · input_source.rs · navigate.rs · command.rs · link_panel.rs · inline_panels.rs · callout_panel.rs · clipboard.rs · chrome_ui.rs · menu.rs · menu_groups.rs · find.rs · toolbar.rs · slash.rs · popup.rs  输入/源码框输入/表格滚轮与方向键同列 · 命令与链接面板 · 行内公式浮层与图片/引用图面板 · callout 头编辑面板 · Markdown/TSV 复制粘贴与源码框粘贴 · 自绘 chrome 透明可访问按钮（Role::Button/aria/tooltip）· 右键菜单与展开分组（含提示块转换/复制代码）· 编辑页查找查找条/跳转滚动 · 选区浮动工具栏与转换下拉/斜杠命令（清理一步撤销）/共用弹层行；`tests_align`/`tests_phase11_find`/`tests_phase11_w3*`/`tests_phase11_w4*`/`tests_phase11_w5` 断言
├── translate/              翻译流程与视图
│   ├── mod.rs              单元/缓存/会话编排
│   ├── translate_run.rs    会话执行
│   ├── translate_export.rs 导出
│   ├── translate_group.rs  分组与失败重试
│   ├── translate_view.rs   译文视图
│   └── translate_window.rs 对照窗口化
├── settings/               设置页与配置持久化
│   ├── mod.rs              设置页框架；settings_display.rs 显示分区（Q-156）
│   ├── settings_editor.rs  模型编辑对话框
│   ├── settings_editor_models.rs
│   ├── settings_probe.rs   连接测试/模型列表/目录拉取
│   ├── settings_provider.rs
│   ├── settings_shortcuts.rs
│   ├── settings_translation.rs；reading.rs W2 字号/行距/四档正文宽
│   └── config_store.rs     配置写回 + provider 重建
├── files/                  文件动作与保存
│   ├── mod.rs
│   ├── file_ops.rs         重命名/移动/删除/新建
│   ├── file_ops_fs.rs      文件名与 fs 辅助（零 UI）
│   └── save.rs             原子写、关窗保存确认
└── gallery/                文档库宫格
    ├── mod.rs              网格渲染与交互（绝对定位槽位）
    ├── data.rs             卡片数据与纸源/快照状态
    ├── layout.rs           槽位布局过渡状态机（(col,row) 槽位 / 网格弹簧 / 类型淡化）
    ├── motion.rs           卡片弹簧常数与 CardSpring（业务）
    ├── rebuild.rs          宫格周期后台重建（卡片列表 stale-while-revalidate）
    ├── snapshot.rs         宫格快照来源（视图键 + 离屏渲染；转场骨架的场景实现）
    ├── thumb/             缩略图专用模块（Phase-7.1 / Q-158）：scale 缩放 / state 当前目录缓存与淡入状态机 / skeleton 固定骨架 / prefetch 当前目录按需后台加载 / render 首屏渲染
    ├── transition.rs       页面转场骨架（场景无关：意图 / 位图合成 / 降级）
    └── card/               卡片绘制（mod 卡面与缩略元素层叠 / folder 文件夹卡 / paper 纸堆 / thumb 纸与标题）
```

### 替换接缝（自研替换的落点）

每个环节 = 一份交换数据 + 一个落点。替换实现时只改「落点」，交换数据另一侧的模块不动。

| 环节 | 交换的数据 | 现状 | 替换落点 | 不动 |
|---|---|---|---|---|
| Markdown 解析 | `aimio_md::Document`（块/行内 + 原文偏移 + 大纲；门面重导出 `aimio-markdown::parse`） | `markdown` crate → 自有 `Node` 映射 | `crates/aimio-markdown/src/parse/` 映射与 `Document` 建模（Phase-12 M1 迁入） | 全部 UI |
| 翻译源 | `aimio_translate::TranslationProvider` | OpenAI 兼容 / 免费源 / mock | 新 provider 实现 | 翻译会话与视图 |
| 行内样式 | `Vec<Run>`（文本段 + 样式） | `md_inline`（W4：`==高亮==`/引用/脚注；W5：`render_cell_runs` 表格单元格富文本） | `preview/md_inline.rs` | 块渲染 |
| 块排版 | `LaidBlock` / `Item`（位置 + 尺寸 + 待绘内容） | **渐进中**：W0 拆分发器 + 环节模块；通用块仍边遍历边绘制，规格表在 `document_theme` | 新增 `preview` 排版模块 | 绘制层 |
| 表格 | 同上 | `preview/table.rs`（W5 自研：内容量权重列宽、≤5 列铺满/>5 列横滚、行间列竖线、富文本单元格、GFM 对齐） | 换列宽/样式改 `table.rs` 与 `TableSpec` | 其它块 |
| 代码 | 同上 | `preview/code.rs` + `preview/highlight/`（W1 词法高亮定稿/行号/复制/折行横滚，所有者已验收） | 换高亮改 `highlight/`，换排版改 `code.rs` | 其它块 |
| 数学 | 同上 | `preview/math/`（W2 自研 TeX 子集 + KaTeX 字体：块级居中/行内自绘混排/失败回退；解析 `tex/`、布局 `layout/`、绘制 `paint.rs`） | 换 TeX 子集改 `tex/`，换排版改 `layout/` | 其它块 |
| Mermaid | 同上 | `preview/mermaid/`（W3 自研 flowchart/sequence/pie 子集：canvas 自绘、按源码·亮暗·宽度缓存、失败显示原因 + 源码） | 换图类型/语法改 `parse/`，换布局改 `flow/sequence/pie.rs` | 其它块 |
| HTML | 同上 | `preview/html/`（W4：手写扫描器、白名单块/行内、img/picture 暗色源与 width 边界、align 传播、h1-h6 字号、details 展开、混排流式图片） | 换扫描器/标签改 `parse.rs`/`build.rs`，换绘制改 `mod.rs` | 其它块 |
| 脚注 | 同上 | `preview/footnote.rs`（W4：`FootnoteIndex` 编号 + 定义行编号/`↩` 回链；引用上标 + 内部 URL 跳转） | 换编号/跳转改 `footnote.rs` + `md_view::LinkClick` | 其它块 |
| 图片 | 图片状态与尺寸查询 | `preview/md_image/`（W3：SVG 子集/GIF 首帧/远程会话；W5：`draw_content` 点击交 `lightbox`）+ `preview/lightbox.rs`（遮罩/缩放/平移） | 换 SVG 改 `svg/`，换远程改 `aimio-update::remote_image`，换查看器改 `lightbox.rs` | 排版 |
| 绘制 | cpui 调用 | `preview/*` + `ui/` | 换渲染器时集中改这一层 | 解析与排版 |

注：

- 现阶段层间接口就是「函数 + 数据结构」，不预造 trait；出现第二个实现（例如表格自研与 cpui 内置并存）再抽接口——与 `TranslationProvider` 同理，有真实替换需求才抽象。
- Phase-3 W0 已把代码/数学/Mermaid/HTML/脚注立成 `preview/` 下独立环节文件，`md_view` 只保留块分发与通用块布局；Phase-6 W0 排版规格表拆到 `preview/typography.rs`（`ReadingStyle` 携带颜色+按阅读偏好推导的 `Typography`，原文/译文/分栏共用）。
- Phase-3 W1 代码块增强在 `code.rs` + `highlight/`：词法高亮只保留按行状态机扫描并改写为字节偏移，`HighlightCache`（内容哈希 LRU 上限 64）与折行/复制反馈会话状态挂 `App::code_session`；`CodeCtx` 把会话句柄沿 `md_view` 递归透传；语法色表 `SyntaxColors` 归 `document_theme`。
- Phase-3 W2 公式在 `math/` + `fonts.rs`：解析/布局适配 plinth（Apache-2.0 声明保留），输出 cpui `canvas` 绘制项（文字/矩形/线段）；块级居中、行内段落由 `math/inline.rs` 自绘混排（不撑行高、失败回退原文）；`MathCache`（源码+显示模式+字号+颜色，上限 128，失败也缓存）挂 `App::math_cache`，经 `CodeCtx.math` 透传；`MathSpec` 进 `TYPOGRAPHY`；20 个 KaTeX 字体注册成 8 个固定顺序的 `FontKind::Custom(0..7)` 栈（`preview/fonts.rs` 常量）。
- 含行内公式的段落/标题不走 `rich_text`，由 `math/inline.rs` 整段 `canvas` 自绘并保留链接点击；不含公式的段落零回归。
- Phase-3 W3 图表与图片：Mermaid 解析适配 plinth-markdown（Apache-2.0 声明保留）、布局参考 plinth-typeset `diagram` 自研，`MermaidCache` 按（源码+亮暗+宽度+底色）LRU 64；图片 `md_image/` 含 SVG 子集（渐变近似、`<image>` 忽略、圆弧/`<use>` 占位）与 GIF 首帧；远程下载/缓存只在 `aimio-update::remote_image`，`RemoteImages` 后台线程+`mpsc`+`ui.waker()`。W3 验收修正：`html/` 先行 HTML 白名单图片部分（`img`/`picture` 暗色源、内联混排、流式图片、width）；`BlockWindow` 仅在连续同窗口帧回填测量，目录跳转按实际渲染对齐（P-018）；`diagram_theme` 提供 `DiagramSpec`/`DiagramColors`。
- Phase-3 W4：HTML align/`h1-h6`/details/width 边界、脚注编号+`↩`+跳转、引用解析、`==高亮==` 落地；拆分 `md_extra.rs`/`math/inline_tests.rs`；详见 [04-w4 设计稿](../design/specs/phase-3/04-w4-html-footnotes-highlight.md)。
- Phase-3 W5：自研表格 `table.rs`（内容量权重列宽、≤5 列铺满/>5 列横向滚动、行间与列竖线、`table_border` 边线、富文本单元格、表头底色/圆角）+ `lightbox.rs`（点击块级图片开遮罩，Esc/遮罩/按钮关闭，1x~3x 缩放/拖动，`App.lightbox` 根层覆盖且模态门控）；详见 [05-w5 设计稿](../design/specs/phase-3/05-w5-table-lightbox.md)。

### 动效层（组件化边界）

动效按三层组织：**驱动原语**（`Spring` / `Tween` / `Presence`）、**预设**（`fold` / `hover` /
`reveal` / `lift` / `dip` / 布局过渡与时长档位表）、**场景**（卡片姿态、页面转场）。只有前两层是
「可直接调取」的组件；场景定制留在业务组。

- 原语不带业务参数；物理驱动与时长驱动分开；出现/消失统一走 `Presence`；不预造抽象。
- 完整盘点、接口草案、`reduce_motion` 开关与迁移顺序见 [03-motion-library](03-motion-library.md)。

Phase-2 W1 已拆 `ui/motion/{mod,spring,presence}`、宫格常数与 `CardSpring` 归 `gallery/motion.rs`、
接入 `reduce_motion`；W2 卡片按钮参数化、转场骨架按「视图键 + 快照渲染函数」解耦（宫格来源在
`gallery/snapshot.rs`）；W3 布局过渡落 `ui/motion/layout.rs` 原语 + `gallery/layout.rs` 槽位状态机并
接入真实宫格（2026-12-15 已通过所有者实机验收）。

### 组职责与负范围

| 组 | 职责 | 不做什么 |
|---|---|---|
| entry | crate 入口、`App` 状态体、启动链、单实例 | 不放具体页面 |
| shell | 顶栏、菜单、快捷键、文件对话框、toast | 不放页面内容与渲染细节 |
| ui | 主题 token、通用控件、动效原语与预设 | 不读 `App`、不带业务参数、不渲染整页 |
| workspace | 分组侧栏与自研树行、主页简单页、资料库概览占位、文档打开/切换、正文区容器、大纲、状态栏、工作区扫描 | 不放 Markdown 渲染 |
| preview | 块级/行内渲染、窗口化、图片、阅读主题、列宽 | 不改文档状态 |
| editor | 自研源码编辑器（模型/排版/着色/视图）、选区命令、查找替换（共享查找条外壳 + 源码命中状态） | 不渲染预览正文（在 preview） |
| richtext | 解锁编辑页富文本渲染/输入/IME/撤销/剪贴板/格式命令/右键菜单/表格与复杂块源码框/预览/独占图片源码框+预览位图叠加/大文档降级/与预览同口径逐块排版/宽表横向滚动与视口裁剪/方向键同列/选区浮动工具栏与转换下拉/斜杠命令菜单（共用自绘弹层）/Markdown·TSV 复制粘贴/行内公式锚定浮层/图片·引用图面板/代码块 pill·复制按钮/callout 头编辑与引用转换/frontmatter 展开源码框编辑；锁与布局状态机、投影同步桥（Phase-10 W2~W7；Phase-11 W1 结构编辑/块转换/输入规则/pending/链接面板/右键分组；W2 编辑页查找/替换与共享查找条；W3 浮条/斜杠/宽表横滚/同列方向键/单元格 `<br>`；W4 剪贴板与复杂块 UI；W5 chrome 透明可访问按钮/公式预览 Image 角色） | 不做 Markdown 往返/事务（在 `aimio-richtext`）、不改预览渲染 |
| translate | 翻译会话、译文视图、导出、对照窗口化 | 不做 Markdown 解析（在 `aimio-md`） |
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

- 依赖：`aimio-markdown`（Phase-12 总后端：`parse`/`document`/`semantic`/`render`/`typeset`/`scene`/`query` 已迁入；app `md_base` 仅余端口适配/场景生成门面/绘制适配；旧 `aimio-md`/`aimio-richtext` 为迁移期门面）、`aimio-translate`（切分/缓存/provider）、`aimio-config`（配置）、界面文案（`.ftl`）与 cpui；cpui 只在本 crate。
- 新 crate 边界：Phase-12 ADR-0015/0016 起允许独立逻辑 crate 收拢后端（`aimio-markdown` 已落；app 内其它纯逻辑按 `docs/design/specs/phase-12/03-app-backend-extraction-inventory.md` 排期分批下沉）。

## 风险与待决

- **`title_bar` 是根编排**：依赖侧栏、预览、翻译、设置、宫格等 20 个模块，是当前最大的耦合点；
  本篇只给它一个家，不解耦。若要做解耦，另立任务。
- **`settings` 组最大**（12 文件 / 3,727 行，含 Q-156 `settings_display.rs`）：后续若继续增长，优先拆 `settings` 内子目录
  （如 `settings/provider/`），而不是跨组搬文件。
- **新增 crate（待所有者批准）**：把 `workspace` + `document_trail` + `file_ops_fs` 提升为
  `aimio-workspace` 类 crate，属架构级变更（新依赖面 / 跨阶段影响），需 Phase 轨 + ADR；
  触发条件：出现第二个入口或复用方、或需要独立发布/独立测试隔离。批准前不做。
- **排版中间层缺失**：`md_view` 遍历 `Node` 直接绘制，表格/代码/公式混在分发分支；自研任一环节前
  先引入 `LaidBlock` / `Item` 排版中间层（参考 plinth-typeset），属渲染升级阶段（backlog 已登记）。
  在此之前，自研只能以「替换 `md_view` 里的单个分支」进行，边界不如目标态干净。
- **第二场景（项目仓库管理，后期规划）**：文件夹卡 = 仓库，点击进入简介 / Git / 代码；完整动效与
  浏览宫格相同，复用卡片、弹簧与 Enter / Exit 转场。业务文件未来可独立成 `repo/` 组（Git 集成先走
  ADR），卡片/动效/转场仍属 `gallery` 组件层。实现前：卡片按钮参数化、转场与「视图键 + 快照来源」解耦。
- **布局过渡（Phase-2 W3）**：窗口拉伸 / 列数断点的槽位重排已实现（`ui/motion/layout.rs` 通用原语
  + `gallery/layout.rs` 槽位状态机 + `gallery/mod.rs` 绝对定位渲染）；槽位按 `(col,row)` 存活，
  不做按卡片 id 的飞行或卡片排序/增删动画（详见 [03-motion-library](03-motion-library.md)）。
  2026-12-15 所有者实机验收通过（手感很好；滚动锚定无跳动）。
- **动效组件化**：W1（`ui/motion` 子模块拆分、宫格常数归位、`reduce_motion`）、W2（卡片按钮
  参数化、转场骨架与快照来源解耦）已完成；W3 实现完成待目测，按
  [phase-2 合同](../design/plans/phase-2-motion-kit.md) 收尾。
- **迁移期路径改写**：全 crate `crate::` 引用约 319 处、`super::` 约 30 处；按「关键设计与约束」
  的路径规则机械执行（`git mv` → 组根声明 → 路径改写 → 门禁），门禁全绿才算完成。
