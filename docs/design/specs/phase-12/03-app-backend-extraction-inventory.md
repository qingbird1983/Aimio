# Phase-12 补充调研/设计：app 内可独立后端清单与入口分组

- 状态：已定稿（2026-12-21 M0 评审通过；静态依赖扫描 + 逐文件职责归类）；P0 `aimio-markdown` 骨架 + `parse`/`document`/L1 `semantic`/L2 `render`/L3 `typeset`/L4 `scene`/`query`/M3 图片媒体收口 + M4a 核心编辑显示态 + M4b 编辑页切换核心 `edit` + M4c-1 显示 Markdown 标记开关 + M4c-2 旧预览清理与守卫固化已落地（见 [01 §10/§11](01-md-backend-layering.md) 与 [M4c 阶段报告](m4c-report.md)），P1 `aimio-workspace` 已落地并验收（Phase-14，公开入口见 [crate README](../../../../crates/aimio-workspace/README.md) 与 [Phase-14 设计稿](../phase-14/00-workspace-backend.md)），P2~P4 已落地并验收（Phase-15：`aimio-editor`、`aimio-translate` 扩展、`aimio-gallery`、`aimio-platform`，公开入口见各 crate README 与 [Phase-15 设计稿](../phase-15/00-backend-remaining.md)）
- 日期：2026-12-21
- 关联：[ADR-0015](../../adr/ADR-0015-independent-markdown-core.md) ·
  [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../../standards/11-backend-first.md)（执行规范） ·
  [后端分层设计](01-md-backend-layering.md) · [语法覆盖矩阵](02-syntax-coverage-matrix.md) ·
  [research/09 旧版后端职责排查](../../research/09-app-backend-layering.md) ·
  [architecture/02-app-modules](../../../architecture/02-app-modules.md) · [roadmap](../../roadmap/00-roadmap.md)
- 何时读：规划 crate/后端域拆分、把 app 内逻辑下沉、定义后端入口/端口、移动文件或新增域能力前。
- 说明：行数取自 2026-12-21 `crates/aimio-app/src/`（含测试，四舍五入）；「零 cpui/App」是静态扫描事实，
  不等于自动可抽（其中仍有纯视图模型/动效或旧 `preview` 依赖），下表逐项标注真实归属与接缝。

## 1. 结论：app 零纯逻辑，所有与 UI 无关的能力归后端分组并暴露入口

- **原则（ADR-0016）**：`aimio-app` 只保留 UI 显示、cpui 适配、交互覆盖层与语句编排；凡是解析、
  领域模型/状态机、算法、文件/网络/进程/缓存/调度、校验/归一、文档/Markdown 排版几何与命中、
  数据索引/过滤等**与 UI 无关的纯逻辑全部归后端分组**，对外只暴露明确的公开入口（命令/查询/事件/
  数据结构）。App 不 import 后端私有模块，不把逻辑包一层写在 `App` 方法里；混合文件先拆接缝。
- **后端域分组（按域不按文件，不要求每个模块一个 crate）**：
  1. `aimio-markdown`（总后端，ADR-0015）：`parse`（原 `aimio-md`）/`document`（原 `aimio-richtext`）/
     `semantic`/`render`/`media`/`typeset`/`scene`/`query`/`ports`；
  2. `aimio-workspace`：工作区扫描/路径/格式过滤/树模型/文档会话/缓存与保存/文件动作/链接解析/
     大纲提取/面包屑；
  3. `aimio-editor`：源码编辑器模型/行布局/高亮状态/命令/查找替换；富文本编辑会话命令/查找/导航/
     剪贴板变换（文档真源仍在 `aimio-markdown::document`）；
  4. `aimio-translate`（扩展现有）：无头翻译会话/任务调度/行分组/窗口估算/导出编排/提供商探测与
     模型目录；`aimio-config`/`aimio-i18n`/`aimio-update` 维持既有逻辑层职责；
  5. `aimio-gallery`（先可作为 workspace 同组模块）：卡片/目录数据装配、缩略图任务状态机、预取调度/
     缓存策略（输出任务/状态，渲染由 app 调 `aimio-markdown`+媒体端口）；
  6. `aimio-platform`（先可作为独立模块）：单实例互斥/IPC/文件转发等 OS 无头能力（消息框等界面由
     app 适配）。
