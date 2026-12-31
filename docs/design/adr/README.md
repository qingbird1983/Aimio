# adr —— 架构决策记录（ADR）（账本类，只增）

## 是什么

ADR 记录**一次重大决策**的背景、决定、理由与后果——回答"为什么这么做"。它不是设计文档（设计在
`docs/architecture/` 与 `docs/design/`），只装决策本身。ADR 是**账本类文档**：只增不减、不计篇数上限
（standards/04 §2.2），靠本页 INDEX 索引与立项门槛管理。

## 规则

1. **命名**：`ADR-NNNN-短主题.md`，四位编号从 `0001` 递增（`ADR-0000-template.md` 是模板，初始化后删除）。
2. **只增不改**：定稿后的 ADR 不修改正文；推翻旧决策 = 写新 ADR，并在两篇头部注明"取代 / 被取代"关系；
   被取代篇顶部加 `> **已被 ADR-NNNN 取代（YYYY-MM-DD）**` 横幅（属元数据更新，不属改正文）。
3. **一篇一个决策**：单篇 ≤ 100 行；装不下说明决策该拆。
4. **登记**：新增 ADR 必须同步本页 INDEX 表 + CHANGELOG。
5. **状态字段**：`提议 → 生效`；被取代时改状态为 `已被 ADR-NNNN 取代`（只改状态行与横幅）。

## 立项门槛（治 ADR 通胀——满足任一才写，否则记设计稿"取舍"节）

1. **难逆转**：反悔的成本高（对外格式/协议、数据迁移、对外承诺）。
2. **跨阶段影响**：影响后续多个阶段或多模块的架构方向。
3. **资源·安全相关**：涉及依赖引入、钱、数据安全、信任边界。
4. **否决了备选**：存在像样的备选方案且他人可能质疑取舍。

> "拿不准就写"已废除——那是 v1 的通胀根源。可逆的小决策写进设计稿的"取舍"节或 Q 任务单即可。
> 判断技巧：想象三个月后有人问"为什么这么做"——答案一句话能说清且不改架构的，不写 ADR。

## INDEX（强制维护；新增 ADR 必须在本表登记一行）

