# Phase-12 补充调研/设计：app 内可独立后端清单与分组归属

- 状态：评审中（2026-12-21 静态依赖扫描 + 逐文件职责归类；仅文档，未改代码）
- 日期：2026-12-21
- 关联：[ADR-0015](../adr/ADR-0015-independent-markdown-core.md) · [后端分层设计](01-md-backend-layering.md) ·
  [语法覆盖矩阵](02-syntax-coverage-matrix.md) · [research/09 旧版后端职责排查](../research/09-app-backend-layering.md) ·
  [architecture/02-app-modules](../../../architecture/02-app-modules.md) · [roadmap](../../roadmap/00-roadmap.md)
- 何时读：规划 crate/模块拆分、把 app 内逻辑下沉为独立后端、移动文件或新增后端分组前。
- 说明：行数取自 2026-12-21 `crates/aimio-app/src/`（含测试、四舍五入）；「零 cpui/App」是静态扫描事实，不等于
  自动可抽（有些仍是纯视图模型/动画或依赖旧 `preview`），下表逐项标注真实归属。

## 1. 结论：以 `aimio-markdown` 为总分组，先收 Markdown 家族，再收少量高价值域

- **`aimio-markdown` 是 Markdown 总后端/总分组（单 crate）**：内部按类组织，原 `aimio-md` 只是其中的
  `parse` 类（AST/原文偏移/大纲），原 `aimio-richtext` 归入 `document` 类（`RichDoc` 模型、Markdown
  往返、事务/撤销、搜索/元信息）；同 crate 内再按 `semantic`（L1）→ `render`（L2）→ `typeset`/`media`
  （L3）→ `scene`/`query`（L4）→ `ports` 分层。不再设多个平行 md 后端 crate；迁移期旧 crate 名只作
  重导出 shim，完成后删除（见 [01 分层设计](01-md-backend-layering.md) §5）。
- **除 Markdown 家族外，app 内与 UI 无直接关联的代码分三档（扫描结果）**：
  1. **今日零 `cpui`/零 `App` 且边界清楚、可立即收拢：约 2,361 行**——工作区扫描/树模型/面包屑/文件
     路径（`workspace/mod.rs` 465、`workspace/sidebar/model.rs` 376、`workspace/document_trail.rs` 125、
     `files/file_ops_fs.rs` 205）与源码编辑器核心（`editor/model.rs` 599、`editor/layout.rs` 373、
     `editor/highlight.rs` 218）。建议归到两个新后端分组：`aimio-workspace` 与 `aimio-editor`。
  2. **逻辑内核混在 App/UI 文件里，需先拆接缝：约 3,000~4,500 行候选**——设置探测、翻译会话/窗口/
     导出、文档加载/链接/过滤、文件动作/保存、宫格数据/预取、富文本编辑命令/查找等；剥离出纯状态机、
     算法、IO 编排后归入现有 `aimio-translate`/`aimio-config`/`aimio-update` 或 `aimio-workspace`/
     `aimio-editor`，App 只留薄适配与 UI。详见 §3~§5。
  3. **Markdown 家族本身（`preview/` 31,471、`md_base/` 7,610、`richtext/` 15,354 中的排版/渲染/展示
     纯逻辑）不是「其它后端」，而是 `aimio-markdown` 要吸收的主体**：高亮 4,077 行（全零 UI）、HTML
     片段解析/构建 2,171、TeX/公式 5,246、Mermaid 解析/布局 7,460、图片/SVG/GIF 5,161、行内折行/
     主题规格/表格权重等，以及 `md_base` 的排版内核与 `richtext` 里 `display/table_layout/…` 的纯逻辑；
     旧 cpui 绘制、覆盖层与重复排版随 M2/M4 迁移删除，不作为新后端复制。
- **留在 `aimio-app`（不做后端 crate）**：`ui/`（3,204）、`shell/`（2,254）、`gallery/` 的卡片/转场/
  布局/绘制、`settings/` 设置页、`translate/` 视图覆盖层、`richtext/` 工具栏/面板/绘制/覆盖层、
  `editor/view/` 与输入绘制、`workspace/` 的 panes/大纲/侧栏绘制/滚动/reading_base、`app.rs`/`boot.rs`/
  `i18n.rs`/`paint_layer.rs` 编排与适配，以及 `preview/` 旧路径 UI 外壳（W5 删除）。
