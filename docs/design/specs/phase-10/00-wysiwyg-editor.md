# Phase-10 设计稿：所见即所得编辑器（富文档模型 + 锁/编辑两态）

- 状态：实施完成（2026-12-18 设计定稿；2026-12-19 W0~W5 自动化通过，待所有者实机验收）
- 日期：2026-12-18
- 关联：[Phase-10 合同](../../plans/phase-10-wysiwyg-editor.md) ·
  [ADR-0013](../../adr/ADR-0013-rich-document-model-wysiwyg.md) · [research/24](../../research/24-wysiwyg-editor-references.md) ·
  [Phase-9 设计稿](../phase-9/00-source-editor.md) · [ADR-0011](../../adr/ADR-0011-self-built-source-editor.md) ·
  [architecture/02](../../../architecture/02-app-modules.md) · [roadmap](../../roadmap/00-roadmap.md) ·
  [visual-baseline](../../ui/visual-baseline.md) · [layout-standards](../../ui/layout-standards.md)
- 何时读：实现/修改 `crates/aimio-richtext`、`crates/aimio-app/src/richtext/`、锁与翻译门控、顶栏锁按钮、
  更多菜单布局入口、Markdown 往返编解码之前

> 已确认口径（2026-12-18 grilling 两轮 + 追加确认）：富文档模型路线（ArcMD 式，非 reveal）；Markdown
> 文件保真（未编辑块原字节不变）；一把锁分两态——默认锁住阅读页可翻译，点锁解锁进入所见即所得编辑页
> 且不可翻译；顶栏布局分段（源码/分栏/预览）改成一个锁按钮，源码与分栏移入「更多」菜单，Phase-9
> 源码编辑器保留给源码/分栏使用；首期核心正文块 + 代码/表格直接编辑，公式/Mermaid/HTML/frontmatter
> 切源码框并保留预览；不做 reveal、块拖拽、多选块、属性面板、合并单元格、富粘贴；W0 先过往返保真
> 与原型门。

## 1. 背景与现状事实

- 现有布局三态：`Layout::{Source,Split,Preview}`；顶栏 `shell/title_bar.rs::layout_segment` 用
  分段控件（`IconName::Code` / `SplitView` / `Eye`）切换；`DefaultLayout` 配置值 `source/split/preview`
  默认 `split`。`Preview` 承载原文预览、译文视图（`translation_on`，替换/逐段对照）与目录层。
- Phase-9 源码编辑器在 `Source` 与 `Split` 左栏：纯文本真源 `App.editor: String`，`editor/model.rs`
  行索引/选区/撤销，`editor/view/` 自绘视图（行号/着色/软折行/IME/查找替换/选区命令/选区翻译）。
- 预览（`preview/md_view.rs`）为 immediate-mode 边遍历边声明：顶点块经 `BlockWindow` 按块估算/回填
  高度窗口化；`preview/inline_text`（布局/折行/绘制/选区/链接热点）已有自绘行内富文本但 Layout 只在
  单帧闭包内使用、不携带模型偏移；代码/表格/公式/Mermaid/HTML/图片/脚注均为既有渲染环节。
- 下游链路读 `App.editor`：保存/dirty/外部修改检查（`files/save.rs`）、翻译单元切分与缓存键
  （`aimio-translate::unit` 按 `aimio-md` 块原文切片哈希）、预览解析（`app.source` 防抖）、
  任务勾选（`links.rs::toggle_task_at` 等长回写）、选区翻译（`editor_commands.rs` 快照守卫插入）、
  恢复原文、查找替换（`editor/find_replace.rs`）。
- 现有预览不提供可查询的编辑几何与模型偏移；`02-app-modules` 已登记「排版中间层缺失」风险。
  本阶段不重写整篇预览，只为解锁编辑页新增富文档排版/编辑层；锁住阅读页继续走现有预览。

## 2. 目标与非目标

- 目标：解锁编辑页提供无 Markdown 语法标记的真·所见即所得编辑（段落/标题/列表/任务/引用/callout/
  分隔线/代码块/表格单元格；公式/Mermaid/HTML/frontmatter 源码框 + 预览）；编辑经富模型事务写回文件
  投影，未编辑顶层块字节不变；一把锁切换阅读/编辑并锁定翻译互斥；源码/分栏保留为菜单内高级布局。
- 非目标：reveal/标记显隐模式；块拖拽/多选块/列布局/属性面板/合并单元格/表格底色与列宽拖拽/图片裁剪
  缩放/富 HTML 与 Markdown 粘贴/多光标/折叠/LSP/补全/斜杠菜单；翻译视图可编辑；分栏左栏用 WYSIWYG；
  统一预览与编辑渲染器；改 cpui 源码；新外部依赖。

## 3. 总体架构

```
crates/aimio-richtext/            新增零 UI 逻辑 crate（仅依赖 workspace 内 aimio-md；不引外部新依赖）
├── model.rs / text.rs            RichDoc / Block / BlockKind / Inline / Marks / BlockId / DocPos / 选区 / 语义哈希
├── import.rs                     富模型 ← aimio_md::Document + 原文范围（复用 markdown-rs AST，不自建解析器）
├── export.rs / inline.rs         顶层块规范化序列化 + 行内 marks 序列化 + 语义哈希 + 源区间补丁（未改块原字节保留）
├── edit.rs / mutation.rs / sync.rs  纯函数编辑规划与校验 + 模型修改 + 顶层 diff/补丁同步（W1）
├── history.rs                    快照撤销历史 History（100 步 / 256MB）+ RichEditor façade（W1）
├── invariants.rs                 模型不变量检查（W1）
└── tests / fixtures              往返语料、编辑事务、随机编辑不变量 fuzz（W1）

crates/aimio-app/src/richtext/    新增 UI 编辑组（Phase-10 W2；登记 02-app-modules；不改 cpui）
├── mod.rs                        App 侧富编辑会话 RichEditorState + 渲染入口（滚动容器 + 自绘 canvas）
├── bridge.rs                     锁/布局状态机（解锁/锁回/翻译门控）、导入同步、投影写回与 dirty
├── display.rs                    富模型 → 展示项（段落/标题/代码/引用/列表/callout/只读复杂块/分隔线）
├── layout.rs / geometry.rs       折行与样式 spans、布局缓存 · 命中/光标/选区交集/复制文本
├── paint.rs                      可见块自绘（runs/选区/标记/代码卡/光标/IME 预编辑）
└── input.rs / navigate.rs        输入/IME/撤销/剪贴板/滚动跟随 · 光标移动/双击选词/三击选块
```

- **状态平铺**：`App` 新增 `rich_editor: RichEditorState`（模型/光标选区/撤销/布局缓存/焦点）与
  `page_locked: bool`（默认 `true`）；跨帧几何/缓存挂其中，不新增 Entity/回调。
- **数据流（解锁编辑）**：
  `App.editor` --(解锁时导入)--> `RichDoc` --(用户编辑=纯逻辑事务)--> 新/改顶层块 --(序列化)-->
  源区间补丁写回 `App.editor` → 现有 dirty/预览解析防抖/翻译单元更新照旧；
  渲染：`RichDoc` + `ReadingStyle` → 块布局缓存 → 可见块自绘/子环节渲染。