- **扫描事实（app 约 8.4 万行，含测试）**：
  - Markdown 家族是主体：`preview/` 31,471、`md_base/` 7,610、`richtext/` 15,354 中渲染/排版/解析/
    显示模型纯逻辑整体迁入 `aimio-markdown` 各层；旧 cpui 绘制/覆盖层留 app 适配或随旧路径 W5 删除。
  - 今日零 `cpui`/零 `App` 且边界清楚可立即收拢：**2,361 行**——工作区/文件域 1,171 行
    （`workspace/mod.rs` 465、`workspace/sidebar/model.rs` 376、`workspace/document_trail.rs` 125、
    `files/file_ops_fs.rs` 205）与源码编辑器核心 1,190 行（`editor/model.rs` 599、`layout.rs` 373、
    `highlight.rs` 218）。
  - 混在 App/UI 文件中、先拆接缝再下沉的纯逻辑候选：**约 3,000~4,500 行**（工作区/文档/文件/链接/
    大纲、编辑器命令/查找、富文本显示/会话、媒体编解码、翻译会话/窗口/导出、设置探测/模型目录、
    宫格数据/预取/状态、单实例 IPC）。它们不是「可做可不做」：按 ADR-0016 必须下沉，只是按批次排期。
- **留在 `aimio-app`**：只有 UI/适配/瞬态界面状态与语句编排——`ui/`（控件/token/动效）、`shell/`
  （菜单/确认框/顶栏/通知/快捷键 UI；`dialogs.rs` 是 rfd 平台适配）、`workspace/` 的 panes/侧栏绘制/
  reading_base/滚动、`richtext/` 面板/工具栏/paint/overlay、`editor/view/`、`translate/` 视图覆盖层、
  `settings/` 页面、`gallery/` 卡片/转场/布局/绘制、`boot.rs`/`app.rs`/`i18n.rs`/`paint_layer.rs`。
- **净 crate 数**：逻辑 crate 由 6 个（`aimio-md`/`aimio-richtext`/`aimio-translate`/`aimio-config`/
  `aimio-i18n`/`aimio-update`）→ `aimio-markdown`（吸收 md+richtext）+ 既有 4 个 + `aimio-workspace` +
  `aimio-editor`（`aimio-gallery`/`aimio-platform` 视复用可先为模块/crate）= **约 7~9 个逻辑 crate**；
  不为每个文件造 crate，但纯逻辑不留在 app。

## 2. `aimio-markdown` 总分组内部类（Markdown 家族落位）

