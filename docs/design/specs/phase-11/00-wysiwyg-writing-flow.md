# Phase-11 设计稿：所见即所得编辑器完善（写作闭环 + 交互体验）

- 状态：设计定稿（2026-12-19 grilling 一轮按推荐确认；待所有者确认方案后实施）
- 日期：2026-12-19
- 关联：[Phase-11 方案](../../plans/phase-11-wysiwyg-writing-flow.md) ·
  [设计稿（下）UI 交互与收尾](01-ui-interaction.md) ·
  [Phase-10 设计稿](../phase-10/00-wysiwyg-editor.md) · [Phase-10 报告](../phase-10/report.md) ·
  [ADR-0013](../../adr/ADR-0013-rich-document-model-wysiwyg.md) ·
  [research/24](../../research/24-wysiwyg-editor-references.md) · [roadmap](../../roadmap/00-roadmap.md) ·
  [visual-baseline](../../ui/visual-baseline.md) · [layout-standards](../../ui/layout-standards.md)
- 何时读：实现/修改 Phase-11 所列 `aimio-richtext` 规则与 `aimio-app/src/richtext/` 交互、查找、剪贴板、
  表格横滚、复杂块面板之前

> 已确认口径（2026-12-19 grilling 一轮，所有者按推荐确认）：本轮定位「写作闭环 + 轻量体验」——补 Phase-10
> A5/A6 顺延缺口（结构编辑、块转换、块级输入规则、pending marks、编辑页查找/替换），加选区浮动工具栏、
> 斜杠命令、链接与行内公式就地编辑、表格基础修复、Markdown/TSV 剪贴板、代码块/callout/frontmatter 手感。
> 不做：行内定界符自动转换/自动配对、块拖拽/多选/属性面板、非 GFM 表格属性（合并/底色/列宽写回）、
> 系统富 HTML 剪贴板、HTML 块样式预览、图片缩放/独立题注、远程图编辑页加载/GIF、1MB 性能优化。
> 沿用 ADR-0013（富文档模型、未编辑块原字节保留、锁/翻译两态），不改模型形状、不新增依赖、不改 cpui。

## 1. 背景与现状事实

- Phase-10 已交付：富文档模型 `aimio-richtext`（`RichDoc`/`Block`/`BlockKind`/`RichText`/`Marks`/`InlineObject`、
  导入/导出/源区间补丁、快照撤销、`RichEditor` façade）、`aimio-app/src/richtext/` 编辑页（渲染/布局/
  输入/IME/格式/右键菜单/表格/复杂块源码框/图片/大文档降级）、锁与翻译门控。
- 源码确认的缺口（Phase-11 依据）：
  - `mutation::insert_text_in_work` 新文本固定 `Marks::default()`（键入丢样式）；`edit::toggle_format` /
    `set_link` 空选区返回 `EmptySelection`、跨叶返回 `Unsupported`（`command.rs` / `menu.rs` 对错误静默）；
    `RichEditor` 无 pending marks 状态。
  - `edit::split_block` 仅顶层/嵌套段落与标题、嵌套段尾拒绝；无列表续行/缩进/反缩进/退出；无引用/callout
    退出；无块类型转换/插入块规则 → 编辑页无法从零新建列表/标题/引用/代码/表格块。
  - 查找条 `editor/find_replace.rs`（`FindState`、`render_bar`、`matches`）只服务源码编辑器，快捷键门控
    `editor_visible` 在 Preview 布局拦掉编辑页；`EditKind::ReplaceAll` 已预留未用。
  - `geometry::selection_text_state` 复制只序列化行内对象源码，不输出 marks 与块前缀；表格逐格空行拼接；
    `menu.rs` 右键 Paste 在源码框会走 `editor.paste` 失败（IME pasted 路径才走 `source_insert`）。
  - `table_layout::compute_metrics` 丢弃 `preview::table::layout_widths` 返回的 `_scroll`，编辑页无横向偏移/
    裁剪；`navigate::move_vertical` 对表格按展示项顺序移动而非同列；单元格 `paste` 拒绝多行。
  - `command.rs` 的链接/语言/图片/公式面板是顶部固定输入条（非锚定浮层）；`menu.rs` 仅匹配行内
    `InlineObject::Image`（引用图 `ImageRef` 无入口）；行内公式是胶囊 + 右键面板（A7 口径偏差）。
  - `frontmatter` 仅只读摘要（`DisplayKind::Frontmatter`）；`callout` 头 `CalloutHead { raw }` 只读；
    代码块语言只能右键改、无复制按钮。
  - `third_party/cpui` 只暴露纯文本剪贴板（`ui.clipboard_text()` / `ui.copy_text()`）；浮层/弹出能力有
    `popup.rs::popover`、`floating_panel(at)`、`overlay_for(anchor, place)` 与应用层 `ui::menu_system`
    （`dropdown` / `context` / `open_at`），W3 前按官方优先核对后再定实现。
- 参考实现先例（[research/24](../../research/24-wysiwyg-editor-references.md) + 本轮只读调研）：ArcMD /
  quiet-md / plinth / Winc 的 Enter/Tab 结构规则、输入规则两段式撤销（plinth `InputRulePlan{raw,transform}`）、
  pending marks（quiet-md `pending_marks`）、查找/替换（quiet-md / plinth / Winc 分片上限，ArcMD KMP +
  替换后跳到插入文本之后）、浮动工具栏、斜杠菜单、行内公式编辑条/浮层、链接卡片、表格横滚等。Winc
  GPL-3.0 只读思路禁抄代码；ArcMD MIT 只参考规格不复制 Go 代码；plinth Apache-2.0 可参考须留声明；
  quiet-md MIT 学风格不搬代码。

## 2. 目标与非目标

- 目标：解锁编辑页做到「从零写一篇完整文档」：所有日常块可创建/转换、结构编辑手感完整、格式与键入不丢
  样式、可查找替换、可复制的 Markdown 能粘回成块、链接与行内公式可就地改、表格不裁切、代码块/callout/
  frontmatter 有顺手编辑入口；全部改动经 `aimio-richtext` 事务，未编辑顶层块字节不变。
- 非目标（同方案「不做」）：不改 ADR-0013 模型/保真/锁两态；不做行内定界符/自动配对、块拖拽/多选/属性
  面板、非 GFM 表格属性、系统富 HTML 剪贴板、HTML 样式预览、图片缩放、远程图/GIF、脚注/定义/Raw 可视化
  编辑、嵌套容器内斜杠/块转换、1MB 性能优化、统一渲染层、编辑页选区翻译；不新增外部依赖、不改 cpui。

## 3. 总体架构与改动面

