# 24-所见即所得编辑器参考调研（Winc / plinth / ArcMD）

- 状态：定稿
- 日期：2026-12-18
- 关联：[Phase-9 合同](../plans/phase-9-source-editor.md) · [ADR-0011](../adr/ADR-0011-self-built-source-editor.md) ·
  [02-app-modules](../../architecture/02-app-modules.md) · [research/12](12-ArcMD与cpui渲染适配评估.md) · [roadmap](../roadmap/00-roadmap.md) §3.3
- 何时读：设计/实现所见即所得（WYSIWYG）编辑之前；查 Winc / plinth / ArcMD 的编辑模型、源映射、排版缓存与编辑规则先例时

## 背景与问题

roadmap §3.3 把「富编辑器（所见即所得 WYSIWYG，非源码模式）」顺延；Phase-9 只落地了自研源码编辑器
（`App.editor: String` 真源、纯逻辑模型 + 软折行排版 + `preview::highlight` 着色 + 自绘视图）。本轮
所有者倾向启动 WYSIWYG 规划，要求参考 Winc、plinth、ArcMD 的实现。需要回答：

1. 三家用的是哪种「所见即所得」形态，用户看到的标记如何隐藏/显现，复杂块如何编辑？
2. 源真源、解析、源映射、编辑规则、撤销、排版缓存与虚拟化如何分层？
3. 哪些是框架无关可借鉴的设计，哪些与各自渲染引擎强耦合？对本仓（cpui immediate-mode + 已有预览渲染器 +
  Phase-9 源码编辑器）意味着多大的工程面？

## 方法与来源

- 只读源码调研（2026-12-18，三个 explore 子代理并行细读 + 主代理复核关键入口）：
  - **plinth**（Apache-2.0，Rust，自研 CPU 渲染；路径见 `local/paths.md`）：`plinth-markdown` /
    `plinth-richtext` / `plinth-typeset` / `plinth-app` 的 preview live 链路。
  - **Winc**（GPL-3.0-or-later，Rust，`cpui-render` 渲染；**只读思路，禁止复制代码**）：
    `winc-preview` / `winc-typeset` / `winc-app` 的 markdown live 链路。
  - **ArcMD**（MIT，Go + MyGo，v0.9.4）：`internal/document` / `internal/editor` / `internal/textlayout` /
    `docs/architecture.md`。
- 事实范围：阅读了各仓关键类型/函数与注释、体量统计为脚本近似值；未运行三家的构建或测试。

## 事实与数据

### 1. 三种形态对照

