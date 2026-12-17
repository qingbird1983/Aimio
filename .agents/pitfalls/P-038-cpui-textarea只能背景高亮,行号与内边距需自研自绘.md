# P-038 cpui textarea 只能背景高亮，行号/语法着色/内边距需自研自绘

- 场景：想给源码页加语法高亮、行号、当前行高亮或让滚动条贴页边时
- 症状：`textarea.highlight(range, color)` 只把颜色画在文字**后面**（背景高亮），不能改文字前景色；
  `unframed()` 时内部 padding 为 0（文字贴边，滚动条无法贴 pane 边）；没有行号/gutter/Tab 缩进 API；
  撤销栈是控件私有，外部 `replace_text` 之外的编辑无法统一进撤销历史
- 根因：cpui `text_input` 的绘制模型是「整篇文字一组 runs + 少量背景 highlights」，`input_highlights`
  在 `paint.rs` 仅作为底色矩形绘制；行号与内边距不在控件模型内
- 正确做法：
  1. 源码页要补齐这些能力 → 走 Phase-9 自研编辑器（`editor/` 组，基于 cpui 公开 `ui.canvas` +
     `Painter` + IME + `ui.scroll()`），设计稿 `docs/design/specs/phase-9/00-source-editor.md`、ADR-0011
  2. 其它输入框（设置页/查找框）继续用 cpui `text_input`，不要试图用 `highlight` 做语法着色
  3. W0 先验证 cpui 公开 API 缺口（Tab 焦点、IME、滚动重绘、键位），不可绕先报所有者，不私改 cpui
- 相关：`Roadmap §3.3 源码页滚动条贴页边`（Phase-9 收敛）、`preview/highlight`（词法着色复用源）
