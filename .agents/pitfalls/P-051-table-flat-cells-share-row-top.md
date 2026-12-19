# P-051-表格扁平展示项的 `ys` 必须按行分组，命中按 x 选列

## 现象

2026-12-19 Phase-10 W5 亮色编辑页截图发现：表格每行三列竖着错开、右列逐格下沉一行
（"栏目" 在 y0、"English" 在 y0+行高、"备注" 再下一行），W4 功能测试全过却未暴露。

## 根因

编辑页把表格单元格摊平为 row-major 的 `DisplayBlock::TableCell`，布局 `ys` 原实现按展示项
逐个累加高度：同一行三格各占一整行，绘制时 `card_x` 负责横向分列而 `origin_y` 纵向堆叠。
`geometry::hit_pos` 又只按 `ys` 二分选块，同行的多格 `ys` 相同会落到同行最后一列。

## 修复

- `richtext/table_layout.rs::layout_positions`：`equalize_table_rows` 行等高后，同一表格同一
  `row` 的单元格共享 `ys` 行顶；新行/新表格才推进累计 `y`（末行附加 `block_gap`）。
- `geometry::hit_pos`：命中表格单元格后按 `x` 在该表格同行 `card_x..card_x+card_w` 中选最近列。
- `paint` 网格高度用 `cell_h`（不含末行后的块间距）；表格列对齐用 `Line.x`，`paint`/光标/
  `hit_line`/上下移动的 `local_x` 都需同步减/加该偏移。

## 预防

- 摊平成线性展示项的二维结构（表格）必须单独做网格几何，`ys` 非严格递增（同行相同）。
- 见表格截图或新增表格布局改动时，断言同一行共享 `ys`、列 `card_x` 递增、点击各列命中各自单元格。
