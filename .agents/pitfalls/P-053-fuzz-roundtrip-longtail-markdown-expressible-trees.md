# P-053-编辑事务只能产出 Markdown 可表达的结构（fuzz roundtrip 长尾）

## 现象

Q-171 给 `aimio-richtext/tests/fuzz.rs` 新增算子（非空选区回车/表格编辑/链接/硬换行）与时间派生种子模式后，随机种子高频命中 `semantic mismatch after export`：同一篇文档 `doc.export()` 重导入后语义哈希不一致——顶层出现相邻两个 List 块（重解析必合并回一个列表）、嵌套子列表挂不上任务项（子块缩进 2 < 任务项内容列 6）、特定编辑态后「空行 + 缩进子列表」变成顶层代码块。触发时期：Phase-12 后 main（Q-171 修复轮，Windows 本地）。

## 根因

两层：

1. **Markdown 无「相邻列表」的表达力**：空行 + 任意缩进的项标记都会被重解析并回同一列表。编辑事务（`outdent_item` 把子列表整块提升为顶层 List、`set_block_kind` 转换产物、空段粘贴）可以产出「相邻两个顶层 List」，导出后块边界必失真——这不是导出器能修的，是**编辑事务违反了「可表达」不变量**。
2. **导出子块缩进按 marker 而非内容列**：任务项 prefix `- [ ] ` 长 6，子块沿用 `- ` 的 2 空格缩进；是否挂得上父项依赖 parse 的宽松续行规则，形态一变（空项/空行）就漂移。且缩进策略与 parse 的列表续块规则互相耦合——单改导出缩进会把长尾挪到别的形态（本轮实测：改 6 空格后固定种子在 step 3 暴露新变体，回滚）。

## 修复

- `flow/list.rs::outdent_item`：子列表的项**平铺**为顶层项、按 para 断段打包（`push_packed`），不再整块提升。
- `convert/apply.rs::set_block_kind_with` 与 `paste.rs` 空段替换：splice 后调 `mutation.rs::merge_adjacent_lists`（新 helper，相邻同类 List 合并，`append` 零克隆）。
- fuzz 新增**相邻顶层列表哨兵**（每步断言）与 `valid_state` 的语义哈希逐块 diff 诊断（注意：对比要用语义哈希而非 `PartialEq`，后者含 id；zip 前要过滤 blank 空段，占位空段会让位置错位）。
- 时间种子 fuzz 转 `#[ignore]` 探测器（打印种子可 `fuzz_seed` 确定性复现），门禁保留固定种子；剩余长尾登记 roadmap backlog。

## 预防

- 给编辑事务加新算子/改结构规则时，先问「这棵树 Markdown 能表达吗」；不能表达的变换必须在事务内规范化（合并/平铺/拒绝）。
- fuzz 算子集是保真边界的探测器：新增编辑能力时同步扩 fuzz 算子（本轮非空选区 enter/表格/链接/硬换行都是首次覆盖）。
- 随机种子 fuzz 一旦命中，立刻把种子固化成固定种子测试再修——`fuzz_seed` 是确定性伪随机，种子即可复现凭证。
- 导出缩进与 parse 列表续行规则互相耦合，单独改任何一侧都会挪动长尾；立项时两侧一起设计（backlog「roundtrip 长尾」条目）。