```
crates/aimio-richtext/           零 UI 逻辑层（仅依赖 aimio-md）
├── flow.rs           新增：Enter / Shift+Enter / Tab / Shift+Tab / Backspace 结构规则（按上下文分派）
├── convert.rs        新增：块类型转换 set_block_kind、插入块 insert_block、带清理区的目标应用
├── rules.rs          新增：块级 Markdown 输入规则检测 + 全角映射（纯查询）
├── search.rs         新增：find_ranges（自源码查找迁入的单一算法）/ find / replace_match / replace_all
├── clipboard.rs      新增：选区 Markdown 切片（行内 marks/对象/整块/整表/单元格 TSV）
├── paste.rs          扩展：looks_structured_markdown + paste_markdown（import 解析片段 / TSV→Table）
├── source.rs         扩展：set_callout_head、set_inline_image(含 title)、set_inline_image_ref
├── edit.rs           扩展：insert_text_styled（文本样式 marks）、跨叶 toggle_format、apply_link、
│                     replace_range、insert_cell_break / insert_line_break、convert 带清理入口
├── mutation.rs       扩展：insert_text_in_work 接收文本样式 marks
├── history.rs        扩展：RichEditor.pending_marks / revision（内存态）+ 新 façade 方法
├── model.rs / import.rs / inline.rs / export.rs：CalloutKind 解析辅助、表格 <br> ↔ Break 往返
└── tests/            新增 phase11_structure.rs / search.rs / paste.rs / clipboard.rs；fuzz.rs 扩操作

crates/aimio-app/src/richtext/    UI 编辑组
├── input.rs          扩展：Enter(Shift)/Tab(Shift)/Backspace/字符输入路由、斜杠模式键盘优先、复制粘贴协调
├── command.rs        扩展：统一命令层（run_format/run_link/run_block_target/run_insert/run_slash_accept）
├── menu.rs           扩展：转换为/插入/粘贴为纯文本/编辑链接/提示块/代码语言与复制
├── toolbar.rs        新增：选区浮动工具栏（定位/翻转/按钮/激活态/转换下拉）
├── slash.rs          新增：斜杠菜单（触发/过滤/键盘/确认）
├── find.rs           新增：编辑页 FindEdit 状态 + 查找条 + 重算缓存 + 高亮/跳转协调
├── clipboard.rs      新增：复制/粘贴协调（Markdown/TSV 识别、回退、粘贴为纯文本）
├── geometry.rs       扩展：选区矩形、对象矩形、表格横滚换算、复制改走模型 clipboard
├── navigate.rs       扩展：表格方向键同列、对象选区/进入公式、列表缩进相关不需要（模型规则）
├── table_layout.rs / boxes.rs / paint_table.rs：宽表 scroll 标志、content_w、offset_x、视口裁剪
├── layout.rs / layout_inline.rs / paint.rs / layout_code.rs：命中高亮、表格偏移、语言 pill/复制按钮
│                     命中矩形、frontmatter 展开源码框、callout 头区域、对象锚定矩形
├── display.rs        扩展：frontmatter 展开态、callout 头元信息保留
├── mod.rs            状态字段、render 顺序（查找条/浮动条/斜杠/浮层）、rebuild
└── tests_phase11.rs  新增 Harness 行为/布局测试

crates/aimio-app/src/editor/find_replace.rs   查找条外壳抽共享（不改源码查找行为）
crates/aimio-app/src/shell/shortcuts.rs       查找/替换门控扩到编辑页；块转换快捷键
crates/aimio-i18n/locales/{zh-CN,en-US}/editor.ftl  新增键
```

- **模型形状不变**：不改 `BlockKind` / `RichText` / `Marks` / `InlineObject` 字段；`BlockKind::Image { source }`、
  `CalloutHead { raw }`、`MathBlock { tex }` 等沿用。新增的是规则/事务/辅助函数与 `RichEditor` 内存态
  （`pending_marks: Option<Marks>`、`revision: u64` 每次文档变化自增，用于 UI 缓存失效）。
- **UI 状态新增（`RichEditorState`）**：`find: find::FindEdit`、`slash: Option<slash::SlashMenu>`、
  `toolbar: toolbar::ToolbarState`（最近选区几何/下拉开关）、`math_edit` 扩为锚定浮层（含 anchor 矩形）、
  `image_edit` 扩为 Image / ImageRef 两型、`link_edit` 扩字段、`callout_edit: Option<command::CalloutEdit>`、
  `expanded_frontmatter: HashSet<BlockId>`、`table_hscroll: HashMap<BlockId, f32>`、`copied_code:
  Option<(BlockId, u64)>`（已复制定时）。`focus_reset` / `clear` 同步清理。
- **回归约束**：锁/翻译两态与门控不变；源码/分栏编辑器与 `App.editor` 投影链路不变；未编辑顶层块字节保留；
  每次 `sync_rich_to_app` 仍走 `bridge.rs`；既有测试全过；`aimio-richtext` 仍零 UI 依赖、无新外部依赖。

## 4. 模型与编辑规则（`aimio-richtext`）

### 4.1 结构编辑（`flow.rs`）

统一入口（纯函数规划，返回 `EditPlan`；`RichEditor` 提供 façade）：

- `flow::enter(doc, selection, shift: bool) -> Result<EditPlan, EditError>`（EditKind::Structure）
- `flow::tab(doc, selection, shift: bool) -> Result<EditPlan, EditError>`（EditKind::Structure；未命中返回 `Unsupported` 让 UI 走现有分支）
- `flow::backspace(doc, selection) -> Result<Option<EditPlan>, EditError>`（`None` = 未命中结构规则，UI 回落现有 `RichEditor::delete_backward`）

通用前提：有非空选区时，除表格 `Shift+Enter` 外先按 `delete_selection` 删除选区文本再执行下表（同一 `EditPlan`，
一步撤销）；空文档沿用现有建段/拆分规则。

**Enter 路由表**（`shift == false`；按光标所在叶的外层结构判定，最近者优先）：