- **净 crate 数量控制**：当前逻辑 crate 6 个（`aimio-md`/`aimio-richtext`/`aimio-translate`/
  `aimio-config`/`aimio-i18n`/`aimio-update`）；目标建议 `aimio-markdown`（吸收 md+richtext）+
  `aimio-translate` / `aimio-config` / `aimio-i18n` / `aimio-update` + 视收益新增 `aimio-workspace`、
  `aimio-editor`（或合并为 `aimio-editor` 的 source/rich 子模块）= **7~8 个逻辑 crate**；不为每个模块
  造 crate，避免碎片化。

## 2. `aimio-markdown` 总分组内部类（Markdown 家族落位）

| 类 | 现有来源（行数） | 现状/可复用内容 | 目标归属 |
|---|---|---|---|
| `parse` | `crates/aimio-md`（886 行，零 UI，依赖 markdown-rs） | mdast → AST/原文偏移/大纲；`aimio-richtext`/`aimio-translate`/app 消费 | `aimio-markdown::parse`（对外保留公共接口；更新 translate 等引用） |
| `document` | `crates/aimio-richtext`（9,799 行，零 UI） | `RichDoc` 块树/runs/源范围、导入导出/往返保真、事务/撤销、meta/search | `aimio-markdown::document`（编辑真源仍在此；零 UI） |
| `semantic` L1 | `preview/html/{parse,build,align}`（纯解析/对齐；`preview/md_inline|md_extra` 部分）、`md_base` 语义部分、`richtext/display*.rs`（581+67 零 cpui，但引用 preview theme 需换核心类型） | 语法归一/块族/行内节点/HTML align/引用/图片分类/属性轴 | `aimio-markdown::semantic` |
| `render` L2 | `preview/highlight/**`（4,077 行全零 UI）、`preview/typography.rs`（566）、`document_theme.rs`（565）、`diagram_theme.rs`、`fonts.rs`、`md_base` 样式/占位/高亮调用 | 高亮词法/主题调色板/字体角色/代码/表格/占位文案键 | `aimio-markdown::render`（自有颜色/字体角色） |
| `media` L3 输入 | `preview/md_image/svg/**`（2,450 行纯 SVG 子集）、`decode.rs`（557）、`gif.rs`（210）、`cache.rs`/`remote.rs`（382，线程/waker/update 耦合）、`md_image/mod.rs`（部分绘制留 app） | 图片分类/尺寸/圆角/状态/占位策略、SVG/GIF/位图解码与资产缓存端口 | `aimio-markdown::media` + app `MediaProvider` 适配；网络仍 `aimio-update` |
| `typeset` L3 | `preview/math/**`（5,246，TeX 解析/布局为主）、`mermaid/**`（7,460，解析/图布局/路由为主）、`inline_text/wrap.rs`（226，折行）、`table.rs`（546，列宽/表格）、`preview/callout|footnote` 语义/布局、`md_base/**`（7,610 排版内核） | 唯一 `InlineFlow`/`BlockFlow`、公式/图表/表格/代码/列表/callout/图片布局、缓存/窗口化/查询 | `aimio-markdown::typeset`（公式/图表/高亮子模块；旧 `md_base` 拆除） |
| `scene`/`query`/`ports` | `md_base/{types,paint,query,scroll_clip,inline_spans}` 与 app 覆层职责重组 | 自有几何/颜色/绘制指令、命中/选区/光标/锚点、`TextEngine/MediaProvider/Localizer` 端口 | `aimio-markdown::{scene,query,ports}` |
| 重复待退役 | `richtext/{layout*,paint*,table_layout,layout_estimate,boxes,geometry,display*}` 中的排版/绘制、`preview/{md_view,md_window,code,lightbox,...}` 旧渲染外壳 | 与 `md_base`/新核心重复；W4/W5 删除，不复制成新后端 | 删（纯展示元信息迁核心 `semantic`/`query`） |

