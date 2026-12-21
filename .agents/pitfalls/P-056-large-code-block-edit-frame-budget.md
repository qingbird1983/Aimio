# P-056-大代码块编辑帧耗超标：先拆段计时再优化

## 现象

2026-12-22 在 Q-179（M3）跑 `cargo xtask selfcheck --perf` 时，`wysiwyg_code`（单块约 85KB/1200 行
Rust 代码）**type p95 30.48ms > 16.7ms 预算 FAIL**；steady 仅 0.4ms、scroll 2.5ms，说明只有
「内容改动后的整块重排」超预算。改动前没有报错，只有自检性能档能发现。

## 根因

临时在 `typeset/code.rs` 分段计时（release）得到每键重排 ≈：

- `layout_code_line` 6.0ms：每行每色块 `font_metrics` + 通用 `wrap_styled` 的 `measure_range`
  逐片 shaping；
- `inline_query::items` 3.4ms：再对每个 span 做一次 shaping；
- `push_inline` 4.7ms：构建叶子时 `measure_range` 又测一遍 + span 克隆 + 无预留容器增长；
- `code_chunks` 1.0ms；`HighlightCache` 全量重词法 1.7ms（整块内容哈希一变就 miss）；
- 其余（事务/导出/scene 等）约 10ms 属固定开销。

## 修复

全部语义不变，保留通用回退路径：

- `render/highlight/incremental.rs`：`HighlightCache` 未命中时用最近一次结果做行级增量高亮
  （公共前/后缀复用、只重算变化行并沿 `LineState` 传播、状态重收敛后复用后缀）。
- `typeset/inline.rs::layout_code_line`：单行未超宽快路径用一次性分片宽度求和判定，整行
  `font_metrics` 一次，直接构造单行（保留 `trim_end` 空白裁剪）；超宽仍走 `layout_built`。
- `typeset/code.rs`：行号字体/度量提到循环外并按位数缓存宽度；快路径直接按回传分片宽度生成
  `Item::Text`，用 `push_fast_code_line` 消费 `InlineLayout`（免克隆/二次测宽），容器预留容量；
  `inline_query::items_into` 避免逐行临时 `Vec`。
- 结果：`wysiwyg_code` type p95 **30.48 → 12.89ms**（自检复跑 13.41ms），`wysiwyg_200k`、
  1MB heavy 与宫格 perf 均 PASS。

## 预防

- 改编辑热路径（布局/高亮/绘制项生成/事务）后必须跑
  `cargo xtask selfcheck --perf`（只跑单测看不出来）。
- 性能优化前先分段计时（`Instant` 临时探针，验完删除），不要凭直觉只优化最大的函数。
- 快路径必须：保留通用回退、与旧行为等价（行尾空白裁剪/行盒字段/叶子 rect）、有核心回归
  （`tests/m3_editing_flow::code_block_fast_path_lays_lines_items_and_leaves` + 增量高亮单测
  与全量逐行等价）。
- 单文件 600 行上限：快路径辅助函数放 `code.rs`、`layout.rs` 保持 ≤600。