- **数据流（锁住阅读）**：完全沿用现有 `reading_body`（`App.source` 解析文档 + `preview` 渲染 +
  `translation_on` 译文视图）；本阶段不动预览与译文链路。
- **数据流（源码/分栏）**：沿用 Phase-9 源码编辑器直接编辑 `App.editor`；从源码/分栏回到解锁编辑页时
  若 `App.editor` 与富会话投影不一致 → 整体重导入富模型并清空富撤销历史（同 `invalidate` 语义）。

## 4. 富文档模型与 Markdown 往返（`aimio-richtext`）

### 4.1 模型

```rust
pub struct RichDoc {
    pub blocks: Vec<Block>,          // 顶层块（按原文顺序）
    pub eol: Eol,                    // "\n" | "\r\n"（从原文探测，序列化沿用）
    pub source: String,              // 与 App.editor 同步的文件投影快照/源区间基准
}

pub struct Block {
    pub id: BlockId,                 // 文档内稳定 ID（编辑/缓存/选区/撤销引用；重导入重置）
    pub kind: BlockKind,
    pub text: RichText,              // 块自身文本（段落/标题/列表项/引用首段/代码文本等；容器可空）
    pub children: Vec<Block>,        // 嵌套子块（列表项多段、引用/脚注正文）
    pub source: Range<usize>,        // 顶层块在 source 中的字节范围（补丁更新）
    pub origin_hash: u64,            // 导入时语义哈希（核对未改块）
}

/// 扁平文本 + 样式 runs（对齐 quiet-md `RichText`/`Run` 与 plinth 经验）：
/// 不再用嵌套 Inline 树——所有编辑/选区/光标/序列化都按块内 UTF-8 字节偏移线性做。
pub struct RichText { pub text: String, pub runs: Vec<Run> }
pub struct Run { pub range: Range<usize>, pub marks: Marks } // range 指向 text；相邻同 marks 合并

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Marks {
    pub bold: bool, pub italic: bool, pub delete: bool, pub highlight: bool, pub code: bool,
    pub link: Option<LinkTarget>,     // Inline { url, title } | Ref { identifier, label }
    pub inline: Option<InlineObject>, // 原子对象占 U+FFFC 一个字符（quiet-md 同口径）
}
pub enum InlineObject {
    Math(String), Image { url: String, alt: String, title: Option<String> },
    ImageRef { identifier: String, label: Option<String>, alt: String },
    FootnoteRef { identifier: String, label: Option<String> }, RawHtml { raw: String },
    Break { hard: bool },
}

pub enum BlockKind {
    Paragraph,
    Heading { level: u8 },
    Blockquote { callout: Option<CalloutHead> },                       // callout 头原样保留
    List { ordered: bool, start: Option<u32> },                        // 列表项为 ListItem 子块
    ListItem { checked: Option<bool> },
    CodeBlock { lang: Option<String> },                                // 文本存 Block.text（源码框 + 高亮）
    Table { align: Vec<Align>, header: Vec<RichText>, rows: Vec<Vec<RichText>> }, // GFM，无合并格
    MathBlock { tex: String },                                         // 源码框 + 预览
    Image { source: String },                                          // 独占图片源码框 + 预览
    HtmlBlock { raw: String },                                         // 源码框 + 预览
    ThematicBreak,
    FootnoteDefinition { identifier: String, label: Option<String> },
    Frontmatter { raw: String },                                       // YAML 源框
    Definition { raw: String },                                        // 引用式链接/图片定义原样保留
    Raw { raw: String },                                               // 未支持/未知语法兜底
}

pub struct DocPos { pub block: BlockId, pub path: PlacePath, pub offset: usize }
pub enum PlacePath {
    Text,                          // 块自身文本（Paragraph/Heading/CodeBlock/列表项/引用首段等）
    Cell(u32),                     // 表格单元格：row * cols + col（row 0 为表头）
    Child(u32, Box<PlacePath>),    // 嵌套子块 index 后的子位置
}
pub struct DocSelection { pub anchor: DocPos, pub caret: DocPos } // 按文档序比较，anchor==caret 为光标
```

- 导入从 `aimio_md::Document` 顶层块出发递归转换；每个顶层块记录原文字节范围；`origin_hash` 计算规范
  语义哈希（model 结构哈希，与原文空白/定界符无关）用于核对未改块与测试；替换/编辑块后刷新受影响块
  及其子块的 `origin_hash`，未编辑块保持原值。
- W1 定稿补充：导入 callout 仍按预览同口径拆头 + 重解析正文（子块 source 相对正文）；GFM 表格导入
  按表头列数归一化（`align` 补齐/截断、行截断/补空单元）；列表 `spread` 不入模型；空段落导入保留、
  删除后剪枝（顶层移除、嵌套从父 `children` 移除），空文档允许零块且 `DocPos::start()` 以 block 0
  作哨兵，向空文档插入文本自动建空段落；空标题/代码/公式/列表项/引用/脚注定义可序列化往返。
  行内对象（Break/RawHtml/公式/图片/引用图/脚注引用）导入时清文本样式位，仅 Break 禁 link。
- 文本偏移一律 UTF-8 字节；光标位置始终落在字符边界（复用 Phase-9 `clamp_pos` 口径）。模型内部偏移
  与 Markdown 源字节偏移不混用：编辑只产生模型事务，写完才序列化成 Markdown。
- **扁平 runs 而非嵌套 Inline 树**（quiet-md/plinth 共同经验）：块文本是一个 `String`，样式是覆盖
  字节范围的 `Marks`（链接/加粗/斜体可自然叠加）；行内对象用 U+FFFC 原子占位 + runs 上 `InlineObject`
  元数据，选区/光标不会穿过对象内部；标记显隐、嵌套强调配平都不存在（没有源标记概念）。导入把
  mdast 行内树摊平成 runs（`Highlight` 拆成 marks 叠加），序列化再按 marks 生成定界符。
- 覆盖边界：callout 作为 Blockquote 特例保留头行类型，首期正文可编辑、类型/标题修改不做；定义块/
  frontmatter 原样保留为可展开源框；未支持语法/行内 HTML 原子保留；不因模型装不下而丢原文。

### 4.2 序列化与源区间补丁（保真核心）

- **未编辑顶层块绝不重序列化**：`RichDoc` 持有 `source` 与每块 `source` 范围；只有被事务触达的顶层块
  重新序列化；导出写回使用范围补丁：`replace(affected_old_range, new_serialized_text)`，其余字节
  不变。这样保存未编辑文档或编辑局部时，未触达块与原文件字节完全一致。