| 项 | plinth | Winc | ArcMD |
|---|---|---|---|
| 可见形态 | 整页预览升格为 WYSIWYG；默认 Typora 式「光标接触即显现源标记（reveal）」；另有可选「纯净写作」隐藏全部标记 + 弹层编辑（`seamless`） | 与 plinth 同源思路：整页预览可写时启用 live；reveal；纯净模式未见 | 结构化富文档（块树 + 样式 runs，类 Notion）；语法标记不在模型里，只有公式/代码/Mermaid/HTML 块编辑时切源码；另有独立 Markdown 源码模式 + 分栏同步 |
| 与源码/分栏关系 | `PreviewMode::{Source,Split,Preview}`；`markdown_live()` = 预览区 == 编辑区且文档可写。Split 左源码右只读预览 | `markdown_live()` = 预览区 == 编辑区且可写；Split 右栏只读 | 普通 `.md` 默认富文档编辑；源码模式（`app/source.go`）单独切换，可切回富文档单步撤销 |
| 真源 | 纯 `.md` 文本（rope）；解析结果可过期，编辑规则现场读原文 | 纯 `.md` 文本（rope）；`Document` + `Transaction` | 内存 `Document` 为编辑真源；磁盘 `.md` 持久；`ImportSource` + 语义哈希分块保留未改块原字节 |
| 非正文块 | 代码/公式/Mermaid/HTML 点入切源码框，下方保留渲染预览；表格始终排版，仅当前单元格展开标记；frontmatter 走属性面板（字段级补丁） | 同类：raw 块原文 + 预览（`Raw`/`RawKind`）；表格只当前单元格显原文 | 公式聚焦展「预览 + TeX 源码栏」；代码块保留源码；Mermaid/HTML 块有专门编辑形态 |
| 源码偏移 | `SourceMap(Vec<Anchor>)`：显示文本字节 ↔ 源码字节，支持省略标记/生成文字/转义退化；`reveal` 按当前原文现场重解析光标块 | 同族：`SourceMap(Anchor)` + 排版项 `Span{source,jumps,advances}`；`Drift` 补偿解析滞后 | 模型不存源码偏移；`MarkdownSourceMap` 重新解析对齐，仅服务源码模式双栏定位 |
| 编辑规则 | `plinth-markdown::{enter,format,cells,blocks,paragraph}` 等纯函数产出 `EditPlan`/`Transaction`；不依赖解析结果 | 纯函数只看光标行及上下若干行（`enter.rs` 807 行、`cells.rs`、`format.rs`、`paragraph.rs`、`live.rs` 1429 行） | `Engine.Edit` 原子事务 + 单叶文本历史/整文档快照双轨；`structure.rs` 结构边界不跨并 |
| 排版/缓存 | `plinth-typeset` 产出 `LaidBlock`/`Item`；`Laid` 按块内容哈希缓存 + 单块补丁；`Memo` 行/单元格缓存；`SHED_BLOCKS=512` 保留 `Near` 区；分帧 `LAYOUT_BUDGET=4ms` | `winc-typeset` 产出 `LaidBlock{height,items,text,anchors}`；`Memo`/`reuse` 按内容哈希；`Near` + `shed` + 分帧；`Span` 逐字宽支撑 `point_of`/`hit_in` | `textlayout` 统一 UTF-16 几何（caret/hit/selection）；块 ID 缓存；单块重排 + `shiftFollowing`；Fenwick 后缀 Y 平移；`spatialIndex`；大文档才近似虚拟化（阈值 800 leaf / 120k 字符） |
| IME/CJK | `Preedit` 不写文档不入撤销；`reveal` 以无源位样式排入；表格/代码叠加绘制；`cjk.rs` 中西文间距/标点挤压/保护范围；`emphasis.rs` 处理中文标点旁强调 | 同族；`emphasis.rs` 在不改字节偏移下屏蔽代码/公式内定界符；`cjk_emphasis_keeps_original_text_and_byte_offsets` | IME 预编辑改临时模型，提交是一次事务；UTF-16 贯穿 input/几何/查找 |
| 撤销 | `Transaction{changes,before,after,kind}`；Typing 1000ms 合并；输入规则拆 raw+transform 两步撤销；栈上限 64MB | 同族 `winc-core`：Transaction + History（64MB、分组、恢复精确选区/多光标） | `Engine.Edit` 原子提交、嵌套一撤销；历史有界淘汰 |

### 2. 体量事实（不含测试，近似行数）

| 模块 | plinth | Winc | ArcMD |
|---|---|---|---|
| 解析/文本变换 | `plinth-markdown` 26.8k | `winc-preview/src/markdown` 12.5k | `internal/editor` 核心约 44.2k（含视图/表格/往返/虚拟化） |
| 编辑内核 | `plinth-richtext` 18.3k | 规则在 `winc-preview` + app 前端 14.6k + view 3.3k | `internal/document` 约 8.1k + editor 内 |
| 排版 | `plinth-typeset` 19.0k | `winc-typeset` 9.8k | `internal/textlayout` 0.54k + editor 内几何 |
| 其他 | 应用前端约 26.7k | — | 测试规模与实现相当 |

- plinth 纯内核（markdown+richtext）约 4.5 万行，含排版/渲染约 8.3 万行；完整能力（含数学、Mermaid、
  属性面板、拖块、表格增强、富文本粘贴）体量远大于单一新功能。
- plinth 的 `plinth-richtext` 依赖 `plinth-render` / `plinth-typeset` 类型；Winc 的 `Cx` 直接持有
  `cpui_render::Frame`（与 cpui 同 shaping 栈但类型是自己的）；ArcMD 强耦合 MyGo 绘制层。
  **三家排版/绘制层都不能直接搬进本仓**。

### 3. 经验与坑（注释/文档/测试体现）

- 输入快于解析：reveal、回车、退格、格式化只读当前行/当前块原文即可正确；不等待异步解析。
- 中间态语法保护：单个 `-`/`=`/未闭合围栏/`$$`/`***` 不应让整块塌陷（plinth M-7.3/transient/guard）；
  删围栏/围栏最后换行会吞后文，需专门规则（Winc `live_fenced_*`）。