> 备注：`preview/math`、`mermaid`、`md_image` 中仍有 cpui 绘制/选择/事件片段，按 M2/M4 拆分：纯解析/布局迁
> 核心（`render`/`typeset`/`media`），cpui 绘制迁 app 适配器或随旧路径删除；不要整目录原样搬成独立 crate。

## 3. 其它可独立后端分组清单（app 内，按价值/边界排序）

| 目标分组 | 模块/文件（现有行数） | 可下沉内容 | 当前纠缠 / 要先拆的接缝 | 建议优先级 |
|---|---|---|---|---|
| **`aimio-workspace`**（工作区/文件/文档域） | 已零 UI：`workspace/mod.rs` 465（目录扫描/路径规范/工作区根/扩展过滤）、`workspace/sidebar/model.rs` 376（可见列表扁平化/排序/扫描态）、`workspace/document_trail.rs` 125（面包屑链）、`files/file_ops_fs.rs` 205（命名冲突/路径合法/大小写改名/fs 辅助/缓存迁移）；混合：`workspace/document.rs` 556（加载/切换/缓存/另存/未保存状态 + 渲染提示）、`workspace/filter.rs` 268（显示格式过滤 + App 状态）、`workspace/links.rs` 325（`#slug` 锚点/相对 md 链接解析 + App 导航）、`workspace/outline.rs` 342（标题提取/大纲目标 + 滚动 UI）、`files/file_ops.rs` 593（文件动作纯 fs + 确认/侧栏刷新）、`files/save.rs` 232（原子写 + 未保存确认） | 目录扫描/过滤、路径与文件名校验、命名冲突、缓存目录迁移、文档加载/解析/缓存策略、链接锚点解析、活跃路径/面包屑/树模型、大纲提取、保存写盘事务（可无头） | `workspace/document.rs` 混 `render_unsaved`/翻译提示渲染；`file_ops`/`save` 混确认弹窗与侧栏状态；`links` 混页面跳转；`filter` 读写 `App.visibility` | **P1（高）**：先搬已纯逻辑 1,171 行为 `aimio-workspace` 骨架，再拆混合文件纯内核（预计再 ~1,000~1,500 行） |
| **`aimio-editor`**（编辑器后端域，文档模型仍在 markdown::document） | 源码编辑器已零 UI：`editor/model.rs` 599（文本/选区/编辑事务/撤销栈/历史）、`editor/layout.rs` 373（可视行布局）、`editor/highlight.rs` 218（高亮范围/状态）；混合：`editor/find_replace.rs` 420（匹配算法 + 查找条渲染）、`editor/commands.rs` 274 + `editor_commands.rs` 393（选区/复制/粘贴/命令 + App 回调）；富文本：`richtext/table_layout.rs` 384 等归 markdown 核心、`richtext/{command,find,navigate,clipboard,input_source}`（约 1,500 行混合）中的编辑会话/命令/查找/选区状态机 | 源码编辑器纯模型/行布局/语法高亮状态/编辑命令/查找替换算法；富文本编辑命令、查找替换、导航/选区状态机、剪贴板 Markdown/TSV 变换（去 cpui/App） | editor 命令/查找混 `App` 字段与 cpui 事件；`richtext` 混 overlay/面板/paint，且 W4 会把排版迁核心；`richtext/display.rs`（581）依赖 `preview::document_theme` 类型需先换核心类型 | **P2（中高）**：先收拢零 UI 1,190 行（source 核心）与纯查找/命令函数；rich 编辑内核在 M2/M4 边界稳定后收，避免抢跑重叠 |
| **媒体后端**（`aimio-markdown::media` 或后续独立 `aimio-media`） | `preview/md_image` 5,161：`svg/**` 2,450（XML/CSS/渐变/几何/变换子集，纯）、`decode.rs` 557（base64/data URL/图片解码，1 处 cpui Bitmap 需换自有 RGBA/端口）、`gif.rs` 210（帧解码）、`cache.rs`+`remote.rs`（线程/mpsc/waker/update 调度）、`mod.rs`（协议 + 部分绘制） | SVG 解析/矢量资产、位图/GIF 解码、图片格式分类、尺寸/缓存预算/远程盘点、解码任务与缓存策略 | 当前解码返回 cpui `Bitmap`，绘制/lightbox 混 cpui；`remote.rs` 用 cpui Waker 与 `aimio-update` 下载；需要 `MediaProvider`/自有资产类型/端口 | **P0（随 M1~M3，必须）**：媒体分类/状态/槽位先在 `aimio-markdown::media` 落地；SVG/GIF/解码纯逻辑迁入，cpui 绘制留适配 |
| **`aimio-translate`（扩展现有 crate，不新增）** | app `translate/` 2,389：`translate_run.rs` 488（翻译会话线程/领取/取消/回填编排）、`translate_window.rs` 259（可见行/窗口/续译估算）、`translate_group.rs` 154（行分组/译文拼接）、`translate_export.rs` 217（导出文件编排）；`translate_view.rs`/`translate_base.rs` 为覆盖层 | 无头翻译会话状态机/任务调度/行分组/缓存回填编排/导出写入逻辑 | 现直接读写 `App` 字段、toast/弹窗、cpui waker；需要把会话接口与事件/回调抽到 `aimio-translate`，视图仍由 app 驱动 | **P3（中低）**：W5 前顺带把纯状态机/分组/导出编排迁入现有 crate；不新建 crate |
| **`aimio-config` / `aimio-update` / `aimio-translate`（扩展，不新增）** | `settings/config_store.rs` 21（写配置/重建 provider 薄包装）；`settings/settings_probe.rs` 463（连接测试/服务端模型列表/models.dev 拉取，线程+mpsc+waker）；`settings_*` 页面其余 ~3.3k 为 UI | 配置写回/归一/迁移、连接探测与目录更新编排、模型列表/代理测试协议 | `settings_probe` 直接读写 `App` 配置与 toast；页面绑定大量 cpui 控件；只宜把纯协议/状态机并入既有逻辑 crate，页面留 app | **P4（低）**：按需顺手清理；不做探针专用 crate |
| **`aimio-gallery`（可选，或并入 workspace 后端）** | `gallery/data.rs` 334（卡片模型/目录前文档/扫描装配，混 App）、`gallery/thumb/prefetch.rs` 465（后台预取队列/缓存/唤醒，线程+waker）、`gallery/thumb/state.rs` 399（缩略图状态机/缓存/渲染编排）、`gallery/thumb/scale.rs` 78（缩放策略） | 卡片/目录条目装配数据模型、预取调度与缓存策略、缩略任务状态（渲染仍走 `aimio-markdown` + 媒体端口） | `gallery/data.rs`/`prefetch.rs` 深绑 `App` 字段、扫描缓存、cpui waker；缩略绘制仍需 app 画布/截图；数据与界面状态边界不干净 | **P5（低/可选）**：若单独做需先拆 `App` 状态；先只把纯卡片数据装配/任务队列抽到 workspace 后端或保持 app，避免低收益新 crate |
| **平台壳**（不建议独立 crate） | `single_instance.rs` 437（Win32 互斥/命名管道/单实例转发） | OS 平台服务，非 Markdown/文档逻辑 | 只有 `aimio` 单桌面入口；引入 `aimio-platform` 只增样板、无复用方 | **P5（留 app 平台模块）**：或未来多入口/多平台时再独立 |