- **编辑块规范化**：被编辑的顶层块从模型序列化为规范 Markdown（`# `、`**`、`*`、`~~`、`==`、`` ` ``、
  `[文本](链接)`、`- `、`1. `、`> `、围栏/表格/公式/HTML 规则），使用文档 `eol`；列表/表格/围栏在编辑后的
  该顶层块内规范化（允许格式变化；未触达顶层块不变）。
- 序列化关键规则（单测驱动）：文本按上下文反斜杠转义（行首 `# > - + * 1.`、行内 `\ * _ ` [ ] < > | ~ = $`
  等）；代码围栏选不冲突的字符与长度（内容含 ``` 时升级 fence）；表格单元格转义 `|`；为空列表项/行首
  标记补位；链接 URL/标题按需转义；数学 `$$` 块与行内 `$` 的空格/转义；引用块逐行加前缀；列表续行
  缩进；callout 头保留；frontmatter/HTML/定义块原样。写入前校验序列化文本不含破坏相邻块边界的裸空行
  规则（块间以单个空行/原分隔保持不变）。
- W1 实测补充：行首/行尾空白与 Tab 用 HTML 字符引用 `&#32;`/`&#9;` 保住（markdown-rs 会解码回
  Text）；行内 marks 采用栈式 wrapper 分组（共享外层标记跨相邻 runs 保持开启，外层→内层顺序
  Link → Highlight → Italic → Bold → Delete）；若常规定界符因 CommonMark 侧翼/转义/高亮拆分边界
  无法让 `import` 还原同一 `RichText`，`inline_markdown` 自动退回 HTML 标签
  （`<strong>`/`<em>`/`<del>`/`<mark>`），导入侧配对还原为 marks（未配对保留 `RawHtml`）。
- 拆分/合并/删除块：事务在模型层产生新块序列并给出旧范围→新文本替换；新块间使用文档默认块分隔
  （`eol + eol`）；删除块连同其分隔处理；例：拆段 `old_range -> "A\n\nB"`。