- 选区与隐藏标记：完整选中元素要扩到覆盖隐藏定界符，删空壳链接要扩整段，替换跨行需配平强调。
- 解析滞后与光标：用 `Drift`/`ChangeMap` 把旧解析坐标换算到当前文本；拖选期间冻结显隐，避免闪烁移位。
- 大文档策略：按块哈希复用 + 单块增量重排 + `Near`/shed + 分帧预算 + 简化虚拟化；不是逐行虚拟滚动。
- 状态爆炸：plinth 把 `LiveState` 收成 `editing/nav/transient` 三组，`EditTransient` 用互斥枚举统一
  「可收回空段/表格编辑/虚拟文末空行」。

### 4. 本仓现状接口

- 文本真源 `App.editor: String`；Phase-9 自研源码编辑器已有纯逻辑模型（行索引/选区/撤销/缩进）、
  软折行排版、逐行着色、自绘视图与 IME/鼠标/查找/选区命令接线。
- `aimio-md` 基于 `markdown`（markdown-rs）输出 AST 节点 + 原文字节范围；预览已覆盖标题/段落/
  引用/callout/列表/任务/代码/表格/公式/Mermaid/HTML 子集/图片/脚注/frontmatter。
- 预览（`preview/md_view.rs`）是 **immediate-mode 边遍历边声明**，`BlockWindow` 按块裂估算/回填高度；
  `preview/inline_text` 已有自研行内折行/几何/命中/选区，但类型不暴露给跨帧状态、run 未携带源码偏移；
  `02-app-modules` 已登记「排版中间层（`LaidBlock`/`Item`）缺失」为风险。
- 布局三态：`Layout::{Source,Split,Preview}`；`DefaultLayout` 存配置（`source/split/preview`）；
  `Preview` 承载译文视图（`translation_on`）与只读阅读；源码编辑器在 `Source` 与 `Split` 左栏。

## 结论

1. **plinth 与 Winc 是同一产品形态**：源码真源 + 隐藏语法标记的实时排版单画布（光标 reveal），
   非正文块编辑时切源码并保留预览，表格当前单元格显标记；整页预览可写时即为编辑态。二者验证了
   「局部纯函数编辑规则 + SourceMap 双向映射 + 按块哈希缓存的排版结果」是可持续的架构。
2. **ArcMD 是另一种形态**：结构化富文档树 + Markdown 编解码/无损往返；能力接近 Notion，但需要
   一套独立文档模型与大量结构编辑逻辑，且其源码模式靠重新解析对齐做同步。
3. **共同点**：复杂块不强行富文本化（切源码/弹层）；编辑规则与解析/排版解耦；排版结果必须可查询
   几何与源码位置；大文档靠块级缓存/增量重排/分帧预算，不是每帧全量排版。
4. **本仓缺口**：预览是即时声明式绘制、缺可跨帧查询的排版结果与源码映射；源码编辑器是等宽行模型，
   不能直接复用为 WYSIWYG 排版层。无论选哪种形态，「排版结果 + 源码映射」层都是一期核心成本。
5. **许可边界**：plinth（Apache-2.0）可参考/复制并保留声明，但其代码依赖自家渲染类型；Winc 仅思路；
   ArcMD（MIT）只参考规格与思路（Go 代码不复制）。

## 补充（2026-12-18）：quiet-md（Rust + GPUI，MIT）

所有者补充参考 `F:\Warehouse\Github\quiet-md`（路径见 `local/paths.md`）。只读核对 `docs/ARCHITECTURE.md`、
`crates/core/Cargo.toml`、`crates/core/src/{model.rs,markdown.rs,editor/core.rs,editor/fuzz_tests.rs}` 与
`src/editor/` 文件规模；未运行构建/测试。按本地纪律「学风格不搬代码」，以下只记架构与思路。

- **与 ArcMD 同属真·富编辑**：内存文档是块树（`Document` → `Vec<Block>` → `RichText`），编辑时没有
  语法标记概念；README 描述输入 `#`/`-`/`[]`/`>` 即时格式化、`/` 菜单、表格合并单元格等。原生富格式
  为 DocxXML（`docxml.rs`，load→edit→save 无损）；Markdown 文件另走 `markdown.rs::parse_file` /
  `write_file_with(original)`，以 `Options::original` + `preserve(pieces)` 把未改块原样写回——与本轮
  Phase-10「顶层块原字节保留 + 编辑块重序列化」路线一致，可作为 Markdown 保真测试语料的先例。