| 类 | 现有来源（行数） | 现状/可复用内容 | 目标归属 |
|---|---|---|---|
| `parse` | `crates/aimio-md`（886 行，零 UI，依赖 markdown-rs） | mdast → AST/原文偏移/大纲；`aimio-richtext`/`aimio-translate`/app 消费 | `aimio-markdown::parse`（对外保留公共接口；更新 translate 等引用） |
| `document` | `crates/aimio-richtext`（9,799 行，零 UI） | `RichDoc` 块树/runs/源范围、导入导出/往返保真、事务/撤销、meta/search | `aimio-markdown::document`（编辑真源仍在此；零 UI） |
| `semantic` L1 | `preview/html/{parse,build,align}`（纯解析/对齐；`md_inline` 部分）、`md_base` 语义部分、`richtext/display*.rs`（M4b 迁核心、M4d 已删；现由 `aimio-markdown::semantic`/`query` 承担） | 语法归一/块族/行内节点/HTML align/引用/图片分类/属性轴；**M1~M3 ✅**：`semantic::html` 唯一解析/`HtmlCache`，L1 源位置投影 `LayoutGroup`/`SourcedInline`（`typeset/html` 已删） | `aimio-markdown::semantic` |
| `render` L2 | `preview/highlight/**`（4,077 行全零 UI）、`preview/typography.rs` 566、`document_theme.rs` 565、`diagram_theme.rs`、`fonts.rs`、`md_base` 样式/占位/高亮调用 | 高亮词法/主题调色板/字体角色/代码/表格/占位文案键 | `aimio-markdown::render`（自有颜色/字体角色） |
| `media` L3 输入 | `preview/md_image/svg/**`（2,450 行纯 SVG 子集）、`decode.rs` 557、`gif.rs` 210、`remote.rs`（线程/waker/update 耦合；旧 `cache.rs` 已随 M4d 删除）、`md_image/mod.rs`（部分绘制留 app） | 图片分类/尺寸/圆角/状态/占位策略、SVG/GIF/位图解码与资产缓存端口 | `aimio-markdown::media` + app `MediaProvider` 适配；网络仍 `aimio-update` |
| `typeset` L3 | `preview/math/**` 5,246（TeX 解析/布局为主）、`mermaid/**` 7,460（解析/图布局/路由为主）、`inline_text/wrap.rs` 226（折行）、`table.rs` 546（列宽/表格）、`preview/callout|footnote` 语义/布局、`md_base/**` 7,610 排版内核 | 唯一 `InlineFlow`/`BlockFlow`、公式/图表/表格/代码/列表/callout/图片布局、缓存/窗口化/查询；**M2b/M3 ✅**：唯一图片流/块策略与 `LayoutTable{from_html}`、`FlatInline` 输入、`LaidBlock.media_requests` | `aimio-markdown::typeset`（公式/图表/高亮子模块；旧 `md_base` 拆除） |
| `scene`/`query`/`ports` | `md_base/{types,paint,query,scroll_clip,inline_spans}` 与 app 覆层职责重组 | 自有几何/颜色/绘制指令、命中/选区/光标/锚点、`TextEngine/MediaProvider/Localizer` 端口 | `aimio-markdown::{scene,query,ports}`（**M2c ✅ 2026-12-21**：`scene::build`/`query/` 已落，`md_base/query.rs`、`reading_base/image_layer.rs`、`item_static.rs` 删除，app `tests/structure_guard.rs` 固化；**M3 ✅**：`Scene.media_requests` 汇总与 app `remote_wanted` 派生） |
| 重复待退役（已收口） | `preview/{md_view,md_window,code,lightbox,...}` 旧渲染外壳、`md_base` 残片 | `richtext/{layout*,paint*,table_layout,boxes,geometry,display*}` 已于 **M4b（2026-12-21）** 删除并迁入核心（后随 M4d 删除）；**M4d（2026-12-21）已删除**核心 `aimio-markdown::edit/`（编辑专用排版层）与 app `richtext/` 旧自造模块/旧 `md_image/cache.rs`，编辑显示统一基座（ADR-0017）；**M4c-2（2026-12-21）已删除**旧预览回退（`base_reading.enabled`/`md_view`/`md_window`/`md_extra`/`md_inline`/`md_list`/`table`/`callout`/`code`/`html`/`inline_text`/`math/inline*` 与旧高度表/旧对齐测试），`preview/` 仅留共享支撑（`document_theme`/`typography`/`diagram_theme`/`fonts`/`highlight`/`footnote`/`lightbox`/`body_width`/`md_image`/`math`/`mermaid`）；app `structure_guard` 5 条 + 核心 `dependency_guard` 6 条 | 不复制成新后端；后续仅按 ADR-0016 下沉 P1~P4 其它域 |