| 上下文（文本叶） | 条件 | 行为 |
|---|---|---|
| 任意（`shift == true`） | 段落/标题/列表项首段/引用内段落/表格单元格 | 在光标处插入 `InlineObject::Break { hard: true }`（`insert_line_break`；标题内允许？不允许——标题是单行块，回退普通 Enter；表格单元格见 4.8 导出 `<br>`；代码块内 Shift+Enter 等同普通 Enter）；`EditKind::Structure` 不合并 |
| 表格单元格 | 非 Shift | 沿用现有 `table_enter`（同列下一行；末行插入新行） |
| 源码框（Math/HTML/Image/Frontmatter 展开） | — | 沿用现有 `source_insert("\n")` |
| 代码块 | — | 插入 `\n` + 当前行（光标所在行）前导空白（空格/Tab 原样重复；行首无缩进则无） |
| 列表项（`ListItem` 的首个段落子块） | 文本非空（光标处/选区删除后） | 在光标处拆分首段：前半留原项，新建同级 `ListItem`（同父 `List`，插于当前项之后）含后半文本首段（后半为空则空段落）；任务项新项 `checked: Some(false)`；有序列表编号由导出器按序生成；光标落新项首段 offset 0 |
| 列表项 | 首段文本为空且无子块 | 嵌套层级：先执行反缩进（4.1 Tab 规则）并把光标留在该项；顶层：退出列表——该项从 `List` 移除，`List` 在项位置拆为前后两段（空段删除），中间插入顶层空 `Paragraph`（光标段首）；若 `List` 因此为空则删除容器 |
| 列表项 | 首段为空且有子块 | 同「反缩进」处理（保留子块） |
| 引用 / callout / 脚注定义容器内段落（`Blockquote`/`FootnoteDefinition` 子块） | 非空（或非末段） | 在光标处拆分该段，后半成为容器内同级新 `Paragraph` 插于其后（段尾 → 新空段落子块，容器内续段）；光标新段 offset 0 |
| 引用 / callout / 脚注定义（顶层容器） | 最后一个子块为空段落 | 退出容器：删除空段；若容器因此无子块则删除容器；在容器之后插入顶层空 `Paragraph`（光标段首） |
| 顶层段落 / 标题 | — | 沿用 Phase-10 `split_block` 语义（段中拆分、段尾新空段、标题拆出新段恒为 `Paragraph`） |
| 嵌套在列表项内的引用容器 | — | 仅容器内续段/拆分；不退出（由外层列表项的空项/退格规则处理） |

**Tab / Shift+Tab 路由表**（先于 `split`/输入；UI 先调用 `flow::tab`，返回 `Unsupported` 再走现有代码/表格/源码框分支）：

| 上下文 | Tab | Shift+Tab |
|---|---|---|
| 列表项 | 非同级首项且所属 `List` 为顶层或嵌套：把当前 `ListItem` 移为前一同级 `ListItem` 的最后一个子块：若其末尾已有子 `List`（任意 ordered）则追加为该项，否则新建嵌套 `List { ordered: 与当前列表一致, start: Some(1) }` 追加；首项 no-op（仍返回 Ok 无变化？返回 `Unsupported` 由 UI 吞键） | 嵌套项：从子 `List` 移除，插入到父 `ListItem` 之后（成为父级同级项），子块保留；顶层项：退出列表 → 转顶层 `Paragraph`（文本保留、子块按顺序提升为段落之后的顶层块；空项移除并只提升子块）；若 `List` 空则删容器 |
| 代码块 | 无选区：光标处插 4 空格（沿用）；有跨行选区（同一代码块）：选区内每一行行首插 4 空格（含空行跳过），选区按插入量修正；`EditKind::Structure` 一步撤销 | 无选区：移除当前行前导最多 4 空格（优先 4 空格，其次 1 个 Tab）；跨行选区：每一行移除行首最多 4 空格/一个 Tab；行全为空则 no-op |
| 表格单元格 | 沿用 `table_step` | 沿用 `table_step` 反向 |
| 源码框 | 沿用插 4 空格 | 同左（或 no-op） |
| 其他文本叶（段落/标题/引用内段落/列表项内非首段） | no-op（不吞出文档结构；保持现有 Tab 被消费，不移动焦点） | no-op |

> 列表续行/缩进/反缩进仅作用于光标所在项（多列表项选区不批量缩进，登记为边界；Tab/Shift+Tab 在同列表内
> 只处理光标所在项）。缩进/反缩进后光标保持在该项首段同一字符偏移（clamp）。

**Backspace 路由（空选区优先结构规则，未命中返回 `None` 回落现有）**：

| 上下文 | 条件 | 行为 |
|---|---|---|
| 列表项首段 | `offset == 0`，嵌套层级 | 反缩进（同 Shift+Tab 嵌套规则） |
| 列表项首段 | `offset == 0`，顶层且非首项 | 并入前一同级项：当前项首段文本追加到前项**最后一个段落子块**末尾（无子块则追加到前项首段；前项为空则直接承接文本），当前项其余子块按顺序追加到前项 children 尾，移除当前项（列表类型保持） |
| 列表项首段 | `offset == 0`，顶层首项 | 退出列表为顶层 `Paragraph`：该项从列表移出，段落放在列表之前（若列表仍有后续项保留于列表；子块依次提升到段落之后作为顶层块） |
| 引用 / callout / 脚注定义内首段 | `offset == 0`，顶层容器 | 退出容器：该段成为顶层 `Paragraph` 放在容器之前；容器剩余子块保留于容器内（若容器无剩余子块则删容器；若为 callout 头仍保留在容器剩余里） |
| 任意块首 | 前一个顶层块为 `ThematicBreak` | 删除该分隔线（移除块；光标留在当前块首，源区间补丁由 sync 处理） |
| 其他 | — | 返回 `None`，UI 用现有 `delete_backward`（行内删字、跨叶合并、跨块删空块） |

备注：`delete_cross_leaf` 已能删除选区内完整顶层块（含分隔线/图片/公式等不可编辑块），选区删除不需新规则；
空段占位沿用 `sync.rs` 规则（空 `Paragraph` 不序列化，首次输入才写投影）；新列表项/段落占位在导出时按现有
`serialize_item`/空列表项规则往返（W0 用往返测试锁定，含空项 `children=[空 Paragraph]` 与 `children=[]` 两种
可编辑表示的选择——要求转换后新项必须有可编辑叶，采用「首段空 `Paragraph` 子块」形态）。

### 4.2 块类型转换与插入块（`convert.rs`）

```rust
pub enum BlockTarget { Paragraph, Heading(u8), BulletList, OrderedList, TaskList, Blockquote, CodeBlock }
pub enum InsertBlock { Table { cols: usize }, CodeBlock, MathBlock, Callout, ThematicBreak, Image }
```