### 3.1 留在 app 的 UI 模块（清单与理由）

- `ui/`（3,204：token/通用控件/图标/菜单/动效原语）、`shell/`（2,254：顶栏/菜单/确认框/通知/快捷键 UI；
  `dialogs.rs` 是 rfd 平台适配，按 ADR-0012 留 app）。
- `workspace/` 的 UI 部分：`panes.rs`、`outline.rs`（跳转/滚动部分）、`reading_base/`、`sidebar/{mod,paint,tree}`、
  `scroll_*`、`reading_geometry.rs`、`home/library_overview/status_bar/section`。
- `richtext/` 的覆盖层部分：`paint*.rs`、`chrome*`、`menu*`、`toolbar.rs`、`slash.rs`、`popup.rs`、各
  `*_panel.rs`、overlay 输入/IME/选区事件；排版/显示模型迁核心后此处只做交互。
- `translate/` 的 `translate_view.rs`/`translate_base.rs` 覆盖层；`settings/` 各设置页；`gallery/` 的
  `layout/transition/card/grid/thumb state 渲染`；`editor/view/`；`boot.rs`/`app.rs`/`i18n.rs`/`paint_layer.rs`；
  `preview/` 旧路径与 `md_base/`（M2~M4 迁移后删除）。
- `aimio-app` 最终只保留：cpui 适配器（`TextEngine`/`PaintBackend`/`MediaProvider`/`Localizer` 实现）、
  `Scene` 绘制、覆盖层交互与输入/IME/菜单/滚动、平台壳与编排；不解析 Markdown/HTML、不算块几何、不留
  第二套图片/链接/排版分支。