> 备注：`preview/math`、`mermaid`、`md_image` 保留 app 侧引擎/解码适配（TeX 解析/布局、Mermaid 解析/布局、图片解码/SVG/GIF/远程会话），经 `MediaProvider` 端口与核心 `Scene`/`PaintBackend` 资产供基座/编辑页使用；旧渲染分支已于 M4c-2 删除（`draw_box`/`draw_layout_at`/`svg::paint` 等绘制适配点保留），不要整目录原样搬成独立 crate；进一步核心化不在 Phase-12 M4 范围。

## 3. 其它后端分组清单（全部为纯逻辑下沉目标，按优先级排序）

| 目标分组 | 模块/文件（现有行数） | 必须下沉的纯逻辑 | 当前纠缠 / 拆分接缝（留 app 的部分） | 优先级 |
|---|---|---|---|---|
| **`aimio-workspace`**（工作区/文件/文档域） | 零 UI 现成：`workspace/mod.rs` 465、`workspace/sidebar/model.rs` 376、`workspace/document_trail.rs` 125、`files/file_ops_fs.rs` 205；混合：`workspace/document.rs` 556、`filter.rs` 268、`links.rs` 325、`outline.rs` 342、`files/file_ops.rs` 593、`files/save.rs` 232 | 目录扫描/格式过滤/路径规范化/工作区根、可见树模型、面包屑、文档加载/解析/切换/缓存/关闭/未保存判定、文件动作（新建/重命名/移动/删除回收站）、命名冲突/路径校验/大小写改名/缓存目录迁移、原子写盘、链接锚点/相对 `.md` 解析、大纲提取 | 渲染未保存/翻译提示（`render_unsaved` 等）留 app；确认框/侧栏刷新/toast 留 app；`links` 的页面跳转留 app；`filter` 不再读写 `App.visibility` 而返回过滤结果；App 只持 UI 状态并调用服务 | **P1（高）**：先搬 1,171 行零 UI 骨架，再拆混合文件（预计再收 ~1,000~1,500 行） |
| **`aimio-editor`**（编辑器后端域；文档真源仍在 `aimio-markdown::document`） | 源码编辑器零 UI：`editor/model.rs` 599、`editor/layout.rs` 373、`editor/highlight.rs` 218；混合：`editor/find_replace.rs` 420、`commands.rs` 274、`editor_commands.rs` 393；富文本：`richtext/{command,input_source,clipboard}.rs` 混合（M4d 后仅剩基础文本覆盖层，查找/导航等已随自造层删除）；原 `richtext/{display,display_stamp}` 纯投影经 M4b 迁入、M4d 已删 | 源码编辑器文本/选区/撤销栈/事务、可视行布局、高亮区间状态、命令分发/执行、查找替换算法；富文本编辑会话命令/选区状态机（可编辑判定与导航在核心 `aimio-markdown::query::caret`）、Markdown/TSV 剪贴板变换；M4d 后编辑页显示层统一走基座，无编辑器专用排版 | `editor/view/`、`richtext` 覆盖层/IME/事件适配留 app；`richtext` 原自造排版/面板/工具栏模块已随 M4d 删除（ADR-0017），不得回潮；属性块编辑后期基于基座 `Scene` 命中 + `query` + `RichDoc` 事务重设计 | **P2（中高）**：先收源码 1,190 行+纯命令/查找；富文本会话在 M2/M4 核心稳定后收口 |
| **`aimio-translate`（扩展现有 crate，不新建）** | app `translate/` 2,389：`translate_run.rs` 488、`translate_window.rs` 259、`translate_group.rs` 154、`translate_export.rs` 217；`translate_view.rs`/`translate_base.rs` 为覆盖层 | 无头翻译会话状态机/线程调度/领取/取消/重试/回填、可见行窗口/续译估算、行分组/拼接、导出文件内容/路径编排、翻译缓存回填策略 | 现直接读写 `App` 字段与 toast/弹窗；拆为服务命令/事件（由 app 轮询/转发）；视图与覆盖层留 app；不新建 crate | **P3（中）**：在 W5 前顺带迁入；纯状态机/分组/导出先搬 |
| **`aimio-config` / `aimio-update`（扩展现有）** | `settings/config_store.rs` 21、`settings/settings_probe.rs` 463（连接测试/模型列表/models.dev 拉取，线程+mpsc+waker）；设置页其余 ~3.3k 为 UI | 配置写回/校验/迁移与 provider 重建触发；连接探测、模型列表请求、models.dev 目录拉取与缓存写入 | `settings_*` 页控件/toast 留 app；`settings_probe` 事件/协议/状态机下沉，App 仅转发事件并映射通知；探测复用 `aimio-translate`/`aimio-update`/`aimio-config` 既有能力，不新建 crate | **P3（中低）**：按需顺带清理，纯协议/编排入现有后端 |
| **`aimio-gallery`**（可先为 workspace 同组模块） | `gallery/data.rs` 334、`thumb/prefetch.rs` 465、`thumb/state.rs` 399、`thumb/scale.rs` 78；其余卡片/转场/布局/绘制为 UI | 卡片模型/目录前文档/扫描装配数据、缩略图任务状态机/失败重试、预取队列/优先级/缓存预算、缩略样式规格（调 `aimio-markdown` 缩放参数） | 现深绑 `App.gallery_cards`/`scan_epoch`/waker/侧栏状态；拆为 `GalleryIndex`+`ThumbJobs` 纯服务（状态/命令/事件），App 持服务句柄并驱动绘制/转场；渲染本身留 app 调核心 | **P4（低~中）**：先抽数据装配/任务队列策略（去 App 字段），不急于单独造 crate |
| **`aimio-platform`**（可先为独立模块） | `single_instance.rs` 437（Win32 互斥/命名管道/文件转发） | 单实例互斥、IPC 监听/路径转发协议、第二实例退出判定 | `MessageBoxW` 等用户提示由 app 适配器显示；进程入口编排留 `boot`；可在模块稳定后独立 crate，不混入 workspace/markdown | **P4（低）**：先模块隔离去 UI/App 依赖，按需再提 crate |