- `set_block_kind(doc, selection, cleanup: Option<DocSelection>, target) -> Result<EditPlan, EditError>`：
  - **作用域**：选区（或空选区光标）覆盖的**顶层块区间**。选区在嵌套块内 → 取所属顶层块。
  - `cleanup`（斜杠/输入规则用）：在同一工作副本上先删除该行内选区（如 `/query` 或 marker 前缀，须位于
    被转换块内单叶），再执行转换；输出单个 `EditPlan`（`EditKind::Structure`，一步撤销）。
  - **支持源**：顶层 `Paragraph` / `Heading` / `List` / `Blockquote` / `CodeBlock`。其他顶层块
    （Table/MathBlock/Image/HtmlBlock/ThematicBreak/Frontmatter/FootnoteDefinition/Definition/Raw）返回
    `Unsupported("block kind cannot be converted")`。
  - **转换矩阵**（✓ = 支持；— = 返回 `Unsupported`，UI 禁用或提示）：

    | 源 \ 目标 | Paragraph | Heading(n) | Bullet/Ordered/Task | Blockquote | CodeBlock |
    |---|---|---|---|---|---|
    | Paragraph / Heading | ✓ 保留文本与 marks | ✓ 保留文本与 marks（n 夹 1..=6） | ✓ 每块一项：包进 `List`（无序 `ordered=false`；有序 `ordered=true, start=Some(1)`；任务 `checked=Some(false)`）；空段成空项 | ✓ 包成 `Blockquote { callout: None }` 单子段 | ✓ 文本保留、清空 marks/对象（含行内对象 → Unsupported）；行间换行保留 |
    | CodeBlock | ✓ 单段，`\n` 转 `Break{hard:true}`，plain marks | ✓ 单行才可；多行 → Unsupported | ✓ 每行一项（空行忽略；全空 → 一个空项） | ✓ 每行一个子段，包进引用 | ✓ 同值（no-op） |
    | List | ✓ 解散列表：每项首段成为顶层 `Paragraph`，项内后续子块（含嵌套列表）按序提升为顶层块；空项跳过文本成空段 | ✓ 同解散，每项首段成为 `Heading(n)`（空项成空段） | ✓ 列表类型互转：无序→有序改容器 `ordered=true, start=Some(1)`；有序→无序 `ordered=false, start=None`；任务：每项 `checked=Some(false)`（已有 `Some` 保留）；无序/有序→任务同；任务→无序 `checked=None`；任务→有序同有序 | ✓ 解散后包进一个 `Blockquote { callout: None }`：每项首段为子段，后续子块保留在引用内 | — |
    | Blockquote（含 callout） | ✓ 解散：子块按序提升为顶层块；callout 头丢弃（可撤销恢复） | ✓ 解散后子段落逐个转 `Heading(n)`；首块非段落原样提升 | ✓ 解散后子段落各成一项包成 `List`（同文本块→列表规则） | ✓ callout 头丢弃变普通引用（同值引用 no-op） | ✓ 子段落合并为代码行（子块仅段落；否则 Unsupported） |

  - **空段**：原块文本为空 → 转换后保留为空块（空标题/空代码/空段落均可序列化往返；空列表项按 4.1 占位）。
  - **多块选区**：逐块按上表转换；文本块 → 列表合并进同一个 `List` 容器（一个容器按序装多项）；文本块 →
    引用合并进同一个 `Blockquote` 多子段；其余逐块。`selection_after`：首块起点（光标可映射则保持原字符偏移，
    否则首块可编辑起点）。
  - **快捷键**：`mod-alt-0` 段落、`mod-alt-1..6` 标题 1~6（加入 `shell/shortcuts.rs` DEFS，可录制；W1 开工核对
    cpui 键位写法与 AltGr 冲突，冲突则改默认键位/留空并记实施记录）；列表/引用/代码块/提示块由输入规则、
    浮动工具栏转换下拉、斜杠菜单、右键菜单触发。
- `insert_block(doc, selection, block: InsertBlock) -> Result<EditPlan, EditError>`：
  - 位置：光标所在顶层块为**空 `Paragraph`** 且无选区 → 用新块替换该空段；否则在光标处把当前顶层文本块
    拆为前后段（光标前留原块、光标后成新 `Paragraph`），新块插在中间；当前块为非文本顶层块 → `Unsupported`。
  - 新块形态：
    - `Table { cols }`：`cols = 3` 默认；表单行 `align=[None; cols]`、表头空单元格、1 行空数据行；光标落表头首格；`EditKind::Structure`。
    - `CodeBlock`：`CodeBlock { lang: None }` 空文本；光标落 `Text, 0`（进入源码框）。
    - `MathBlock`：`MathBlock { tex: "" }`（导出 `$$` 空块往返）? — 采用非空最小占位 `tex: " "`? 见下注。
    - `Callout`：`Blockquote { callout: Some(CalloutHead::from_kind(CalloutKind::Note, None)) }` + 一个空段子块；光标空段。
    - `ThematicBreak`：分隔线块 + 其后插入空 `Paragraph`；光标新段（因分隔线无文本叶）。
    - `Image`：`Image { source: ... }` 图片 Markdown 源码占位（如 alt/空 url 模板，非空可序列化）；光标 `Text, 0`
      （源码框可直接改）。
  - `selection_after` 与上一致；多块插入（如分隔线）在同一 `EditPlan`。
  - 注：当前 `serialize_block` 对空 `MathBlock` 输出 `$$\n\n$$` 且非空；空 `CodeBlock` 输出围栏；空 `HtmlBlock`
    为空串被 `sync` 拒绝，因此**不提供** HTML 插入项。W0 用往返测试确认空公式/空代码块/空 callout 序列化与
    重导入一致（空块规范化往返已有部分测试，补新块形态）。

### 4.3 块级 Markdown 输入规则（`rules.rs`）

- 纯查询函数：`detect_block_rule(doc, caret: &DocPos) -> Option<BlockRule>`，`BlockRule { target: BlockTarget,
  marker: Range<usize> /* 待移除的当前叶字节范围 */ }`。由 UI 在文本输入事务（Typing / IME 提交）成功且
  `revision` 更新后调用；命中时再调用 `set_block_kind(doc, caret_selection, Some(cleanup = marker 选区),
  target)`。
- **检测前提**：光标所在叶是**顶层 `Paragraph`**（不在列表项/引用/callout/脚注/表格内）；该段落不含行内
  对象；`marker` 范围内的 runs 为 plain（无 bold/italic/code/link 等）；文档非空。`marker` 后面的剩余文本
  保留为转换后块的文本（如在 `hello` 前补 `# ` → 变成 `# hello` 标题；光标停在该行）。