- **校验与回退**：事务提交后可在调试/测试核对受影响块重导入语义等价（`import(serialize(block))` 规范
  哈希一致）；运行时若序列化失败/为空字符串等异常，事务拒绝并保留原文本（防数据丢失）。W0 语料门
  覆盖：标题/段落/加粗斜体嵌套/删除线/高亮/行内代码/链接/图片/引用式链接/列表嵌套/任务/引用/callout/
  代码围栏（含嵌套 ```）/GFM 表格（转义 `|`、对齐）/行内与块公式（`$` 转义）/Mermaid/HTML 白名单/
  脚注/定义/frontmatter/CRLF/尾换行/空文档/连续空行。
- 已知限制：编辑后的顶层块规范化（不保留其内部原始排版）；顶层块内列表/表格重序列化可能调整空白。

### 4.3 事务、选区与撤销

- 纯函数规则层输出 `EditPlan { kind, patches, selection_after, doc_after }`；所有修改走统一
  `RichEditor::apply`，拒绝非法范围（字符边界/结构边界）。模型事务分为：文本输入/删除、IME 提交、
  结构操作（拆块/并块/缩进/改块类型/表格行列/任务勾选）、格式切换、粘贴、外部/查找替换。
- **W1 定稿实现**（实际落地的最小完整集比规划分期收窄，余下由 W2~W4 按需补规则）：
  - 已落地纯函数规划：`insert_text` / `delete_selection` / `split_block` / `toggle_format` /
    `toggle_task`；非法位置/文本/范围/不支持结构返回 `EditError` 且无副作用。W1 边界：多行插入仅
    代码块允许；`split_block` 仅段落/标题中间位置；跨块删除仅顶层段落/标题间与同表格跨单元格；
    格式切换覆盖加粗/斜体/删除线/高亮/行内代码，按 `char::is_whitespace` 首尾 trim 选区（只含空白
    报 `Unsupported`），空选区为 no-op。
  - 统一 apply：纯函数先克隆 `RichDoc` 修改，再按顶层块前缀/后缀 diff（`Block ==`）只重序列化受影响
    区段，经源区间补丁写回 `source`，其余顶层块原字节保留；debug 构建下自动运行 `check_invariants`。
  - **撤销/重做定稿为整文档快照**（quiet-md 路线）：`History` 保存 `RichDoc` 快照（含 `source` 投影）
    + 前后选区，上限 100 步 / 256 MB 近似字节预算（按文本字节估算，超出从最旧步裁剪，至少保留 1 步）；
    连续 `Typing`/`Deleting` 按 kind + group + `selection_after == before_selection` 合并，
    `break_group`（光标移动/失焦/切文档）断组，IME 提交独立一步；undo/redo 同时恢复模型、`source`
    投影与选区；`reload` 清空历史。不采用块补丁逆操作：块级 diff 需要额外维护每步受影响块旧字节，
    而快照实测已满足 200KB 目标（见 §11 W1 实测），代码量与出错面更小。
  - `RichEditor` façade 提供 `type_text`/`ime_commit`/`insert_text`/`delete_selection`/`delete_backward`/
    `delete_forward`/`split_at_caret`/`toggle_format`/`toggle_task`/`undo`/`redo`/`set_selection`/
    `select_caret`/`select`/`select_all`/`export`/`from_source`/`reload`。
- 选区：`DocSelection { anchor: DocPos, caret: DocPos }`；按模型文档序比较；跨块/表格单元格/列表项
  选区表示为有序区间；移动/扩选由命令层计算（字符/词/行/块边界、折行视觉上下移动保持 preferred_x，
  折行亲和性由布局层返回）。
- `App.editor` 写回统一经 `bridge.rs` 入口（类比 `editor_replace`），提交后刷新 `App.dirty`、
  失效受影响块布局缓存、触发预览解析防抖（现有 `source_dirty_at`）。

## 5. 锁/编辑两态与翻译互斥（产品契约）

### 5.1 状态与顶栏

- 新增 `App.page_locked: bool`（默认 `true`）：
  - `layout == Preview && page_locked` → **锁住阅读页**：现有 `reading_body` 渲染（原文预览；若
    `translation_on` 则译文视图/逐段对照照常）。可翻译、可复制/选择/链接跳转/目录/滚动；任务勾选
    点击忽略（不改原文）。
  - `layout == Preview && !page_locked` → **解锁编辑页**：`richtext/view` 渲染富文档编辑器；`translation_on`
    强制为 `false`；翻译入口/快捷键/选区翻译禁用；任务勾选可改模型（一步撤销）。
  - `layout == Source / Split` → 沿用 Phase-9 源码编辑器/分栏行为（翻译中只读冻结等不变）；锁按钮显示
    `Unlock`，点击切回 `Preview` 并锁住（`page_locked = true`）；翻译入口按既有规则可用。
- 顶栏：`layout_segment`（源码/分栏/预览三分段）替换为单个锁按钮：
  - 图标：锁住 `IconName::Lock`；解锁/源码/分栏下 `IconName::Unlock`；`aria_label` 与 tooltip 走 i18n
    （如「已锁定阅读，点击解锁编辑」/「编辑中，点击锁定阅读」）；可 Tab 聚焦、Enter/Space 触发。
  - 点击锁（`toggle_lock` 统一状态机）：`Preview` 锁住→校验翻译未运行→解锁编辑页；`Preview` 解锁→
    锁住阅读页（保留当前编辑，若有未保存 dirty 照旧）；`Source`/`Split`→切回 `Preview` 并锁住。
  - 更多菜单新增布局入口：源码（`Layout::Source`）、分栏（`Layout::Split`）、阅读/编辑页
    （`Layout::Preview`，按当前锁态显示）；既有 `layout_source`/`layout_split`/`layout_preview` 快捷键
    保留并切布局（`layout_preview` 保持锁态）。设置页默认布局三项不变、配置不迁移。
- 默认态：打开/切换/清空文档后 `page_locked = true` 且 `translation_on = false`（现有口径）；
  `layout` 仍按 `config.default_layout`（若默认是 source/split 则进源码/分栏，锁图标为 Unlock）。

### 5.2 锁与翻译互斥

- 解锁条件：`app.running == false`（当前翻译会话未在跑）。若翻译进行中点锁：拒绝解锁，保留锁住态并
  toast 提示（复用 i18n `notice` 机制，新增文案键）。
- 解锁动作：`translation_on = false`；关闭/禁用翻译触发（`toggle_translation` 在解锁编辑页不可用，
  可执行但 no-op 并提示，工具栏按钮禁用）；选区翻译动作门控为不可用。
- 锁回动作：回到阅读页，翻译按钮恢复可用；已有缓存/译文状态不丢；未保存的编辑保留（dirty 标志不变）。
- 源码/分栏：继续允许翻译与源码编辑（翻译中源码只读冻结）；解锁编辑页与它们互斥切换，切换时若源码
  编辑器处于焦点/输入法组合中先提交/取消 IME。

## 6. 排版与编辑层（`aimio-app/src/richtext/`）

### 6.1 块级几何与窗口化

- 解锁编辑页外层 `ui.scroll().w_fill().h_fill()`（滚动条贴 pane 边，复用 cpui 容器）；内容为按块
  声明/自绘的编辑流。**不重写整页排版器**：块级 `BlockWindow` 思路复用（按上一帧滚动偏移只渲染可见块
  ± 余量，未渲染块给估算高度占位，实测回填；编辑后只重排受影响块并保留前缀高度，重导入/样式变清空）。
- 每块使用自绘 `canvas`（可编辑块）或既有预览渲染函数（不可编辑的复杂块预览/图片显示）：块响应矩形
  存 `App.rich_editor.block_rects`（本帧渲染后写、下一帧命中/滚动用）；空文档/文末点击可补空段。
- 布局缓存：块按 `(BlockId, 内容哈希, 宽度, 样式键)` 缓存行内/块内布局结果（文本 shaping/折行/几何），
  仅当前编辑块/宽度变化时重建；字体/主题/字号/行高/列宽变化清空全部。可见块才排版；离屏块保留高度
  与估算。
- 行内布局：复用并扩展 `preview/inline_text`：run 增加模型偏移/样式来源，`Layout` 暴露
  `hit_model(x,y) -> DocPos`、`caret_rect(pos)`、`selection_rects(range)`、折行上下移动目标、行尾亲和；
  样式/折行/绘制沿用现有 `ReadingStyle`、UAX#14、CJK 断行与背景/高亮/下划线规则；预览只读路径不改变
  行为（新增可选映射字段/方法）。若 W0 发现直接扩展侵入预览，退出为新 `richtext/layout/inline.rs`
  复用 `wrap` 与绘制原语，保预览零回归。

### 6.2 块渲染（解锁编辑页外观）

| 块 | 显示与编辑 | 规格/复用 |
|---|---|---|
| 段落/标题 | 富文本 runs + 光标/选区；无标记 | 复用 `md_inline` 样式映射与 `ReadingStyle`/标题规格；标题层级由块类型决定 |
| 列表/任务 | 项目符号/编号/任务框由块类型绘制（不显示 `-`/`1.`/`[ ]` 源标记）；项内块富编辑；任务框点击切换 | 复用 `md_list` 视觉规格（圆点层级/任务框 16z/位置对齐预览）；序号自动重排 |
| 引用/callout | 左竖线/底色与既有 callout 规格；正文富编辑；callout 头保留类型样式 | 复用 `callout`/引用规格 |
| 代码块 | 等宽源码框（边框/圆角/底色）；语言标题在 36z 标题栏（含分割线）可改；Enter 换行/Tab 缩进 | 复用 `preview/code` 视觉与 `preview/highlight` 词法着色；行号/折行按钮/阴影首期简化（W4 定） |
| 表格 | 单元格富文本直接编辑；同一行共享行顶、行等高、按 GFM 列对齐绘制/命中；当前单元格光标/选区；Tab/Shift+Tab 导航、Enter 下行；右键行列增删/对齐 | 复用 `TableSpec`（内边距/最小行高/表头字重/边框色）；列宽编辑页均分（预览为权重列宽，宽表不横滚）；无合并格/底色 |
| 公式/Mermaid/HTML | 块级：源码框编辑 + 下方（或上方）现有渲染预览；行内公式：胶囊显示，右键 TeX 面板编辑 | 复用 `preview/math`/`mermaid`/`html` 解析渲染与缓存；HTML 预览为纯文本 |
| 图片/脚注 | 独占图片块为可编辑 Markdown 源码框（`![alt](url)`，fallback 卡片）+ 下方图片预览（复用 `md_image` 解码/缓存：位图经内容层叠加、SVG 画布内矢量、占位卡 + alt 题注）；行内图片仍为胶囊，右键面板改 alt/url；脚注引用上标、定义块保真 | 复用 `md_image`/`footnote` 规格；远程图片在编辑页不加载 |
| frontmatter/定义/raw | 顶部 YAML 源框/折叠源行（保留原文）；不显示为正文 | 原样保留与源区间补丁；属性面板不做 |

- 亮暗主题、字号/行高/正文列宽四档沿用阅读偏好；页边距/正文列居中沿用 `reading_geometry` 的
  `content_width` 规则（显式宽度，不依赖 `available_width` 首 pass，避 P-045 类振荡）。
- 光标：2px 竖线 500ms 闪烁（同 Phase-9）；选区底用主题 selection；失焦隐藏光标保留选区；IME preedit
  用下划线样式叠在光标处，`p.ime_caret` 定位候选窗；右侧点击等不抢焦点规则沿用。

### 6.3 输入与交互

- 鼠标：按下聚焦并落光标（模型位置）、拖选（跨块拖选，必要时边缘自动滚动）、双击选词、三击选行
  （或块）；右键落在选区外先收光标；悬停文本光标。滚动跟随光标（`follow` 只在输入/移动/keyboard 时置位）。
- 键盘（编辑页聚焦时）：字符/IME 提交→替换选区/插入文本；Backspace/Delete（选区删除/前后字位删除）；
  Enter（拆段/标题后建段/列表续行/空列表项退出/引用续段或退出/代码换行/表格下行）；Tab/Shift+Tab
  （列表缩进/代码空格/表格下一格）；方向/Home/End/PageUp/PageDown/词移动（Shift 扩选，按视觉行+亲和）；
  Ctrl+A 全选块/全选文档（首次全选当前块或全文按 W3 定）；Undo/Redo/Cut/Copy/Paste/Find/Replace 快捷键。
- 格式命令：加粗/斜体/删除线/高亮/行内代码/链接（快捷键 + 右键菜单）；有选区切换 marks（混合选区
  归一并应用）；空选区设 pending marks 供随后输入（Backspace/Esc 清除）；链接弹出小面板输入 URL 并
  应用；块类型转换/列表/引用/代码/表格通过右键菜单（或 W3 定的块命令）执行。
- 右键菜单：沿用现有 `ui::menu_system::context`，编辑页项 = 撤销/重做、剪切/复制/粘贴/全选、加粗/
  行内代码/链接、块类型转换、表格行列（在表格内）、原文复制等；命令统一走共享命令层 + 门控（只读/
  翻译中不适用）；i18n 文案补 `.ftl`。
- 剪贴板：复制/剪切输出可见模型文本；粘贴纯文本（换行在段内转硬换行、空行分段；Markdown/HTML 富
  粘贴顺延）；粘贴/剪切走事务、独立撤销步。
- 查找/替换：编辑页查找条复用既有 UI（`find_replace` 条控件）但匹配在富模型可见文本上（不匹配
  `**`/`#` 等标记）；命中高亮由块布局绘制（全部淡底/当前实色）；上一项/下一项滚动到可见；替换当前/
  全部替换走模型事务（全部替换一组多块变更一步撤销）；源码布局查找继续走 Phase-9 字节匹配。