## 4. 各后端入口与 App 接线（入口草案，实施时在合同/设计里定签名）

> P1 `aimio-workspace` 已落地：实际公开入口以 `crates/aimio-workspace/src/lib.rs` 与 crate README 为准
> （[Phase-14 设计稿](../phase-14/00-workspace-backend.md)）；P2~P4 已落地（Phase-15）：`aimio-editor`/
> `aimio-gallery`/`aimio-platform` 与 `aimio-translate` 扩展入口以各 crate `lib.rs` 与 README 为准
> （[Phase-15 设计稿](../phase-15/00-backend-remaining.md)）；下表其余分组仍为入口草案。

| 后端分组 | 公开入口/服务（命令/查询/事件/类型） | App 侧调用/适配（不实现逻辑） |
|---|---|---|
| `aimio-markdown` | `parse`（AST/偏移/大纲）、`document`（`RichDoc`/事务/往返/meta）、`normalize → SemanticDoc`、`render → StyledDoc`、`typeset → LaidDoc`、`scene(laid, viewport, UiState) → Scene`、`query`（命中/选区/光标/锚点）及端口 trait | cpui `TextEngine`/`PaintBackend`/`MediaProvider`/`Localizer` 实现；覆盖层转发事件、画叠加物/光标/选区；读 `Scene`/`query` 渲染，不含语法/几何判断 |
| `aimio-workspace` | `WorkspaceService`（扫描/过滤/树模型/根匹配）、`DocumentService`（打开/切换/加载缓存/关闭/未保存判定/另存）、`FileService`（新建/重命名/移动/删除/命名冲突/路径校验/缓存迁移/原子写）、`LinkResolver`（锚点/相对链接解析）、`OutlineExtractor`（标题→大纲条目） | App 持 UI 状态与用户确认流程；调用服务拿结果/计划/错误，再由覆盖层显示对话框/toast/刷新侧栏；不直接 fs/解析/过滤业务 |
| `aimio-editor` | `SourceEditor`（模型/选区/撤销/命令/查找替换/可视行布局/高亮状态，向导出的行/光标几何）、`RichEditSession`（作用于 `aimio-markdown::document` 的编辑命令/查找/导航/剪贴板变换，产出事务/选区/高亮计划） | 输入/IME/绘制/菜单/面板由 app 适配；只把事件翻译成命令并应用返回的事务/几何/选区；不持有第二套文本模型/查找算法/导航规则 |
| `aimio-translate` | `TranslationSession`（异步命令/事件/结果，waker 端口）、`RowPlan`（分组/窗口/续译估算）、`TranslationExport`（导出内容/路径计划）、`ProviderProbe`/`CatalogClient`（探测/目录状态） | app 通过事件通道轮询结果并映射 cover/toast；翻译视图/设置页只渲染结果与发命令；覆盖层不拼会话状态机/导出规则 |
| `aimio-config` / `aimio-update` | 配置保存/归一/迁移/校验、provider 重建信号；更新检查/远程下载缓存；探测/目录协议经现有类型 | app 适配设置页控件、文件对话框、通知；不自行写配置/联网/做探测协议 |
| `aimio-gallery` | `GalleryIndex`（目录→卡片数据/前文档/排序）、`ThumbJobScheduler`（请求/取消/优先级/预算/事件） | app 持服务并驱动绘制/转场/点击；缩略图通过 `aimio-markdown` 排版/媒体端口输出，App 不持预取/缓存业务 |
| `aimio-platform` | `SingleInstance`（acquire/send/forward 计划）、`PlatformPath` 协议 | app 仅显示提示/退出/接收入口动作；不编程 FFI 逻辑到 UI 文件 |

