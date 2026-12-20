# aimio-richtext

> 迁移期门面（Phase-12 M1，2026-12-21）：实现已迁入 `aimio-markdown::document`，本 crate 仅重导出；
> 调用方改经 `aimio-markdown` 后删除门面（ADR-0015）。

所见即所得富文档模型、Markdown 往返编解码、编辑事务与撤销历史（Phase-10；Phase-11 W0 模型规则与事务；零 UI、零网络）。

## 用途

- **富文档模型**（`model.rs` / `text.rs`）：顶层块 + 扁平 `RichText { text, runs }`（runs 携带 `Marks`：
  粗体/斜体/删除线/高亮/行内代码/链接/行内对象）；行内对象（公式/图片/引用图/脚注引用/内联 HTML/
  换行）占一个 `U+FFFC` 字符；块有稳定 `BlockId`、原文范围与语义哈希。`PlacePath` 定位块文本 /
  表格单元格 / 嵌套子块；`DocPos` / `DocSelection` 按模型文档序比较。
- **导入**（`import.rs`）：复用 `aimio-md`/markdown-rs 的 AST 与原文字节范围，不自建第二解析器；
  覆盖标题/段落/列表/任务/引用/callout/代码围栏/GFM 表格/公式/Mermaid（代码块 lang）/HTML/脚注/
  引用定义/frontmatter/分隔线；callout 按预览同口径保留头原文；HTML 格式标签
  （`<strong>`/`<em>`/`<del>`/`<mark>` 等）配对导入为 marks，未配对保留为 `RawHtml`。
- **导出与源区间补丁**（`export.rs` / `inline.rs`）：未编辑顶层块不重序列化（导出即文件投影
  `source`，字节一致）；编辑过的顶层块规范化重序列化，经源区间补丁写回，其余字节不变；支持拆分为
  多个新块（默认块分隔 `eol + eol`）。序列化失败/为空时拒绝并保持文档不变。行内 marks 用栈式
  定界符（外层→内层 Link→Highlight→Italic→Bold→Delete）；若 CommonMark 侧翼/转义边界下不往返，
  自动退回 HTML 标签 `<strong>`/`<em>`/`<del>`/`<mark>`（导入侧还原为 marks）。硬换行 `Break` 在表格
  单元格/段落行首/段尾/相邻位置输出 `<br>`（普通行中仍为 `  \n`），独立 `<br>` 块导入为仅含 `Break`
  的段落，保证导出→重导入语义一致。
- **编辑事务**（`edit.rs` / `mutation.rs` / `sync.rs` / `paste.rs` / `table.rs` / `source.rs`）：
  纯函数规划 `insert_text` / `delete_selection` / `split_block` / `toggle_format` / `toggle_task` /
  `paste` / `set_link` / `edit_table` / `set_source_block` / `set_code_language` / `set_inline_image` /
  `set_inline_math` 输出 `EditPlan { kind, patches, selection_after, doc_after }`；非法位置/范围/不支持
  结构返回 `EditError` 且不改文档。规划先克隆模型修改，再按顶层块 diff 仅重序列化受影响区段并刷新源
  范围与 `origin_hash`，其余顶层块原字节保留。W1/W3/W4 支持：
  - 段内插入/删除（多行插入仅代码块允许；空文档自动建段落；空段落删除后剪枝、可再输入复活）；
  - 段落/标题中间拆分与段尾/空段回车新建空段落（空文档建两个空段占位；嵌套段尾暂拒绝）、顶层
    段落/标题间跨块删除与退格/Delete 合并、同表格跨单元格删除；
  - 加粗/斜体/删除线/高亮/行内代码切换（混合选区归一、首尾空白 trim、不可序列化时拒绝）与链接设置/清除；
  - 任务勾选（空任务项无子块时降级为普通列表项以免往返丢勾选态）；
  - 纯文本粘贴：单换行转硬换行 `Break`（占位对象）、空行分段、代码块保留原始换行、标题多行与嵌套
    多段拒绝；编辑期顶层空段不序列化（`sync` 空 source 锚点，首次输入才插入投影，`semantic_hash` 忽略）；
  - W4：表格行/列增删与列对齐（`TableEdit`，表头/末列不可删）、源码框块整体替换（公式/HTML 等）、
    代码块围栏语言、行内图片 `url`/`alt` 与行内公式 TeX 修改（保留 title；空值/类型不符拒绝）。
  - Phase-11 W0 增补：`edit/{mod,ops}.rs` 跨叶格式切换、带 marks 插入、`insert_line_break`/
    `insert_cell_break`、完整链接命令 `apply_link`（选区改/设/清链接、光标在链接内编辑/移除、光标处
    新建）、`set_inline_image_full`/`set_inline_image_ref`/`set_callout_head`；`source.rs` 保留旧
    `set_inline_image` 签名；`set_source_block` 对空 frontmatter raw（trim 后为空）返回 `InvalidText` 保持原值。
    W4 接入：UI 剪贴板复制/粘贴调 `selection_markdown`/`looks_structured_markdown`/`paste_markdown`，源码框
    （公式/HTML/图片/frontmatter）编辑走 `edit_source_block`；非法 YAML 仅按 raw 原样保留不重解析。