- 源码编辑器同步：离开解锁编辑页前提交 IME/清焦点；外部改写 `App.editor`（源码/分栏/任务勾选/
  恢复原文/选区翻译）后解锁或重载时检测投影不一致 → 重导入模型并清空富历史（与 Phase-9 `invalidate`
  一致），光标尽量 clamp；`App.dirty` 始终 = `editor != saved_text`。
- 只读/禁用态：解锁编辑页仅在可写状态（如存在运行中翻译会被禁止解锁）；无文件/读取失败仍走空态/错误
  态；只读状态四态齐备（L2）。

## 7. 与现有功能接线

| 现有能力 | 现状 | 改造后 |
|---|---|---|
| 顶栏布局分段 | `title_bar::layout_segment` 三分段 | 替换为锁按钮（`Lock`/`Unlock`、tooltip/aria）；更多菜单加源码/分栏/阅读编辑页入口；快捷方式动作保留按当前锁态/布局语义 |
| 主区正文分发（`panes.rs`） | Source→编辑器；Split→编辑器+右栏；Preview→阅读栏 | Preview 锁住→现 `reading`；Preview 解锁→`richtext::view`；Source/Split 不变；目录层在解锁编辑页可用（按模型标题定位） |
| 翻译触发（`toggle_translation`、选区翻译、快捷键/菜单/按钮） | Preview/Split 可用，源码布局按旧规则 | 解锁编辑页禁用（按钮禁用/动作 no-op+提示）；`app.running` 时禁止解锁；锁回恢复；Split/Source 规则不变 |
| `App.editor` 与 dirty | 源码编辑器/任务勾选/翻译插入/恢复原文写入 | 解锁编辑语句经 `richtext::bridge` 事务写源补丁并刷新 dirty；外部写入后使富会话失效 |
| 预览解析（`source_dirty_at` 防抖）、译文视图 | 比对 `editor != source` | 不变；富编辑写 `editor` 后自动触发 |
| 保存/另存为/外部修改检查（`files/save.rs`） | 读 `App.editor` | 不变（投影已同步） |
| 恢复原文（`links.rs`）/任务勾选 | 直接改 `App.editor` | 保持；随后使富会话失效；锁住阅读页任务勾选禁用；解锁编辑页任务框走模型事务 |
| 源码编辑器（Phase-9） | Source/Split 左栏 | 保留原样，入口移到更多菜单/快捷键；快捷键门控更新（`editor_visible` 包含解锁编辑页，查找条在两种编辑器各自渲染） |
| 选区翻译 | 读源码选区并插入选区尾 | 源码布局不变；解锁编辑页不可用（按钮/菜单/快捷键禁用） |
| 状态栏/大纲/目录 | 阅读页/分栏/源码布局既有行为 | 锁住阅读页不变；解锁编辑页大纲取模型标题（W4），状态栏统计沿用 `editor` |
| 设置默认布局 | `DefaultLayout` 三值 | 保留三值与配置格式；标签可 W2 核对（preview 概念=阅读/编辑页），默认值不变 |
| i18n | 现有键不变 | 新增锁按钮/更多菜单布局项/解锁提示等键补 `zh-CN`/`en-US` `.ftl` |

## 8. 性能与边界

- 目标：200KB 文档解锁编辑页输入/滚动 p95 帧耗在既有 16.7ms 预算内（新增基准 `wysiwyg`/`wysiwyg_200k`）；
  1MB 文档可打开解锁、可滚动不卡死（记录实测；超阈值降级：仅可见块排版/延迟复杂块预览，阈值 W5 定）。
- 手段：块级内容哈希布局缓存；只重排受影响顶层块；只画可见块；离屏块高度估算；复杂块预览按需构建
  （复用既有 Math/Mermaid 缓存）；避免每帧全篇重解析/全文字符串克隆（编辑只序列化受影响顶层块）；
  字体/样式 token 缓存。文本整形/测量走 cpui `FontSystem`，不新增外部依赖。
- 边界：空文档（空段可输入）；超长单块（行内折行/缓存上限，W4 实测）；深嵌套列表/引用（模型导入
  深度上限，同 aimio-md `MAX_TREE_DEPTH` 防栈溢出）；非法 UTF-8 不可能（String）；粘贴超大文本上限
  与提示；撤销栈 100 步；宽表格横滚沿用表模块。
- W5 定阈值与实测（release）：**≥512KB 降级**——离屏块估算高度占位、仅视口 ±一屏与光标块真实排版、
  滚入重排；200KB（205,578B）open 149.6ms、稳态 p95 1.16ms、滚动 p95 2.24ms、输入 p95 9.52ms（预算
  16.7ms PASS）；1MB（1,027,900B）open 2.18s、稳态 7.41ms、滚动 p95 14.64ms（降级口径 ≤50ms PASS）、
  输入 p95 45.8ms（重文档输入未达 16.7，记边界）。

## 9. 里程碑与测试计划