| 编号 | 日期 | 标题 | 状态 | 一行结论 |
|---|---|---|---|---|
| [ADR-0001](ADR-0001-cpui-replatform.md) | 2026-12-12 | UI 栈换 cpui——GPUI→cpui 映射与降级决策 | 生效 | 逻辑层原样迁入;UI 层 cpui 重写(thread+mpsc+Waker,禁 tokio);毛玻璃/缩略快照/富编辑器/公式图表列为已知降级 |
| [ADR-0002](ADR-0002-offscreen-via-cpui-test.md) | 2026-12-12 | 离屏渲染能力采用 cpui-test Harness | 部分被 ADR-0009 取代 | cpui-test 官方无窗口渲染(自检工具 shot + 宫格真快照管线);宫格快照部分被 ADR-0009 取代,shot 用途保留 |
| [ADR-0003](ADR-0003-markdown-rendering-upgrade.md) | 2026-12-15 | Markdown 渲染升级路线:保留 markdown-rs、环节拆分与新依赖 | 已被 ADR-0004 取代 | 保留 markdown-rs AST + preview 分发器/环节拆分;tree-sitter 8 语言、katex-rs 自绘、pele-rs+resvg、远程图片经 aimio-update;体验增强五项纳入 Phase-3 |
| [ADR-0004](ADR-0004-self-built-markdown-upgrade.md) | 2026-12-15 | Markdown 能力升级改走自研/适配路线(取代 ADR-0003) | 生效 | 保留 markdown-rs + 环节拆分;自研词法高亮(plinth-syntax 适配)、TeX 子集、Mermaid/SVG 子集 + cpui canvas;仅引 gif/roxmltree + KaTeX OFL 字体;排版对齐 ArcMD/Quiet.md |
| [ADR-0005](ADR-0005-i18n-via-cpui-fluent.md) | 2026-12-15 | i18n 迁到 cpui 官方 Fluent | 被 ADR-0008 取代 | 启用 cpui i18n feature;`.ftl` + `t!` + `ui.set_language`;源语言 zh-CN;逻辑层不产出界面文案;`aimio-i18n` 收缩后删除 |
| [ADR-0006](ADR-0006-theme-via-cpui-appearance.md) | 2026-12-15 | 主题与外观走 cpui 官方 themes/Appearance | 生效 | 亮/暗两套 + `Appearance`(默认 System);设置页三档;`with_*` 入口;阅读明暗取 `ui.theme().is_dark()`;文本缩放接入阅读排版 |
| [ADR-0007](ADR-0007-cpui-dependency-for-remote.md) | 2026-12-15 | cpui 依赖的远端获取方式 | 生效 | 推送前 vendor 固定快照到 `third_party/cpui`(相对 path,保留 Apache-2.0);长期上游发版后切 crates.io;否决绝对 path/固定本机路径 |
| [ADR-0008](ADR-0008-i18n-crate-aligned-with-winc-plinth.md) | 2026-12-16 | 界面文案用自建 `aimio-i18n`（Fluent catalog，对齐 Winc/plinth 格式） | 生效 | 独立 i18n crate;`locales/<tag>/<区域>.ftl`;`t!` 无参返回 `&'static str`;`Locale`/`LocaleChoice`(auto);cpui 框架文案经 `Options::locale`/`ui.set_locale` 桥接;取代 ADR-0005 |
| [ADR-0009](ADR-0009-gallery-vector-thumbnails.md) | 2026-12-16 | 宫格卡片缩略采用同管线矢量微缩（否决位图快照） | 生效 | 复用正文渲染管线以缩放后的 Typography 在卡片内实时矢量重绘页首一屏；无位图/无截图缓存；排版跟随当前阅读偏好与主题；移除旧文本缩略；部分取代 ADR-0002 |
| [ADR-0010](ADR-0010-sidebar-sections-and-custom-tree.md) | 2026-12-17 | 侧栏改为分组容器，自研树行替代 cpui tree | 生效（决策 3 部分被 ADR-0018 修订） | 分组↔右栏/顶栏入口强绑定（`active_section` + `ActiveSurface` + 设置返回保留表面）；`ui.list` 虚拟列表 + `canvas` 自绘行承载分组头/资料库条目/文件树；权限门禁与资料库只读延后至知识库阶段 |
| [ADR-0011](ADR-0011-self-built-source-editor.md) | 2026-12-18 | 源码页编辑器改为 aimio-app 内自研控件 | 生效 | 基于 cpui 公开 `canvas`/`Painter`/IME API 自研轻量 Markdown 源码编辑器替换 `textarea`（行号+语法着色+页边滚动条+Tab 缩进+自研撤销）；不改 cpui、不新依赖、文本真源仍 `App.editor`；W0 原型先验证 API 缺口 |
| [ADR-0012](ADR-0012-file-dialogs-via-rfd.md) | 2026-12-18 | 系统文件对话框改由应用层 `rfd` 提供 | 生效 | `aimio-app` Windows 目标引 `rfd 0.15.4`（default-features=false）；`shell/dialogs.rs` 线程+mpsc+Waker，mock 测试缝走 `Offscreen`；删除 cpui `IFileDialog` 快照补丁（对齐 Winc/plinth） |
| [ADR-0013](ADR-0013-rich-document-model-wysiwyg.md) | 2026-12-18 | 所见即所得编辑器采用富文档模型 + Markdown 往返编解码与锁/编辑两态 | 部分被 ADR-0014 取代 | 新增零 UI `aimio-richtext`（块树+runs+源区间补丁，未改顶层块原字节保留，`App.editor` 留作文件投影）；`aimio-app` 新 `richtext/` 排版编辑层；默认锁住阅读可翻译、解锁编辑禁翻译；顶栏布局分段改锁按钮、源码/分栏移更多菜单（Phase-9 源码编辑器保留）；否决 reveal/pulldown/纯源逐步法；两套排版层部分被 ADR-0014 取代 |
| [ADR-0014](ADR-0014-unified-markdown-base.md) | 2026-12-20 | Markdown 解析/渲染/排版统一为单一基座 | 部分被 ADR-0015/0017 取代 | 解析（aimio-md）→统一文档模型（aimio-richtext）→唯一排版内核（`md_base/`：整页方框流 LaidBlock/缓存/局部重排/几何查询/绘制）；阅读/翻译回填/编辑/缩略图都是覆盖层；整页全块编辑态、块高变化下方下移；标记显隐为显示参数（默认隐藏+全局显示开关，reveal 后置）；W0~W5 影子对比分批迁移后删第二套排版；部分取代 ADR-0013；**基座留在 aimio-app/不新增 crate/cpui 只在 app 的表述由 ADR-0015 取代；编辑页显示层统一基座/删除编辑专用排版层由 ADR-0017 修订** |
| [ADR-0015](ADR-0015-independent-markdown-core.md) | 2026-12-21 | Markdown 后端总分组 `aimio-markdown` 与分层分类契约 | 生效 | 新增零 UI 逻辑 crate `aimio-markdown`（总后端）：内部 `parse`（原 aimio-md）/`document`（原 aimio-richtext）/`semantic`→`render`→`typeset`→`scene`/query/ports；UI 只消费绘制指令/命中/无障碍角色与查询，文本测量/媒体解码/绘制走端口；语法先归一为有限语义节点+正交属性分组（图片分本地/远程/data/位图/SVG/GIF/链接/徽标链/表格单元/占位状态等），按分组在唯一层补齐并补等价测试；app 其它可独立后端按 03 清单分 P1 工作区/P2 编辑器等下沉；取代 ADR-0014 的旧模块落位与禁新增 crate 表述 |
| [ADR-0016](ADR-0016-ui-only-app-backend-core.md) | 2026-12-21 | UI 层零纯逻辑——所有与 UI 无关的能力归后端分组并暴露入口 | 生效 | `aimio-app` 只留 UI/适配/瞬态界面状态/编排，禁止解析、领域模型/状态机、算法、文件/网络/缓存/调度、校验/归一、文档排版几何/命中、第二份业务数据；纯逻辑全部归后端域分组（`aimio-markdown`、`aimio-workspace`、`aimio-editor`、扩展 `aimio-translate`/`aimio-config`/`aimio-update`、`aimio-gallery`/`aimio-platform` 可先模块），每域暴露唯一公开 facade/入口，调用方向 app→后端、后端零 cpui/零 app；混合文件先拆接缝，先开后端入口再接 UI；入口表/结构守卫/分批迁移见 03 清单 |
| [ADR-0017](ADR-0017-editor-display-uses-base.md) | 2026-12-21 | 编辑页显示层统一走基座渲染（否决编辑专用排版层） | 生效 | 删除核心 `aimio-markdown::edit/` 与 app `richtext/` 全部自造排版/绘制/场景/几何；编辑页与阅读页共用 `typeset`/`scene`/`md_base::paint_ops`/`paint_media`（图片/网络图/徽标不再隐藏成源码）；仅公式/Mermaid 保留源码+渲染同显；第一轮基础文本类编辑 + 公式图表源码框，属性块只读后期重设计；可编辑判定/导航归核心 `query::caret`；部分修订 ADR-0014 的编辑落位 |
| [ADR-0018](ADR-0018-gated-sidebar-sync-and-library-roots.md) | 2026-12-22 | 右栏→侧栏联动按资料库分组展开状态分档，定位走显式菜单，资料库根视图取代概览占位 | 生效 | `sync_to`/打开文档联动以 `library_expanded` 为前置（收起不联动、展开保持现状）；宫格/列表/顶栏菜单新增「在侧栏中显示」（`RevealInSidebar`：开面板+展开分组+祖先链+选中+滚动，不收起其他项、右栏不跳转）；`LibraryOverview`→`LibraryRoots` 根视图=工作区文件夹卡片宫格/列表（装配归 `aimio-gallery`），占位页删除；修订 ADR-0010 决策 3 |
| [ADR-0019](ADR-0019-backend-core-portability.md) | 2026-12-23 | 纯后端内核全量下沉与 UI 可替换契约 | 提议 | `aimio-markdown` 新增 `media`（math/diagram/image）并吸收脚注索引/阅读几何/缓存策略；自有 `VectorAsset`/类型化场景资产取代 `MediaHandle(Any)`；端口收至 `TextEngine`/`RasterCodec`/`Localizer`/`PaintBackend`；app 只留 UI 适配/覆盖层；headless 管线 + 守卫证明可换 UI 栈；不改用户可见行为 |
| [ADR-0020](ADR-0020-self-built-first-minimal-deps.md) | 2026-12-23 | 现状依赖保留与 plinth Apache-2.0 快照适配代码保留（全量下沉 + CLI 化） | 提议 | **现状依赖与旧 Apache-2.0 快照适配代码保留**（高亮/公式/Mermaid 在现有适配文件上继续完善；不重写、不换 `pulldown-cmark`、不去 `gif`/`roxmltree`/`fluent`/`sha2`/`trash` 等依赖）；当前 GPL-3.0 上游只学思路、禁止复制/翻译；**可下沉纯逻辑必须全量下沉且核心不挑 UI 栈、核心操作 CLI 化/机器可读**，为后续 Agent 接入铺垫（设计 02） |
| [ADR-0021](ADR-0021-resvg-svg-rendering.md) | 2026-12-23 | SVG 图片改用 resvg 完整解码并光栅化（修订 ADR-0004 决策 5/6 与 ADR-0020 不引 resvg 条款） | 生效 | 旧自研 SVG 子集无法承载真实徽章/贡献墙/图表的渐变、内嵌位图、裁剪蒙版、滤镜与文本布局；改用 `resvg 0.49` 后台光栅为 RGBA 位图交 cpui 官方 `ui.image` 显示，删除自研子集与 `roxmltree` 直接依赖；图片一律扁平无阴影/无底色；`licenses/resvg/` + 依赖表登记 |
| [ADR-0022](ADR-0022-ui-component-ladder-and-focus-ring.md) | 2026-12-24 | UI 组件选型阶梯、全局发丝焦点环与状态归一化 | 生效 | 选型唯一顺序：原生→原生微调评估→自定义（原生原子件组合）→自研，自研也守统一属性/动作/状态；全局焦点环统一 1px accent 蓝色发丝线（原生/自定义/自研；自定义缺失要补；禁止 3px 粗环与页面手写 ring）；cpui 快照最小补丁 `Theme::focus_ring_width`（默认 3/应用 1、ring=accent；登记上游候选）；细则见 `docs/design/ui/component-standards.md` |
| [ADR-0023](ADR-0023-single-live-document-preview-baseline.md) | 2026-12-26 | 单一活文档模型与预览页唯一几何基准（页面只叠加层） | 生效 | 预览/编辑/译文/分栏/缩略图共用唯一活文档 `RichDoc` 与唯一 `LayoutCache`/`LaidDoc`；编辑事务只改内存模型标 dirty、保存才导出写盘，禁止重导入/克隆/重解析渲染；预览页是唯一几何基准，编辑=预览+编辑覆盖层、译文=预览+同结构文本层、分栏=预览+锚点同步层；缺陷先在基座修根因，禁止页面私有排版/估算/滚动补丁 |
| [ADR-0024](ADR-0024-rename-aimio-and-release-channel.md) | 2026-12-27 | 正名 Aimio 与发布通道 | 生效 | 应用名 / 产物 `aimio.exe` / 配置目录 `%APPDATA%\Aimio` / `AIMIO_*` / 安装器 `installer/aimio.iss` 统一为 Aimio；关于页接通应用内更新；CI 改 Windows 全门禁 + tag 触发 release 工作流发布 v0.1.0 测试版 |
| [ADR-0025](ADR-0025-multi-format-viewing-content-categories.md) | 2026-12-28 | 多格式查看按类别建模与只读查看器分派 | 生效 | `ContentFormat` 按类别（md/txt/code/image，文档类/代码类/图片类）建模、默认显示只勾 `.md`；非 Markdown 一律只读查看器（复用 editor/media 后端、零新依赖零新 crate）；图片卡缩略图 + 文本占位卡；PDF 顺延下一轮独立评估 |
| [ADR-0026](ADR-0026-source-text-single-truth.md) | 2026-12-31 | 源码文本单一真源、统一编辑坐标与共享显示状态（Phase-29） | 生效 | Markdown 源码 `TextDoc` 为唯一可变真源，`RichDoc`/`SourceMap` 为派生解析视图；源字节唯一规范坐标与选区；`aimio-editor` 唯一文本编辑内核；`editing` 不再是几何输入，`SourceDisplay`（单开源码块 `Option<BlockId>` + 标记固定显隐）决定共享几何；所见即所得手势总表（单击可编辑/不可编辑、双击展开源码块单开、源码块外单击收叠、Ctrl+单击链接、公式/Mermaid 浮层统一并入、行号同源码页、设置页 `editor_expand_kinds`）；部分修订 ADR-0023 决策 1/5 与 ADR-0013/0017 |
