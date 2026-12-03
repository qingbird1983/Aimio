# P-002-markdown-rs-解析行为与偏移语义

- 日期：2026-12-04（Q-003 轮）
- 环境：`markdown`（wooorm/markdown-rs）1.0.0 / Rust stable 1.100 / Windows

## 坑 1：解析库在特定输入上 panic

- 现象：`markdown::to_mdast` 遇到 `"a\n===\n---\nb\n==="` 直接 panic（wooorm/markdown-rs#275）。
  文档来自外部，不拦截就是进程崩溃。
- 根因：1.0.0 已知缺陷，未发布修复版。
- 修复：`loommd-md` 的 `Document::parse` 用 `catch_unwind` 包住调用，panic 转
  `ParseError::Panic`（`crates/loommd-md/src/lib.rs`）。gpui-kit 内部同样防护（并降级为纯文本）。
- 预防：测试 `parser_panic_becomes_error` 固化该输入；任何新增的解析入口都必须走同一个包裹函数，
  不得直接调 `markdown::to_mdast`。

## 坑 2：offset 是字节偏移，文档措辞易误读

- 现象：`unist::Point::offset` 文档写"0-indexed integer representing a **character**"，
  但实际是**字节偏移**；`column` 才是字符计数。
- 根因：markdown-rs 内部 tokenizer 按字节索引推进。
- 修复：`loommd-md` 直接把 `position.start.offset..position.end.offset` 当字节范围用，
  并在 `clamp()` 里把范围收进原文、强制落在 UTF-8 字符边界。
- 预防：测试 `multibyte_offsets_are_byte_based`（中文 + emoji）与
  `every_node_range_slices_back_to_source`（整树每个节点切片回原文）锁死语义；
  Q-004 的块哈希键与 Q-007 的对照视图都按**字节偏移**取原文，不要按字符数换算。

## 坑 3：TableCell 范围含管道符，Code 的 value 无尾换行

- 现象：表格单元格的 `position` 覆盖源码区域而非纯内容——非行末单元格是 `"| 列一 "`
  （含前导管道、内容与尾随空格），行末单元格是 `"| 列二 |"`（还含尾部管道）；
  围栏代码块的 `value` 是 `"fn main() {}"`，不带结尾换行。
- 根因：mdast 的 position 是"源码区域"，单元格含分隔符；代码内容按构造规范去掉首尾换行。
- 修复：需要纯内容范围时取单元格内的 `Text` 子节点（`loommd-md` 测试
  `gfm_table_alignment_and_shape`、`loommd-translate` 测试 `splits_into_leaf_blocks_in_source_order` 已锁）。
- 预防：任何"取块内容"的逻辑都别假设 `slice(node)` 等于可见文字——先看节点种类，
  行内样式段的可见文字在 `Text`/`InlineCode` 子节点里；Q-004 的哈希键按源码切片算，
  单元格键因此包含管道符（同一表格里内容相同、位置不同的单元格键不同——可接受，保守失效）。

## 坑 4：clippy 默认 deny 反序 range 字面量

- 现象：测试里写 `clamp(3..1, ..)` 被 `clippy::reversed_empty_ranges`（默认 deny）拦下。
- 修复：改用 `Range { start: 3, end: 1 }` 构造，语义相同但不触发 lint。
- 预防：`cargo clippy --workspace --all-targets -- -D warnings` 已是门禁，写完就跑。