| 批次 | 内容 | 测试/自验 |
|---|---|---|
| W0 spike | `aimio-richtext` 往返原型 + cpui 可编辑块原型（段落/代码/表格 canvas、命中、光标、选区、IME、滚动、200KB 帧耗）；结论回写 §11 | 原型测试/语料/耗时；不可绕缺口报所有者 |
| W1 | `crates/aimio-richtext` 模型/导入/序列化/源区间补丁/事务/撤销/语义哈希；workspace 与文档同步 | 纯逻辑单测：导入覆盖/未改字节/邻块不变/CRLF/转义/围栏/表格/公式/撤销逆操作/拒绝非法编辑；借鉴 quiet-md 的随机编辑不变量 fuzz：BlockId 唯一、runs 在界内不重叠、行内对象仅单字符 U+FFFC、代码块无 marks、撤销→重做回到原态、序列化→重导入等价 |
| W2 | 锁按钮/更多菜单/翻译互斥/默认锁住；解锁导入与富编辑基础渲染（段落/标题/列表/引用/代码/分隔线）+ 输入/删除/撤销/IME/剪贴板/保存/dirty/外部修改 | Harness 行为：锁/翻译门控/更多菜单/源码布局零回归/输入保存撤销/IME 提交/切文档；布局断言 |
| W3 | 结构编辑（回车/退格/缩进/任务/引用/callout）、格式命令与右键菜单、跨块选区/双击三击/拖选、模型查找替换、源码/分栏同步重导入 | Harness 行为矩阵 + 规则单测；全部替换一步撤销；跨块选区；IME 组合；格式混合选区 |
| W4 | 表格编辑/行列导航、代码块源码框、公式/Mermaid/HTML 源码框+预览、行内公式胶囊、frontmatter/脚注/定义保真、图片 alt/url | 表格/复杂块行为测试 + 往返语料；未编辑块字节不变再次核对 |
| W5 | 视觉对齐（亮暗 shot/布局数值）、200KB 性能与 1MB 降级、无障碍、自检矩阵、阶段报告 | `cargo fmt --check`、`clippy -D warnings`、`cargo test --workspace --locked`、`cargo xtask selfcheck --perf --shots`、check-size/check-secrets；A1~A10 逐条；所有者实机验收 |

- 新文件：`crates/aimio-richtext/`（Cargo workspace 成员，零 UI 依赖）；`crates/aimio-app/src/richtext/`
  组（登记 `02-app-modules`、根 AGENTS 仓库地图、architecture/overview crate 图层）；`editor/` 保留服务
  源码/分栏；测试：`crates/aimio-richtext/tests/`/单测、`tests/wysiwyg*.rs` Harness、布局单测。
- 文档：`specs/phase-10/report.md`（阶段报告）、`architecture/02-app-modules.md` 与 overview 更新、
  CHANGELOG、roadmap；新依赖若出现须先登记 standards/02 附录 A（默认无）。

## 10. W0 验证清单与预案

| 验证点 | 通过判据 | 若不通过（预案，先报所有者） |
|---|---|---|
| 语料往返保真 | 全部语料「导入→不编辑→导出」字节一致；抽取代表性顶层块编辑后重序列化→重导入语义等价；未触达块字节不变；CRLF/尾换行保留 | 缩小首期块范围或补充 raw 兜底；仍不行回退评估 reveal/源真源路线（不静默降级） |
| 序列化覆盖 | 标题/段落/各 marks/代码/链接/图片/列表/任务/引用/callout/表格/公式/Mermaid/HTML/脚注/定义/frontmatter 均能导出且重导入等价；转义边界正确 | 对未覆盖语法强制 raw 块保留原文并登记限制；W0 报告列清单 |
| cpui 可编辑块原型 | canvas 内富文本折行/命中/光标/选区/IME 候选窗/滚动跟随正常；跨块拖选与自动滚动可行；200KB 帧耗 <16.7ms | 调整块布局/缓存策略或缩小首期交互；不可绕的公开 API 缺口先报所有者（不改 cpui 前提） |
| 模型↔投影同步 | 模拟事务写回 `editor`，未触达字节不变、dirty 正确、预览防抖解析一致 | 修正补丁边界/分隔规则；保留 X0 测试锁住 |
| 锁与翻译门控原型 | 默认锁住、解锁/锁回、翻译中禁解锁、译文视图自动关闭行为与状态机一致（可用离屏 Harness 验证） | 调整状态机路由；W2 前定稿 |

## 11. 实施记录（W0 已回填；W1~W5 实施时逐批记录）

- **W0（2026-12-19，通过）**：
  - **逻辑往返原型**：新建 `crates/aimio-richtext`（W0 范围：`model`/`import`/`export` + 源区间补丁；
    编辑规则/事务/撤销留 W1）。导入复用 `aimio-md` AST；覆盖标题/段落/各 marks/行内链接与引用链接/
    图片与引用图/列表任务嵌套/引用/callout/代码围栏（嵌套反引号、空块）/GFM 表格（对齐与 `\|` 转义）/
    块与行内公式/Mermaid（代码块 lang）/HTML（块与内联文本）/脚注/引用定义/frontmatter/分隔线/CRLF/
    尾换行/连续空行/硬换行。
  - **往返结果**：16 组语料「导入→不编辑→导出」字节一致；逐块规范化序列化→（附定义块）重导入语义
    哈希一致，且二次序列化稳定；单块编辑/拆分/表格单元格编辑/CRLF 编辑只改目标块源区间、邻块字节
    不变；非法/空序列化拒绝且文档不变。
  - **模型口径微调**：`InlineObject` 增 `ImageRef { identifier, label, alt }`（§4.1 已补）；callout 子块按
    预览同口径重解析正文（嵌套子块 source 相对正文，仅顶层块范围用于补丁）；列表 `spread` 不入模型。
  - **cpui 可编辑块原型**：`crates/aimio-app/examples/wysiwyg_lab/`（`main.rs` + `layout.rs`；不改 cpui、
    不引新外部依赖）——单 canvas `.ime()` + `FontSystem` 折行/run 字体，段落/标题/代码/表格绘制，命中/
    光标/选区、跨块拖选与视口边缘自动滚动、双击选词/三击选块、IME 预编辑绘制 + `p.ime_caret` 候选窗
    定位与提交、滚动跟随光标；`--check` 10 项全 PASS（focus/typing/跨块拖选/跨块替换/双击选词/IME
    预编辑+提交/代码编辑/表格单元格+Tab/滚动跟随/拖选自动滚动）。
  - **200KB 基准（release，`--bench`，1300×820，`aimio_app::document_fonts()`）**：200,060 bytes /
    1,670 blocks；首帧全量排版 open≈25ms（一次性）；稳态滚动 p95 0.46ms、单字输入 p95 0.56ms（预算
    16.7ms，PASS）。结论：cpui 公开 canvas/FontSystem/IME/scroll 能力足够承载编辑层；W2 在
    `aimio-app/src/richtext/` 复用该几何/缓存思路并接现有 `preview/inline_text` 样式规格。原型未验证
    真实系统 IME 候选窗与真实键盘布局（离屏 Harness 限制，W2/W5 实机验收）。
  - 沉淀：`.agents/pitfalls/P-047-markdown-reference-nodes-need-definition-blocks.md`。