- **触发形态**（规范化：先把全角字符按表映射为 ASCII 仅用于匹配与 marker 清理——实际文档里用户输入的是
  全角字符，转换时整个 marker 被移除，故不残留全角符号）：
  - 行首（允许 0~3 个半角空格前缀，前缀一并算 marker）：
    - `#`×1..6 + 空格 → `Heading(level)`
    - `- ` / `* ` / `+ ` → `BulletList`；`- [ ] ` / `- [x] ` / `- [X] ` / `[ ] ` / `[x] ` → `TaskList`
      （checked 由 x/空格 决定；模型用同一 `ListItem { checked }`，转换后新项 `checked: Some(false/true)`）
    - `1. ` / `1) ` / `N. ` / `N) `（N 为 1..=6 位阿拉伯数字，start=Some(N)）→ `OrderedList`
    - `> ` → `Blockquote`
  - 整段（去掉前导空格后全文匹配，触发按键为 Enter，由 UI 把 Enter 交给规则）：
    - ```` ``` ```` + 可选语言标识（字母/数字/`+`/`-`/`_`，无空格）→ 把该段替换为 `CodeBlock { lang }` 空代码块，
      光标落代码块 `Text, 0`（不再插入换行）；marker = 整段文本
    - `---` / `***` / `___`（≥3 个重复字符，允许其间空格）→ `ThematicBreak` 并新建/保留下方空段落；仅当
      该块不是文档首块时触发（避免与 YAML frontmatter 歧义）；marker = 整段文本
  - **全角映射**：`＃`→`#`、`＞`→`>`、`－`/`—`(U+2014)→`-`、`＊`→`*`、`＋`→`+`、`．`/`。`→`.`、`）`→`)`、
    全角方括号 / 方头括号→`[ ]`（任务）、全角数字 `０..９`→`0..9`、全角空格 `　`→空格；
    映射只用于识别与计算 marker 长度（全角字符 3 字节，range 用真实字节偏移）。
  - **不触发**：代码块 / 源码框（公式/HTML/图片/frontmatter 展开）/ 表格单元格 / 列表项 / 引用内 / 链接文本 /
    行内代码 mark / 行内对象；普通段落中含非前缀文本时只认行首 marker；输入 `/` 走斜杠菜单（4.9）不属规则。
- **两段撤销**：UI 输入字符时 `type_text`/`ime_commit` 已入历史（Typing 合并组 / Ime 独立步）；规则转换再
  通过 `set_block_kind(..., cleanup)` 记一个 `Structure` 步。第一次 Undo 退回「带前缀的段落」（撤销转换），
  第二次 Undo 退回前缀输入前（撤销 Typing）。斜杠不同（4.9 一步）。
- **不做的规则**：行内定界符（`**x**` 等）、`$$`→公式、`[!NOTE]`→callout、自动配对、智能标点（记 backlog）。

### 4.4 Pending marks 与键入继承

- `RichEditor` 新增 `pub pending_marks: Option<Marks>`（`Marks` 仅 5 个文本样式位有意义：bold/italic/delete/
  highlight/code；link/inline 恒 None）。`pending` 不参与 `History` 快照，不改变 `RichDoc` / `source` / dirty。
- **键入样式** `effective_marks(doc, caret, pending) -> Marks`：
  - `pending` 有值 → 用其 5 位文本样式；
  - 否则继承光标前一个字符所在 run 的 5 位文本样式（不含 link/inline）；光标 offset 0、空文档、前一字符是
    行内对象 → plain。
  - `edit::insert_text_styled(doc, selection, text, kind, marks: Option<&Marks>)`（`RichEditor::type_text` /
    `ime_commit` / `insert_text` 使用 `effective_marks`；`mutation::insert_text_in_work` 接收 `Marks` 写入新
    文本）；有选区先删选区后按删除后的光标计算继承（pending 优先）。空文档首个输入同样应用样式。
  - 粘贴（纯文本/Markdown）不继承 pending（清 pending）；`Ime` 提交使用同一规则，保持独立撤销步。
- **空选区格式**：`RichEditor::toggle_pending(mark)`：基准 = 现有 pending 或 `effective_marks` 光标处；
  切换该位；置 `Some(marks)`；不记历史、不改文档。`effective_marks_pub()` 供浮动工具栏/右键菜单激活态。
  非空选区 `toggle_format`：沿用现有 trim/混合归一，但扩展为**跨叶**（4.4 下方），成功后清 pending。
- **跨叶格式** `edit::toggle_format`（EditKind::Format）：
  - 选区可跨任意可编辑叶（顶层/嵌套段落/标题/表格单元格；跳过代码块叶与行内对象 run 本身）；
  - 先判定：选区覆盖的所有可应用 run 是否该 mark 全开 → 全开则全关，否则全开（混合归一）；
  - 每叶内对相交 offset 范围按现有规则（首尾空白外移、单行代码 mark 限制；对代码块叶跳过不报错）；
  - 若所有覆盖范围都不可应用（仅代码块/仅对象/仅空白）→ 返回 `Unsupported`（UI toast）；成功一个 `EditPlan`
    一步撤销、`selection` 保持原选区（clamp）。
- **清除时机（集中）**：
  - `RichEditor::set_selection`（任何显式移动/扩选，含点击、方向键、Home/End、全选）→ 清；
  - `undo` / `redo` / `reload` → 清；
  - `apply(plan)`：`EditKind::Typing | Deleting | Ime` 保留；`Structure | Format | Paste | ReplaceAll | Other` → 清；
  - UI：Esc、失焦（`focused == false`）、离开编辑页/切布局、外部重导入清会话 → 清。
  - 删除（Backspace/Delete，Deleting）保留 pending（连续退格后继续输入保持样式）；重新选中/点击清除。
- **突变**：`RichEditor.pending_marks` 与新 `revision: u64` 每次 apply/undo/redo/reload 自增（`rev()` 访问器）。

### 4.5 查找与替换（`search.rs`）

- `find_ranges(text: &str, query: &str) -> Vec<Range<usize>>`：把 `editor/find_replace.rs::matches` 的
  ASCII 大小写不敏感非重叠子串匹配迁入模型层（行为逐条保持一致；源码查找改调此函数）。查空串返回空；
  命中不重叠；窗口起点落字符边界（多字节安全）。
- `pub struct FindMatch { pub block: BlockId, pub path: PlacePath, pub range: Range<usize> }`
  `pub struct FindResults { pub matches: Vec<FindMatch>, pub truncated: bool }`
  `pub const FIND_MATCH_LIMIT: usize = 10_000;`
- `find(doc: &RichDoc, query: &str) -> FindResults`：按 `editable_leaves()` 的文档序逐叶：取叶文本，把
  `U+FFFC` 行内对象当分隔符——仅在由普通字符组成的连续片段上调用 `find_ranges`，命中偏移换算回叶偏移；
  不跨叶、不跨块/单元格。参与：段落/标题/列表项段落/引用内段落/代码块/表格单元格；不参与：源码框
  （MathBlock/HtmlBlock/Image/Frontmatter/Definition/Raw 本就不在 `editable_leaves`）、callout 头、脚注头、
  Definition。达到 `FIND_MATCH_LIMIT` 停止并置 `truncated = true`。