- **结构编辑与块转换**（`flow/{mod,list,code,backspace}.rs` / `convert/{mod,apply}.rs` / `rules.rs` /
  `callout.rs`）：`flow::enter`/`tab`/`backspace` 与 `flow::enter(shift=true)` 实现列表项续行/缩进/
  反缩进/合并/退出、引用续段/退出、代码块自动缩进/多行 Tab、任务列表项续行、段内/单元格 `Break` 插入。
  `convert::set_block_kind`/`set_block_kind_with` 做顶层多块一步转换（段落/标题/列表/任务/引用/代码块
  矩阵、相邻同类合并、可选 `cleanup` 前缀删除与 caret 映射），`insert_block` 支持表格/代码块/公式/
  callout/分隔线/图片插入；`rules::detect_block_rule` + `apply_block_rule` 检测半角与全角前缀（标题/
  列表/任务/引用/围栏代码块/分隔线）并一步清理转换；`callout.rs` 负责 5 类 callout 头的解析/序列化。
- **查找替换与选区切片**（`search.rs` / `clipboard.rs`）：`find`/`find_ranges` 扫描可编辑叶（跳过源码框
  与行内对象分段、不跨叶/单元格，上限 `FIND_MATCH_LIMIT=10_000` 并标记截断），`replace_match` 为独立
  撤销步、`replace_all` 逆序批量替换并产出单个 `EditPlan`（`EditKind::ReplaceAll`）；`selection_markdown`/
  `rich_text_slice_markdown` 对完整顶层块走 `serialize_block`，部分选区输出行内片段/列表项前缀/引用
  `> ` 前缀，跨表格格输出 TSV/整表 GFM。
- **结构化粘贴**（`paste.rs`）：`looks_structured_markdown` 提供保守检测（表格/围栏/列表/引用等），
  `paste_markdown` 接受 Markdown 片段（含 GFM 表格、公式、定义、行内 marks/对象）与 TSV（缺列补齐），
  对顶层文本块执行选区/空段拆分替换并保留邻块字节；拒绝空/纯文本/仅段落/Frontmatter/仅 Raw 等，
  失败时由 UI 回退普通粘贴。
- **撤销/重做与 façade**（`history/{mod,phase11}.rs`）：`History` 整文档快照历史（上限 100 步 / 256 MB
  近似字节预算），连续 `Typing`/`Deleting` 按 kind + group + 选区相接合并，`break_group` 断组，IME
  提交独立一步；undo/redo 同时恢复 `doc`、`source` 投影与选区。`RichEditor` 提供类型/删除（含跨块
  退格/Delete 合并）/IME/拆分（含段尾/空段）/格式/勾选/粘贴/链接/选区/导出/重载（`reload` 清历史），
  以及 Phase-11 façade（`enter`/`tab`/`backspace`/`set_block_kind`/`insert_block`/`apply_link`/
  `set_callout_head`/`set_inline_image_full`/`set_inline_image_ref`/`paste_markdown`/`replace_match`/
  `replace_all`）；`pending_marks` 在光标处切换并以当前样式输入，`revision` 随每次 apply/undo/redo
  递增供 UI 失效缓存；所有修改统一经 `apply(EditPlan)` 落位。