- 公共入口规则：每个后端 crate 只有 `lib.rs`/注明 facade 模块对外；App 不依赖私有模块；跨后端调用
  用公开类型；事件/后台线程经注入端口（waker/mpsc）通知 App；入口清单随迁移写入各 crate README/设计稿。

## 5. 留在 `aimio-app` 的只有 UI（不变量与混合文件拆法）

- 保留：cpui 控件/画布绘制适配、`Scene` 原语绘制/图标/位图/矢量光栅适配、交互覆盖层（光标/选区/
  查找高亮/菜单/工具栏/弹层/模态/确认框/通知/toast）、输入/IME/剪贴板/快捷键触发、窗口与滚动容器
  编排、焦点/悬停/展开等瞬态 UI 状态、平台对话框（rfd）、设置/宫格/翻译/侧栏页面布局与动效。
- 禁止留在 app：Markdown/HTML/TeX/Mermaid/SVG 解析；文档/编辑/会话/探测/预取/配置状态机；文件/网络/
  进程/缓存/调度；校验/归一/查找/排序/过滤/导出/大纲/链接解析算法；文档排版几何/折行/列宽/命中；
  第二份业务数据（App 只可持 UI 瞬态字段、服务句柄和待画场景）。
- 混合文件拆法示例：`files/save.rs` → 纯原子写/未保存保存计划进 `aimio-workspace`，确认弹窗留 app；
  `workspace/document.rs` → 加载/解析/缓存/切换状态进 `aimio-workspace`，`render_unsaved`/提示留 app；
  `translate_run.rs` → 线程会话/调度/回填进 `aimio-translate`，toast/视图触发留 app；
  `editor/commands.rs` → 命令语义/选区编辑进 `aimio-editor`，快捷键/输入源绑定留 app；
  `settings_probe.rs` → 协议/线程编排进 `aimio-translate`/`aimio-update`，页面事件映射留 app；
  `single_instance.rs` → IPC/互斥进 `aimio-platform`，MessageBox 适配留 app。