- **W1（2026-12-19，通过）**：
  - **模型/编解码补全**：`model.rs` 拆出 `text.rs`（`RichText` 编辑辅助与 clamping）；新增
    `PlacePath::{Text,Cell,Child}`、`DocSelection`、位置导航与 `editable_leaves`；新增
    `invariants.rs`（`check_invariants`）与 `edit.rs`/`mutation.rs`/`sync.rs`/`history.rs`。
    导入补 HTML 格式标签配对（`<strong>`/`<em>`/`<del>`/`<mark>` 及 `b`/`i`/`s`/`strike`）与对象
    marks 清洗、表格行列归一化；序列化补字符引用空白逃逸、栈式 wrapper 分组与 HTML 标签回退
    （仅当常规定界符重导入不能还原同一 `RichText` 时触发）。
  - **测试**：`tests/roundtrip.rs` 10 测（16 组语料未编辑字节一致 + 逐块重导入语义一致 + 新边界：
    字符引用空白/Tab/code span/空块/表格少列多列/对象包裹 marks-link/样式组合/围栏尾空行/转义字面量/
    源范围不重叠）；`tests/edit.rs` 14 测（连续打字/退格合并、IME/断组、拆分与跨块删除邻块字节保留、
    清空剪枝与复活、格式切换与 256 组 marks 组合往返、HTML 标签导入与回退、表格单元格编辑 + 任务
    勾选、非法编辑拒绝无副作用、reload 清历史、100 步上限）；`tests/fuzz.rs` 4 测（4 种子文档 × 90 步
    随机插入/删除/拆分/格式/勾选；每步 `check_invariants` + 导出→重导入语义哈希一致 + 单步 undo→redo
    精确还原；末尾全部 undo→redo 精确还原初始/最终文档与选区；实际应用 60~66 步/种子，拒绝的非法
    操作不计历史）。
  - **快照历史实测（release，`RichEditor`，200,170 bytes / 1,640 块）**：每步 IME 提交（含克隆 +
    顶层 diff/同步 + 快照入栈）约 **0.99 ms/步**；90 步历史 `undo_bytes` ≈ **34.9 MB**（约 0.39 MB/步，
    含 `source` 投影与块文本）；100 步上限下远低于 256 MB 预算。结论：整文档快照在 200KB 目标文档上
    足够快/可接受，定稿快照历史（§4.3），不为块补丁逆操作增加复杂度。
  - **已知边界/顺延**：W1 仅代码块允许插入换行、拆分仅段落/标题、跨块删除仅顶层段落/标题与同表格
    跨单元格；列表/引用/表格结构操作、快捷键命令、富粘贴、查找替换等规则由 W2~W4 按 UX 批次补。
    fuzz 的导出→重导入按整篇文档核对（含定义块上下文，遵循 P-047）。序列化回退到 HTML 标签时，编辑块
    的规范化输出会含 `<strong>` 等标签文本（导入侧仍识别为 marks，语义往返一致；是否做视觉零标记见
    界面层只渲染 marks，不展示源）。
- **W2（2026-12-19，通过）**：
  - **状态与锁**：`App.page_locked`（默认 `true`）+ `App.rich_editor: RichEditorState`；`set_layout`
    离开 Preview 即回锁住、从源码/分栏回 Preview 默认锁住（已在 Preview 保持锁态）；顶栏
    `layout_segment` 三分段替换为锁按钮（Lock/Unlock 图标 + i18n tooltip/aria + 键盘激活）；
    「更多」菜单顶部新增布局入口（源码/分栏/阅读页或编辑页：按当前锁态显示、当前项点亮、带快捷键）。
    翻译互斥：翻译中解锁被拒并 toast 提示；解锁编辑页禁用翻译按钮/更多菜单译文项/快捷键/重试并强制
    `translation_on = false`，锁回恢复；锁住阅读页任务勾选点击忽略（编辑页任务框切换顺延 W3）。
    切文档/清文档回锁住并释放会话；保存/dirty/外部修改/另存为沿用 `App.editor` 投影。
  - **编辑页**（`crates/aimio-app/src/richtext/` 新组，已登记 02-app-modules / `aimio-app/AGENTS` /
    根 AGENTS 仓库地图；`aimio-richtext` 已登记根 `Cargo.toml` workspace 依赖）：`RichEditorState` +
    bridge 会话同步（`synced_text` 比对，外部改写重导入清历史；`editor_external_change` 显式清会话）；
    display/layout/geometry 展示项与按叶身份+修订+列宽的布局缓存（只重排改动块）；自绘基础块
    （标题/段落/列表 bullet/编号/任务框/引用竖线/callout 头/代码卡/分隔线；表格/公式/HTML/frontmatter/
    定义/脚注等复杂块 W2 以只读源码文本显示）、行内 marks（粗/斜/删/高亮/代码/链接）、选区/光标/
    IME 预编辑 + `ime_caret`；正文列宽与边距复用 `reading_geometry`（列宽数值断言）。输入：点击/
    拖选/双击选词/三击选块/方向键与 Home/End/Shift 扩选、IME 提交独立撤销步、连续打字/退格合并、
    撤销/重做、复制/剪切（单行粘贴经 IME pasted 路径；多行粘贴 W3 结构编辑）、Enter 代码换行或
    段落/标题中间拆分（W1 边界）、滚动跟随光标；canvas `MultilineTextInput` + aria label/value。
  - **测试**：`richtext::tests` 5 测（Harness）：锁按钮/两态/翻译门控/源码回锁/列宽几何；打字+
    End 定位+合并撤销/重做+保存写盘且邻块不变；IME 预编辑像素差分+提交独立步+双击选词复制剪切撤销；
    外部改写重导入清历史/锁住态/清文档释放；基础块渲染（标题/段落/列表/任务/引用/代码/分隔线/只读
    表格）与编辑后邻块字节保留。原 `links` 任务勾选测试更新为锁住阅读页忽略点击。
  - **视觉自查**：`examples/shot` 离屏查看亮/暗解锁编辑页、锁住阅读页与「更多」菜单（未入库）：
    锁按钮位置居中、列宽与预览一致、列表/任务/引用/代码卡/分隔线/只读表格显示正常、布局菜单三项与
    快捷键齐备。
  - **W2 边界/顺延**：复杂块在编辑页只读（W4 源码框+预览）；任务框点击、Enter 段尾/空段拆分、
    退格跨块合并、缩进、格式快捷键/右键菜单、跨块拖选自动滚动优化等 W3；编辑页目录层隐藏（W4 模型
    标题接）；块级布局缓存每帧仍遍历全部缓存（W5 性能实测定阈值）。