- **不变量**（`invariants.rs`）：`check_invariants(doc)` 检查 BlockId 唯一、runs 在界内且不重叠、
  runs 连续合并且覆盖全文（行内对象各占独立 run，相邻同类型对象不合并）、行内对象仅单字符 U+FFFC、
  代码块文本无 marks、表格列数一致、`source` 范围不重叠等；debug 构建下 `finish_plan` 自动运行。

## 用法

```rust
use aimio_richtext::{History, RichEditor, import};

let mut doc = import("# 标题\n\n正文 **粗体**\n").unwrap();
assert_eq!(doc.export(), "# 标题\n\n正文 **粗体**\n");
doc.edit_block(1, |block| block.text = aimio_richtext::RichText::plain("改后的正文")).unwrap();
assert_eq!(doc.export(), "# 标题\n\n改后的正文\n");

let mut editor = RichEditor::from_source("正文\n").unwrap();
editor.type_text("新").unwrap();
assert_eq!(editor.export(), "新正文\n");
assert!(editor.undo());
assert_eq!(editor.export(), "正文\n");
```

## 测试

```bash
cargo test -p aimio-richtext
```

- `tests/roundtrip.rs`：语料往返保真（16 组未编辑字节一致）、逐块规范化序列化/语义等价、源区间补丁、
  CRLF、转义/围栏/表格/公式/空块/字符引用空白等边界。
- `tests/edit.rs`：不变量、连续输入/删除合并、IME/断组、拆分/跨块删除/邻块字节保留、清空剪枝与
  复活、格式切换与 256 组 marks 组合往返、HTML 标签导入与回退、表格编辑/任务勾选、非法编辑拒绝、
  重载清历史、100 步上限。
- `tests/fuzz.rs`：确定性伪随机编辑（4 个种子文档 × 90 步、21 类操作：既有插入/删除/拆分/格式/
  粘贴/任务之外，含 Enter/Tab/Backspace 结构规则、块转换、插入块、结构化 Markdown/TSV 粘贴、
  替换当前/全部替换），每步校验不变量、导出→重导入语义哈希一致、单步 undo→redo 精确还原、
  全部 undo→redo 精确还原且历史步数有界。
- `tests/structure.rs`：W3 规则——段尾/标题尾/文末/空文档拆分与空段输入、跨块退格合并与空段删除、
  单/多行粘贴（硬换行/空行分段/跨块替换/空文档/代码块/拒绝形式）、链接设置/清除/叠加与拒绝。
- `tests/w4.rs`：W4 规则——表格行/列/对齐操作与拒绝、源码框编辑保邻块/撤销、代码块语言、行内图片/
  公式对象编辑与拒绝（均校验不变量 + 导出重导入语义往返）。
- `tests/phase11_structure.rs`：Phase-11 W0 结构矩阵——Enter/Tab/Backspace 列表/引用/代码块/任务规则、
  块转换与插入矩阵（含 cleanup 与多块一步撤销）、输入规则全角映射与两段撤销、pending marks/继承、
  跨叶格式、链接命令、callout 头与行内对象编辑、`<br>`（含段首/段尾/相邻/独立段落）往返。
- `tests/phase11_search.rs`：查找（不跨叶/对象/源码框、大小写不敏感、上限截断）与替换（独立撤销步、
  全部替换一步 `EditKind::ReplaceAll`、保留 marks 与拒绝）。
- `tests/phase11_paste.rs`：结构化检测保守性、Markdown/TSV 粘贴保真（空文档/空段/拆分替换/邻块
  字节保留/缺列补齐/一步撤销）与非结构化拒绝。
- `tests/phase11_clipboard.rs`：选区 Markdown 切片（marks/对象/列表项/引用/callout/代码块/公式/
  分隔线、表格单格/同行/同列/整表 GFM 与 TSV）及往返。

## 依赖边界

只依赖 workspace 内 `aimio-md`（markdown-rs AST）；零 UI、零网络、无新外部依赖。W2 起已接入
`aimio-app`（根 `Cargo.toml` 的 `[workspace.dependencies]` 已登记 `aimio-richtext`）；Phase-11 W0
模型层已就绪，W1 起由 `aimio-app` 接线 UI。设计见
`docs/design/specs/phase-10/00-wysiwyg-editor.md`、`docs/design/specs/phase-11/00-wysiwyg-writing-flow.md`
与 ADR-0013。
