# aimio-richtext

所见即所得富文档模型、Markdown 往返编解码、编辑事务与撤销历史（Phase-10；零 UI、零网络）。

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
  自动退回 HTML 标签 `<strong>`/`<em>`/`<del>`/`<mark>`（导入侧还原为 marks）。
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
- **撤销/重做与 façade**（`history.rs`）：`History` 整文档快照历史（上限 100 步 / 256 MB 近似字节
  预算），连续 `Typing`/`Deleting` 按 kind + group + 选区相接合并，`break_group` 断组，IME 提交独立
  一步；undo/redo 同时恢复 `doc`、`source` 投影与选区。`RichEditor` 提供类型/删除（含跨块退格/Delete
  合并）/IME/拆分（含段尾/空段）/格式/勾选/粘贴/链接/选区/导出/重载（`reload` 清历史）；所有修改统一经
  `apply(EditPlan)` 落位。
- **不变量**（`invariants.rs`）：`check_invariants(doc)` 检查 BlockId 唯一、runs 在界内且不重叠、
  runs 连续合并且覆盖全文、行内对象仅单字符 U+FFFC、代码块文本无 marks、表格列数一致、
  `source` 范围不重叠等；debug 构建下 `finish_plan` 自动运行。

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
- `tests/fuzz.rs`：确定性伪随机编辑（4 个种子文档 × 90 步，12 类操作含随机段尾/空段拆分与粘贴），
  每步校验不变量、导出→重导入语义哈希一致、单步 undo→redo 精确还原、全部 undo→redo 精确还原且历史
  步数有界。
- `tests/structure.rs`：W3 规则——段尾/标题尾/文末/空文档拆分与空段输入、跨块退格合并与空段删除、
  单/多行粘贴（硬换行/空行分段/跨块替换/空文档/代码块/拒绝形式）、链接设置/清除/叠加与拒绝。
- `tests/w4.rs`：W4 规则——表格行/列/对齐操作与拒绝、源码框编辑保邻块/撤销、代码块语言、行内图片/
  公式对象编辑与拒绝（均校验不变量 + 导出重导入语义往返）。

## 依赖边界

只依赖 workspace 内 `aimio-md`（markdown-rs AST）；零 UI、零网络、无新外部依赖。W2 起已接入
`aimio-app`（根 `Cargo.toml` 的 `[workspace.dependencies]` 已登记 `aimio-richtext`）。设计见
`docs/design/specs/phase-10/00-wysiwyg-editor.md` 与 ADR-0013。