- **W3（2026-12-19，通过）**：
  - **模型规则**（`aimio-richtext`）：`edit.rs` 扩 `split_block`（段落/标题段尾与空段落回车新建空段落；
    空文档建两个空段占位；嵌套段尾仍拒绝）；新增 `paste.rs`（`paste_in_work`：单换行转硬换行 `Break`、
    空行分段、代码块保留原始换行、标题多行/嵌套多段拒绝）与 `set_link`（单叶非代码选区设/清链接、
    首尾空白外移）；`history.rs` 扩 `delete_backward`/`delete_forward` 顶层段落/标题跨块合并/删除及
    `paste`/`set_link` façade；`sync.rs` 支持顶层空段占位（不序列化、空 `source` 锚点、首次输入再
    以顶层插入补丁写入投影）与顶层插入/删除，列表编辑保留块后换行；`semantic_hash` 忽略空段；
    fuzz 扩至 12 类操作（含随机段尾/空段拆分与粘贴）。
  - **编辑页**（`richtext/`）：新增 `command.rs`：格式快捷键分流（Bold/Italic/Strikethrough/
    Highlight/InlineCode/Link）、链接 URL 输入面板（Enter/应用写入，Esc/取消）、右键菜单（撤销/重做/
    剪切/复制/粘贴/全选 + 五格式/链接；剪贴板只在菜单将打开那帧读取一次缓存）；`input.rs` 任务框命中
    （`Marker::Task` 带列表项 id，点击切换为一步撤销）、粘贴走 `editor.paste`、拖选靠近视口上下边缘
    自动滚动（28px 边缘/每帧 24px，释放保留偏移）；`display/paint/geometry` 共用任务框几何；
    `shell/shortcuts.rs` 新增 `Italic`(Ctrl+I)/`Strikethrough`(Ctrl+Shift+D，避开 cpui
    Ctrl+Shift+X→Cut)/`Highlight`(Ctrl+Shift+H) 动作与 DEFS，源码编辑器仍走包裹；i18n 补三格式与链接
    面板文案。
  - **测试**：`aimio-richtext` 新增 `tests/structure.rs` 6 测（段尾/标题尾/文末/空文档拆分与空段输入、
    跨块退格合并与空段删除、单/多行粘贴/空行分段/跨块替换/空文档/代码块/拒绝形式、链接设置/清除/叠加
    与拒绝；均含不变量+导出重导入语义往返+撤销）；`tests/edit.rs` 拆分边界断言同步；`tests/fuzz.rs`
    12 路随机操作。`aimio-app` 新增 `richtext::tests_w3` 8 测 Harness（任务框点击一步撤销、段尾/空段/
    标题尾/空文档回车与输入、跨块退格与空段删除、Ctrl+V 多行粘贴与代码块、五格式快捷键、右键菜单项与
    格式应用、链接面板应用/Esc、长文档拖选自动滚动）；`cargo test --workspace` 全绿（aimio-app 370 lib）。
  - **边界/顺延**：列表续行/缩进/退出、引用/callout 续段、块类型转换、空选区 pending marks、模型
    查找替换/全部替换、跨块拖选微调仍顺延；空段仅编辑期占位（不写入投影，重开文档不留空段）；编辑页
    复杂块仍只读（W4）。
- **W4（2026-12-19，通过）**：
  - **模型规则**：新增 `table.rs`（`TableEdit` 行列/对齐，表头/末列保护）、`source.rs`（源码框替换/语言/
    行内图片与公式）；`validate_pos` 接受源码框偏移；`history.rs` 扩 5 方法；`tests/w4.rs` 5 测。
  - **编辑页**：`display.rs` 表格摊平为 `TableCell`、公式/HTML 为 `Source`、`code_lang`；`layout.rs` 拆
    `layout_inline.rs`（胶囊/Break 折行/命中），表格列宽与行等高、代码高亮 spans、源码框卡片+公式/Mermaid
    预览+HTML 纯文本预览（`PreviewCaches`）；`paint.rs` 网格/语言标题/预览/胶囊；`input.rs` 源码框编辑与
    表格 Tab/Enter、单元格首尾退格；`command.rs` 拆 `menu.rs` 补表格/语言/图片/公式面板；`preview/{math,
    mermaid,html}` 加 Painter/文本预览包装；`panes.rs` 解锁编辑页显示目录并按光标跟踪标题。
  - **测试/门禁**：`tests_w4` 6 测 Harness；`cargo test --workspace` 全绿；fmt/clippy/selfcheck --shots/
    check-size/check-secrets 通过。
  - **边界（W5 已补）**：真实图片位图、表格对齐视觉、编辑页目录滚动跟踪；HTML 纯文本预览、列表续行/
    缩进/引用续段、块类型转换、空选区 pending marks、查找替换仍顺延。
- **W5（2026-12-19，自动化通过）**：表格行分组 `ys`+列对齐 `Line.x`+`TableSpec`、任务/圆点/代码卡/页首尾对齐预览；独占段落图片复用 `md_image` 位图经 `custom_area`+`App::paint` 叠加（`image.rs`/`paint_layer.rs`）；≥512KB 离屏估算降级与 200KB/1MB 基准（`perf.rs`/`xtask`）；`tests_w5` 4 测 + 无障碍；详见 `report.md`。
- **W6（2026-12-19，自动化通过，待验收）**：编辑页逐块排版与预览自研渲染对齐——`display_meta.rs`/`boxes.rs`/`layout_code.rs`/`paint_code.rs`/`paint_table.rs` 拆分；表格按内容权重列宽+行等高垂直居中+圆角外框/表头/网格线，块外间距 `block_spacing` 同口径；行内样式/行盒基线/折行复用 `preview::inline_text::wrap_styled`；代码卡行号/pill、callout 卡片/引用竖线、列表层级/任务框、脚注上标编号+回链、frontmatter 摘要；`tests_align` 4 测。
- **W6 边界**：行内其他 HTML 仍原子胶囊；行内公式/图片仍胶囊；HTML 块为源码框+纯文本预览；宽表 >5 列按最小列宽延伸但无横向滚动裁切；图片无阴影；frontmatter 仅摘要行；Math 失败仅源码卡。
- **W7（2026-12-19，自动化通过，待验收）**：独占图片块导入为 `BlockKind::Image { source }`（可编辑 Markdown 源码框 fallback 卡片）+ 下方 `md_image` 预览/题注（行内图片仍胶囊、右键 alt/url）；行内 HTML `<kbd>/<sub>/<sup>` 在编辑页隐藏标签并同预览样式渲染（`inline_html.rs`）；Mermaid 失败预览补 `⚠` 错误行；新增 `tests/image_source.rs` 2 测与 `tests_align` inline HTML 断言。

## 12. 取舍与已知限制

- **D1 富模型为编辑真源 + `App.editor` 文件投影**：避免改下游保存/翻译/预览；代价是模型与投影同步
  补丁逻辑增加，用块级源区间 + 单测锁住。
- **D2 顶层块原字节保留 / 编辑块规范化**：降低保存改写风险；代价是编辑后的顶层块内部排版规范化，
  不再保留其原始空白/定界符风格。
- **D3 锁住阅读页沿用现有预览渲染**：译文/对照零回归与最快交付；代价是解锁编辑页为第二套渲染层，
  核心块需视觉对齐测试；统一渲染器列 backlog。
- **D4 复杂块切源码框 + 预览**：沿用 Winc/plinth/ArcMD 共同做法，避免一次性追齐全部富块；公式/
  Mermaid/HTML/frontmatter 的原生富交互（属性面板/公式弹层等）顺延。
- **D5 不做 reveal/纯净模式、块拖拽、多选块、富粘贴**：首期聚焦真·所见即所得的核心编辑；所有者
  grilling 确认，记 backlog 按需再评。
- 已知限制：行内 HTML 原子保留（完整编辑顺延）；编辑后顶层块内排版规范化；不统一预览与编辑渲染器；
  分栏左栏仍为源码编辑器；无障碍按 canvas role/label 口径（完整读屏编辑语义不作硬验收）。
