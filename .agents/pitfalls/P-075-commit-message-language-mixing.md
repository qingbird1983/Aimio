# P-075: commit message 语言混入中文违反仓约定

- 日期: 2026-12-29
- 环境: Q-237 提交（`311f86b` docs commit message 内出现「Phase-track立项」中英混排）

## 现象

- 根 AGENTS.md 明文约定「代码、标识符、commit message 用英文」；本轮 docs 提交 message 里
  仍混入中文词（「立项」），提交后才发现。

## 根因

- 写长 message 尾段时从中文思路直译，未做语言自检；约定在写 message 的当下没有作为
  校验项执行。

## 修复

- 无需改历史（语义无损，不 amend 增噪音）；后续每次拟 commit message 时把「全文英文
  （允许的专有名词除外）」作为提交前最后一项自检。

## 教训

- 语言约定属于「写完即难察觉」的软项：生成时就必须执行约定，而不是靠事后 review；
  与 secrets 检查同理，可考虑未来在收尾脚本里加非 ASCII 字符粗检（暂无必要，先纪律）。