## 4. 排序建议与验收口径

1. **P0 / M0~M3**：`aimio-markdown`（parse + document + semantic/render/media/typeset/scene/query/ports）
   先收口；媒体纯逻辑同步迁入，旧 `aimio-md`/`aimio-richtext` 改 shim 再删；所有现有双路径截图/行为/
   性能门禁保持全绿。
2. **P1 / M4 前后并行可做**：`aimio-workspace`：先迁移 1,171 行零 UI 逻辑（扫描/树模型/面包屑/fs 辅助）
   并补单测；再拆 `document.rs`/`filter.rs`/`links.rs`/`file_ops.rs`/`save.rs`/`outline.rs` 的纯内核。
   验收：`cargo tree -p aimio-workspace` 无 cpui/aimio-app；app 侧只留 `App` 状态/对话框/刷新适配；
   现有文件/工作区/文档切换/保存/链接跳转 Harness 回归全过。
3. **P2**：`aimio-editor`：先把 `editor/model/layout/highlight` 1,190 行与纯查找/命令下沉；富文本编辑
   命令/查找/导航在 M2/M4 核心稳定后增量下沉，文档模型仍归 `aimio-markdown::document`。验收：源码编辑器
   与编辑页全部 Phase-9/10/11 交互回归通过、零 UI 依赖守卫、无第二套排版/几何。
4. **P3~P5**：翻译会话/导出、探测/配置、宫格无头数据按需并入既有 crate 或延后；平台壳保留 app。
   每下沉一批都要求：依赖守卫 + 现有 Harness/截图/性能门禁全过；不为纯搬迁引入外部依赖或改用户行为。
5. **结构守卫（W5 固化）**：`aimio-markdown`/`aimio-workspace`/`aimio-editor`/`aimio-translate` 等逻辑
   crate 不得依赖 `cpui`/`aimio-app`；`aimio-app` 不得重新实现解析/排版/几何/媒体策略；每批同步
   根 `AGENTS.md` 仓库地图、`architecture/02-app-modules.md`、`standards/01 §2` crate 表、`CONTEXT`。

## 5. 附：本次扫描口径

- 扫描对象：`crates/aimio-app/src/` 全部 `.rs`（2026-12-21；目录体量：preview 31,471、richtext 15,354、
  md_base 7,610、workspace 6,338、gallery 5,491、settings 3,845、editor 3,394、ui 3,204、translate 2,389、
  shell 2,254、files 1,035，入口层另约 1.8k；合计约 8.4 万行含测试）。
- 判据：是否出现 `cpui::`/`use cpui`/`Ui<`、是否引用 `App`/`app.`、是否依赖 `crate::preview` 模式渲染，
  再逐个人工核读接口与职责；仅凭「零 cpui」不判为后端（如 `gallery/layout.rs` 纯几何仍属 UI 动效布局，
  `workspace/sidebar/model.rs` 属纯数据视图模型，按归属可归 workspace 后端）。
- 与 [research/09](../research/09-app-backend-layering.md)（2026-12-14，54 文件/12,437 行）相比：app 已扩至
  8.4 万行，Markdown/preview/richtext/md_base 占主体；结论从「只有 510 行可直接外移」更新为：Markdown
  家族整体独立成 `aimio-markdown` + 工作区/编辑器/媒体等域有 2,361 行立即零 UI 代码与 3,000~4,500 行
  拆分候选。
