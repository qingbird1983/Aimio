# P-033 cpui `ui.row()` 默认垂直居中，含嵌套子列表的列表项标记错位

- 现象：Markdown 嵌套列表渲染错乱——含子列表的列表项（如「第三项」）自己的标记跑到下一行旁边，
  嵌套项标记同时出现在别的行；看起来像标记缺失/重复。
- 根因：cpui `Style::row()` 默认 `cross: Align::Center`。列表项行高度包含嵌套子列表时，行首标记
  （文本或 canvas）被垂直居中到整行中部，与首行文字错开。
- 修复：`preview/md_list.rs` 列表项行加 `.items_start()`，标记与首行文字顶对齐；嵌套缩进改由
  每级 24z 标记列宽自然累积（不再用 `pl(indent*depth)` + 容器 depth，层级用
  `ReadingStyle.list_depth` 记录，避免引用/嵌套容器误增列表层级）。
- 附带教训：有序标记用 `w(24z).pl(2z).pr(6z).items_end()` 或 `.w_fill().text_align(End)` 时，
  长序号（如 `10.`）会撑开正文列或折行；改用固定 24z 容器 + 内部文本 `.absolute().right(6z).top(0)`
  自然向左溢出，正文列固定且右缘对齐。
- 验证：`tests/list_markers.rs`（嵌套缩进、层级标签、首行对齐、实心/空心像素、长序号右对齐）。
- 记录日期：2026-12-17。