- **替换**：`replace_match(doc, selection, matched: &FindMatch, replacement: &str) -> Result<EditPlan, EditError>`
  校验叶存在、range 落在叶内、replacement 不含 `\n`/`\r`/`U+FFFC`；用 `replacement` 替换该范围，新文本
  继承命中起点 run 的 marks（5 位文本样式 + link；若起点为对象 run 不可能命中）；`EditKind::Other`（独立
  撤销步）；`selection_after = caret(替换文本末尾)`。
  `replace_all(doc, query, replacement) -> Result<EditPlan, EditError>`：query 空或 replacement 非法 → 拒绝；
  内部重新 `find`（不信任 UI 旧快照）；按文档逆序对每个命中执行同一替换（同叶多命中从后往前）；无命中 →
  `Unsupported("no matches")`；一次 `finish_plan`，`EditKind::ReplaceAll`（一步撤销、一次源补丁同步）；
  `selection_after = DocSelection::caret(doc_after.start_pos())`（UI 随后以 revision 变化重算并把当前命中
  定位到替换点之后的下一个）。`truncated` 时只替换已收集的 10,000 个命中（UI 在计数处显示 `+` 并提示）。
- `replace_all` 为空 replacement 时等价删除全部命中；命中文本跨 run 时新文本取起点 run marks（不分段保留）。
- **性能/缓存**：UI `FindEdit { open, replace_open, query, replacement, results: FindResults, current,
  searched_query: String, searched_revision: u64 }`；仅当 `query` 或 `editor.revision` 变化时重算 `find`；
  全部替换/当前替换后 revision 变化自动重算；`current` 在重算时 clamp 到 `matches.len()`（0 则清）。
- **高亮与跳转**：命中高亮由 `paint.rs` 按当前可见展示项绘制：渲染每个文本叶时按 `matches` 中对应
  `block/path` 的 range 画背景（全部命中淡色=主题 selection 或高亮低透明；当前命中 `HIGHLIGHT_CURRENT`
  `0xfab818` 实色，对齐源码查找）；不改变 layout 缓存（仅绘制期叠加）。跳转：用当前命中起点构造
  `DocPos` 调几何求 y（复用 caret 几何 vs 块 y），把滚动偏移调到命中可见（不改变编辑器 `selection`）；
  `current` 变化（Enter/Shift+Enter/按钮/替换后）触发一次即可；离屏估算块按块估算 y 滚动，进入视口后再
  真实排版。
- **UI 查找条**：把 `editor/find_replace.rs::render_bar` 抽为不持有 `App` 的共用视图（输入框/计数/上下按钮/
  展开替换/替换当前/全部替换/Esc 关闭），两个查找状态各自调用（源码查找外观与行为零回归）。编辑页查找条
  渲染在编辑区底部一行（与源码页同位置同布局，打开时占一行）。快捷键：`Find` / `Replace` 门控从
  `editor_visible` 扩为「`editor_visible(app)` 或 `is_editing_page()`」；触发时若编辑页（且无源码编辑器可见）
  打开 `rich_editor.find` 并聚焦查询框；Esc 关闭并 `refocus` 编辑器。i18n 复用现有键。
- **范围边界**：不匹配源码框文本；查找/替换不作用于 callout 头、脚注头、Definition、frontmatter；大小写
  敏感/全词/正则不在本轮（与源码查找共同顺延）。

### 4.6 剪贴板与粘贴（模型 `clipboard.rs` / `paste.rs` + UI `clipboard.rs`）

**复制**：`aimio_richtext::clipboard::selection_markdown(doc, selection) -> String`（UI 改调它，删除
`geometry.rs` 手写 `selected_markdown`/`object_markdown`）：

- 选区覆盖全文可编辑范围且文档完整 → 可直接返回 `doc.export()` 的文本（最高保真；可选优化）。
- 一般选区：按文档序收集覆盖的**顶层块**（含部分覆盖的首尾块）与表格单元格；相邻块以 `\n\n` 连接（同现有），
  同一列表内完整选中时由 `serialize_block` 输出列表 Markdown（`- `/`1. ` 前缀）；
  - **完整顶层块**（选区覆盖该块全部可编辑叶到边界，或选区直接覆盖整块源范围）→ `serialize_block(block, eol)`
    （标题 `#`、列表、引用 `> `、代码围栏、表格 GFM、公式/HTML/图片源码、分隔线 `---`、脚注定义、定义块；
    空 `Paragraph` 跳过）。
  - **部分顶层块**：
    - 段落/标题/列表项首段/引用内段落/表格单元格内文本 → `rich_text_slice_markdown(rich, from, to)`
    - 代码块部分 → 直接文本切片（plain）；
  - **标题/列表/引用前缀**：仅完整块/整项/整引用时输出；部分选中只输出行内片段；列表内跨多项部分选区：
    每项输出的行内文本按项前缀 `- `（仅当该项被完整选中？为可读性与「复制回来能成列表」：同一列表内被覆盖
    的每个项都输出项前缀 `- `/`1. `，即使项文本只选了一部分——设计定：列表项被选区覆盖即带项前缀，任务
    带 `[ ] `/`[x] `；嵌套子块/子列表完整覆盖时一并输出）；引用：被覆盖的引用内段落带 `> ` 前缀。
  - **表格**：整表完整选中 → `serialize_block` GFM 表；部分单元格（同一表内选区覆盖多格或整行）→ TSV
    （按被覆盖的行/列范围：行内 `\t` 连接，行间 `\n`；单元格用纯文本切片=去 marks/对象转可读源码）；仅
    单格内文本选区 → 该文本行内片段。
  - `rich_text_slice_markdown(rich, from, to, eol)`：切出子 `RichText`（runs 裁剪、字符边界对齐、完整包含
    的行内对象保留、部分覆盖的对象忽略），调用 `inline_markdown(&sub, eol)`（自带转义、HTML 标签回退）；
    单测覆盖 marks 组合/链接/对象/空白。
**粘贴解析**：