## 6. 排序、门禁与结构守卫（每批一致）

1. **P0 / M0~M4**：`aimio-markdown`（parse+document 收拢、semantic→render→media→typeset→scene/query/
   ports）及媒体纯逻辑；先设计评审定稿再改码；沿现有双路径截图/行为/性能门禁。
2. **P1**：`aimio-workspace`：先迁 1,171 行零 UI 再拆 `document/filter/links/file_ops/save/outline` 纯内核；
   验收：`cargo tree -p aimio-workspace` 无 cpui/aimio-app；工作区/文件/文档切换/保存/链接 Harness
   回归全绿；app 中不再有 fs/扫描/过滤/保存/链接解析/大纲提取实现。
3. **P2**：`aimio-editor`：先源码模型/布局/高亮/命令/查找，再富文本会话/查找/导航/剪贴板；验收：
   Phase-9/10/11 交互与双路径回归全绿；app 只留输入/IME/绘制/面板适配，无第二套文本/查找/导航逻辑。
4. **P3**：`aimio-translate`/`aimio-config`/`aimio-update` 收无头翻译会话/窗口/分组/导出、探测/目录/
   配置校验；验收：翻译流式/取消/回填/导出与设置探测行为回归；app 只留页面/通知/事件转发。
5. **P4**：`aimio-gallery` 数据/预取/缩略任务状态、`aimio-platform` 单实例 IPC（可先模块）；验收：
   宫格缩略/预取缓存行为回归、单实例转发行为回归；app 中无预取/缓存/OS FFI 逻辑。
6. **通用结构守卫（W5 固化）**：
   - 逻辑 crate（`aimio-markdown`/`aimio-workspace`/`aimio-editor`/`aimio-translate`/`aimio-config`/
     `aimio-i18n`/`aimio-update`/`aimio-gallery`/`aimio-platform`）不得依赖 `cpui`/`aimio-app`；
   - `aimio-app` 不得 import 后端私有模块、不得出现解析/几何/IO/领域状态实现（静态规则+评审清单）；
   - 新增功能必须先开/复用后端公开入口，再在 app 接 UI；纯逻辑 PR 留 app 视为未完成；
   - 每批门禁：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
     `cargo test --workspace --locked`、双路径截图/行为/无障碍回归、200KB/1MB 性能不劣化、
     `check-size`、`check-secrets`；同步 `architecture/02-app-modules.md`、根 `AGENTS.md` 仓库地图、
     `standards/01 §2` crate 表、ADR INDEX、roadmap、CHANGELOG、CONTEXT。

## 7. 附：本次扫描口径与旧结论更新

- 扫描对象：`crates/aimio-app/src/` 全部 `.rs`（2026-12-21；目录体量：preview 31,471、richtext 15,354、
  md_base 7,610、workspace 6,338、gallery 5,491、settings 3,845、editor 3,394、ui 3,204、translate 2,389、
  shell 2,254、files 1,035，入口层另约 1.8k；合计约 8.4 万行含测试）。
- 判据：是否出现 `cpui::`/`use cpui`/`Ui<`、是否引用 `App`/`app.`、是否依赖 `crate::preview` 模式渲染，
  再逐个人工核读接口与职责；仅凭「零 cpui」不判为后端（如 `gallery/layout.rs` 纯几何属 UI 动效布局，
  `workspace/sidebar/model.rs` 属纯数据视图模型，按 ADR-0016 归入 `aimio-workspace` 入口）。
- 相对 [research/09](../../research/09-app-backend-layering.md)（2026-12-14，54 文件/12,437 行）的更新：
  app 已扩至约 8.4 万行，Markdown/preview/richtext/md_base 占主体；旧结论「除 510 行外多为编排/视图
  模型留 app」被 ADR-0016 取代——混合文件要拆接缝，纯逻辑全部下沉后端并暴露入口。