- **GPUI 只在上层，文档引擎零 GPUI**：`crates/core`（`fdl_core`，约 3.6 万行含约 2 万行白板；去掉白板
  约 1.6 万行）独立编译测试，含 `model.rs`、`docxml.rs`、`editor/core.rs`（约 7~8k 行）、
  `editor/table_ops.rs`、`editor/fuzz_tests.rs`、`markdown.rs`、`paste.rs`。GPUI 仅在根 crate 的
  `src/editor/`（view 195KB / render 154KB / text 等）做绘制与事件。**可借鉴的是核心模型/编辑引擎/
  测试方法；GPUI 视图与渲染代码不可搬到 cpui**。
- **模型要点**：`Block { id: BlockId, kind, text: RichText, children, ... }`，`RichText { text: String,
  runs: Vec<Run> }` + `Marks` 位标志（bold/italic/underline/strike/code/link/color/…）；行内对象（公式/
  图片/脚注/…）在文本里占一个 U+FFFC 字符，元数据挂在 runs/Marks 上，选区与光标不穿过对象内部；
  `BlockKind::nests()`/`is_container()` 决定子块关系（列表项为块 + 子块，非独立 List 容器）。
- **编辑与测试**：编辑引擎 `Core` 提供 `checkpoint(kind)`（连续打字 700ms 合并、`begin_group/end_group`）
  → 结构操作 → 通知视图；撤销用**整文档快照** `Arc<Snapshot>`（500 步 / 约 256 MB 预算、至少 20 步）。
  `fuzz_tests.rs` 随机编辑后检查不变量（BlockId 唯一、runs 界内不重叠、代码块无样式、选区两端同作用域、
  保存重载一致、撤销再重做完备还原等）；`markdown.rs` 大量 `preserved()` 测试覆盖未改块保真。
- **虚拟化**：GPUI `List` 以块哈希为行键，前缀/后缀不变时 `splice`，只重测变化行；按文本长度哈希在
  同长度样式修改时可能暂时陈旧（引为键设计注意）。此层依赖 GPUI，不能照搬，只能借鉴「按块键复用 +
  只重排可见/变化块」。

对本轮的影响：quiet-md 从 Rust 侧验证了富文档模型 + 零 UI 核心引擎 + Markdown 原字节保留的可行性；
Phase-10 设计稿 §4.1 已对齐其扁平 `RichText`/`Runs`/`Marks` + U+FFFC 原子对象做法，§4.3 记录快照撤销
备选，§9 纳入随机编辑不变量 fuzz；其 GPUI 渲染/输入层仍由我们基于 cpui 自研。

## 对本项目的影响

- 待所有者 grilling 决策：产品形态（reveal 实时排版 / 富文档模型 / 轻量折中）、编辑入口（预览升格 /
  新增第四布局 / 源码页切换）、首期块范围与复杂块策略、真源与解析路线（保留 `App.editor` + `aimio-md`
  自研编辑层，或引入 plinth-markdown）、与既有能力（查找替换/选区命令/选区翻译/只读冻结）的对齐范围。
- 技术侧无论选型，都需要新增「编辑排版层」：可复用几何与源码偏移的 run/块布局、块级缓存与增量
  重排、reveal 源显隐规则、纯函数编辑规则与撤销接入；W0 原型需先验证 cpui 自绘 + 现有预览样式下
  光标/选区/命中/滚动锚定是否可行，再进入实现批次。

## 更新记录

- 2026-12-18：初稿（三仓只读调研 + 本仓现状对照；决策待 grilling）
- 2026-12-18：所有者 grilling 两轮确认走 ArcMD 式富文档模型（ADR-0013）+ 锁/阅读编辑两态；Phase-10 合同与设计稿落盘
- 2026-12-18：补充 quiet-md（Rust + GPUI，MIT）调研：核心 `fdl_core` 零 GPUI 的富文档模型/编辑引擎/
  Markdown 原字节保留写法与 Phase-10 一致，设计稿 §4.1 已对齐其扁平 `RichText`+runs+Marks+U+FFFC 对象做法