- `paste::looks_structured_markdown(text) -> bool`：规范化换行后多行，且满足任一：TSV 网格（≥2 行、每行
  ≥2 列、列数一致、含 `\t`）；ATX 标题行 / 列表项行（`- `/`* `/`+ `/`N. `）/ 引用行 `> ` / 围栏代码
  ````` / GFM 表（含 `---` 分隔行）行首出现且后面有内容。单行、普通多段纯文本（不含上述结构）→ false。
- `paste::paste_markdown(doc, selection, text) -> Result<EditPlan, EditError>`（`EditKind::Paste` 一步撤销）：
  - 位置检查：空文档，或光标/选区首端所在叶是**顶层 `Paragraph`/`Heading`**（或整选区覆盖顶层块区间）；
    在列表项/引用/callout/脚注/表格单元格/代码块/源码框 → `Unsupported`（UI 回退 `editor.paste` 纯文本）；
  - 删除选区（`delete_selection_in_work`）；结果光标处：若当前顶层块为空 `Paragraph` 且无选区残留 → 用解析块
    替换它；否则把当前块在光标处拆出尾部 `Paragraph`，解析块插在中间，尾部接在其后；
  - 解析：TSV 网格 → 构造 `Table`（首行表头，`align=None`，列数=最大列数，缺列补空，trim 行尾 `\r`）；
    Markdown → 调用 `import::import(text)`；若解析结果为空、只含单个 `Paragraph` 且无结构、或含 `Frontmatter` /
    仅 `Raw` → 返回 `Unsupported`（回退纯文本）；`Definition` 块随片段保留；
  - 新块重分配 `BlockId`（`alloc_id`），插入后规范化序列化；相邻未改顶层块字节保留（`sync` 补丁）；
  - `selection_after` = 片段末尾块末尾（贴完后光标在贴入内容末尾；片段为表格/图等源码块 → 末尾可编辑叶）；
  - 片段内多块间用 `\n\n` 分隔；与当前块之间同 `resync` 规则。
- **UI 协调**：IME `pasted()` 与右键 Paste → 若 `looks_structured_markdown` 先试 `paste_markdown`，失败回退
  现有 `paste_text`；菜单「粘贴为纯文本」强制 `paste_text`；当前在源码框时右键 Paste 改走 `source_insert`
  （修 bug）。复制/剪切改调模型 `selection_markdown`（剪切仍删除选区）。`menu_clipboard` 保持只在菜单打开帧
  读一次系统剪贴板（P-049）。

### 4.7 复杂块：callout / frontmatter / 代码块 / 行内对象

- **Callout 头**：
  - 新 `callout.rs`（或 model.rs 小模块）：`pub enum CalloutKind { Note, Tip, Important, Warning, Caution }`
    （`as_str`/`parse`，大小写不敏感，与 import 的 5 种一致）；`parse_head(raw) -> Option<(CalloutKind,
    Option<String> title)>`；`format_head(kind, title) -> String`（`[!TYPE]` 或 `[!TYPE] 标题`，标题 trim、禁
    换行）。
  - `edit::set_callout_head(doc, block_id, head: Option<(CalloutKind, Option<&str>)>) -> EditPlan`：块必须是
    `Blockquote`；`Some` → `callout = Some(CalloutHead { raw: format_head(...) })`；`None` → `callout = None`；
    未编辑的 callout 不改写（raw 保留）。`EditKind::Structure`。
  - UI：callout 头命中（卡片头行）点击或右键「编辑提示块…」→ 面板（顶部条/浮层）：类型选择（5 项 + 无）+
    标题输入 + 应用/取消；应用成功一步撤销；普通引用可从头区域/右键转为提示块（类型菜单）。
- **Frontmatter 展开**：
  - `display.rs` 对 `BlockKind::Frontmatter`：默认仍生成只读摘要 `DisplayKind::Frontmatter`（折叠箭头）；
    `collect_display` 接收展开集合（或 `RichEditorState` 在 `rebuild` 后按 `expanded_frontmatter` 把对应
    `DisplayBlock` 的 kind 替换为 `DisplayKind::Source(SourceKind::Frontmatter)` 并保留摘要行信息）；展开时
    画源码框（复用 `layout_source`/源码框输入路径 `is_source` + `edit_source_block`）。
  - 交互：点击摘要行/箭头切换 `expanded_frontmatter`（仅 UI 态，`rebuild()` 刷新；光标可落源码框）；源码框
    文本 = `raw`（含 `---` 行）；空 `raw` 被 `set_source_block`/`sync` 拒绝（保持原值）；非法 YAML 只原样
    显示摘要/源码，不重新解析、不丢内容。`source_text_mut` 已包含 `Frontmatter`。
- **代码块**：
  - 自动缩进/多行 Tab 属 4.1；标题栏：布局记录语言 pill 矩形（`boxes.rs` 或 `CodeBox`）与右侧复制按钮
    矩形；点击 pill → 打开现有语言面板（预填当前语言，`lang_edit`）；点击复制按钮 → `ui.copy_text` 代码文本
    （`block.text.text`，纯文本），状态 `copied_code = Some((id, now_ms))`，按钮图标/提示 1.2s 内显示已复制
    （重绘定时用 `ui.request_repaint_after` 或沿用现有闪烁节奏，简化：`copied_code` 存自增帧时间戳，渲染时
    < 1200ms 显示 Check 图标/tooltip；措辞见 i18n）。
  - 右键菜单保留语言项，加「复制代码」。
- **行内图片 / 引用图**：
  - `edit::set_inline_image` 签名扩 `title: Option<&str>`（或新增 `set_inline_image_full`，保留旧名转发）；新
    `source::set_inline_image_ref(doc, pos, identifier, label: Option<&str>, alt)`；`set_inline_math` 不变。
  - UI：`ImageEdit` 扩 `kind: Image | ImageRef`；右键 `EditImage` 匹配 `InlineObject::Image` 与
    `ImageRef`；点击胶囊/对象选区 Enter 打开面板（复用顶部条或锚定浮层，字段：图片=alt/url/title；引用图=
    标识/label/alt）；应用失败 toast。
- **行内公式就地浮层**：
  - 触发：点击公式胶囊；或选区恰覆盖单个公式对象（方向键移到对象时选区即覆盖 U+FFFC）按 Enter；右键
    「编辑公式」仍可用。`math_edit` 扩 `anchor: (x, y, w, h)`（由对象几何计算，新增 `geometry::object_rect`
    或布局返回对象矩形）与 `live_preview`。
  - 浮层：锚定胶囊下方（放不下翻上方，水平 clamp）的卡片：TeX 单行输入（autofocus）+ 下方实时渲染预览
    （复用 `PreviewCaches::math` / `MathCache`，按当前 tex 记忆，渲染失败显示错误/保留上次成功预览）；按钮
    应用/取消。Enter 应用 → `set_inline_math` 一步撤销；Esc 取消；空 TeX 拒绝；外部点击/失焦按取消处理
    （避免误提交）。实现前核对 cpui `popover`/`floating_panel`/`overlay_for`；若浮层机制不成立，退化为
    现有顶部输入条 + 实时预览一行并在实施记录/报告登记形态差异（不静默）。
  - **不在 W4 改模型**：行内公式仍是 `InlineObject::Math(tex)` 原子对象（A7 的口径偏差本轮以「点选就地
    编辑」收口）。

> 续篇：[设计稿（下）UI 交互规格、性能边界、测试计划与风险](01-ui-interaction.md)。

### 4.8 表格修复

- **宽表横向滚动**：
  - `table_layout::compute_metrics` 保留 `preview::table::layout_widths` 的 scroll 返回：`TableMetrics` 增
    `scrollable: bool`、`content_w: f32`、`viewport_w: f32`（`viewport_w = 正文列宽`）；`boxes::TableBox`
    增 `scrollable`、`offset_x`、`viewport_w`。`RichEditorState.table_hscroll: HashMap<BlockId, f32>` 存每表
    偏移（按表自身 `own_id`，同引用多表独立；表消失/切文档 `retain`/`clear`）。布局/绘制时
    `offset = clamp(stored, 0, (content_w - viewport_w).max(0))`（不可滚时 0）。
  - 绘制：`paint_table` 把列 x 减 offset，仅绘制落在表格视口 `[x, x+viewport_w]` 内的内容并裁剪（W3 前
    核对 cpui painter 裁剪 API；无裁剪则按列范围跳过并手动截断到视口矩形绘制，背景/网格/文本同裁剪）；
    表底绘制细水平滚动条（轨道 + 滑块；规格/颜色走主题 token 对齐预览宽表滚动条；可滚动时显示；拖动
    滑块按比例改 offset）。
  - 命中/光标/选区/菜单锚点：`geometry::hit_pos` 表格分支先判点是否在视口内，列 x 用偏移换算；`caret_geom_state`
    /选择矩形/`current_table_cell` 同偏移；`navigate` 表格水平移动保持可见（光标进入视口外列时自动调偏移
    ——键盘左右/表格内上下列时最小对齐）；正文列宽变化时 offset clamp。
  - 输入：横向滚动只在指针位于表格矩形内消费：Shift + 纵向滚轮 → offset ±；cpui 若暴露横向 delta 直接用；
    拖滚动条滑块；不改变页面纵向滚动偏移。W3 前核对 `ui.input()` 滚轮字段。
- **方向键同列上下**：`navigate::move_vertical` 开头判断光标/选区端点所在单元格
  （`geometry::current_table_cell`）：若是 → 同列 `row ± 1`（含表头 row 0）；目标格 `offset = min(当前
  offset, 目标文本 len)`、字符边界对齐；无 Shift 时 anchor=caret=目标位置；Shift 时 anchor 保留、caret 到
  目标格（形成跨格选区，现有 `delete_cross_leaf`/复制支持）；表头再上 → 表格前一个可编辑叶末尾（文档首则
  表格首格？定义：跳到表格前一个可编辑叶末尾；没有则到本文档首格）；末行再下 → 表格后下一个可编辑叶开头
  （没有则末格末尾）。`preferred_x` 清空。
- **`Shift+Enter` 硬换行 / 表格 `<br>` 往返**：
  - 段落/引用内段落/列表项首段：`insert_line_break` 插 `InlineObject::Break { hard: true }`（现有导出
    `  \n`，已有折行/往返测试）；标题内不支持（回退普通 Enter）。
  - 表格单元格：`flow::enter(shift=true)` 插 `Break`；导出 `inline.rs::write_object` 在 `table_cell` 上下文
    对 `Break` 输出 `<br>`（而非 `  \n`）；导入 `import.rs::append_inline` 对 HTML 内联节点 `trim` 后
    大小写不敏感等于 `<br>` / `<br/>` / `<br />` → 生成 `InlineObject::Break { hard: true }`（非 RawHtml）。
    往返测试：单元格含 Break → `serialize_table` → 重导入 `RichText` 等值；预览/编辑页表格内 Break 的折行
    与行高由现有硬换行布局处理（W3 探针实测）。
  - 探针失败预案：若 `<br>` 往返/预览/编辑页折行任一不成立，单元格 Shift+Enter 降级为不做并在报告登记
    已知边界（段落硬换行不受影响）。
- **不做**：合并单元格、底色、列宽拖拽写回、表格区域粘贴铺开（TSV 贴入普通段落生成表格见 4.6）。

### 4.9 链接与行内对象（模型 `edit.rs`/`source.rs` + UI `command.rs`）

- **链接命令** `edit::apply_link(doc, selection, text: Option<&str>, url: Option<&str>, title: Option<&str>)
  -> Result<EditPlan, EditError>`（一处实现，面板/快捷键/右键共用）：
  - 选区非空：必须单叶、非代码块、不跨行内对象（跨叶/跨对象/表格跨格 → `Unsupported`）；`text` Some 且
    与选中文本不同 → 用 `text` 替换选区文本（继承原选区首字符 run 的文本样式，不含 link）；随后 `url` 非空
    → 给该段文本设 `link = Some(Inline { url, title })`（title 空白视为 None）；`url` 空/None → 清除 link
    （移除链接，保留文字）；首尾空白仍按现有 `set_link` 外移/校验，空白选区/仅空白 → Unsupported。
  - 空选区且光标位于 link run 内（含 start/end 边界）：编辑该整段 link run：`text` 改文字、`url` 空=移除
    link 保留文字、`url` 改=更新 URL/title；引用链接 `LinkTarget::Ref`：显示文字+标识，`url` 非空提交转
    Inline（title 可带），`url` 空移除 link，文字可改。
  - 空选区且不在链接内且 `text` 非空：在光标处插入 `text` 并设 link（插入文本样式用当前键入继承/plain，
    应用 link；一次 `EditPlan`，`EditKind::Format` 不合并；`text` 空 → Unsupported）；插入后光标落链接文本尾。
  - `selection_after`：非空选区编辑保持原选区（clamp）；新建落插入文本尾。
- **UI 链接面板** `LinkEdit { text, url, title, mode: NewSelected | NewAtCaret | EditExisting, ref_target:
  Option<String>, focus }`：
  - 打开（Ctrl+K / 右键 / 浮动条）：预填规则同上（从选区首 run/光标处 link run 读取）；面板三字段 + 应用 +
    移除链接（仅已有链接）+ 取消；列表字段（文字可空仅已有链接/新建? 新建文字必填，空提交提示不关闭? 简单：
    新建且文字空时给 placeholder 校验并保持面板，不应用）；Enter 提交 / Esc 取消 + refocus；失败 toast
    （i18n `richtext-edit-unsupported` / 链接专属文案）。
  - 保留现有顶部条样式（三字段一行或两行）；W4 可改锚定浮层（与公式浮层共用机制），不强制。
- **行内对象统一入口**：见 4.7（图片/引用图面板与公式浮层）。
