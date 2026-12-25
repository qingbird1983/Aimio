# P-067 HTML 实体展示长度 ≠ raw 长度：光标/偏移映射必须携带 raw_len

## 现象（2026-12-26，审计 36 Must 4）

HTML 表格文字原地编辑：`<td>&amp; b</td>` 的 `&amp;` 解码为 `&`（展示 1 字节、raw 5 字节）。`SourcePiece` 只记展示 `len` 与 raw 起点 `offset`，`model_forward/backward` 与 `base_offset_for_model` 把 `offset + 展示长度` 当 raw 边界。光标放 `b` 前按左箭头：对实体 span 返回 raw offset 5（`&amp;` 内部）而非 4；`source_context` 把它当 raw 光标，输入 `X` 变成 `&aXmp; b`、退格删掉 `&`，稳定写坏 HTML 源码。

## 根因

展示字符串长度（解码后）与原文 raw 长度（实体占多字节）在实体、`<br>` 合成空格等片段上不相等；只存一端长度就没有从展示位到 raw 位的精确换算。

## 修复 / 预防

- `SourcePiece` / `Span` 增加 `raw_len`：实体独立片段保留 raw 起止（不得与等长文本合并），`decode_text` / `push_text` / `flush_runs` 写全；合成 `<br>` 空格 `offset = None` 走 None 占位补齐，保持 text/source 等长。
- 全部边界换算用 raw 长度：`consecutive_pos`、`span_end`、`base_offset_for_model`、`model_forward`、`model_backward`、`last_editable_in_block`；实体内部 raw 偏移在 `base_offset_for_model` 返回 `None`（渲染态不产生实体内部光标）。
- 写回入口（`source_insert`/`source_backspace`）仍按 `char_boundary` 校验；布局映射层负责不给出越界偏移。
- 回归：实体后左移/右移/输入/退格写回保持 `&amp;`/`&nbsp;`/`&#38;` 完整（`crates/aimio-markdown/tests/audit36_markdown.rs`）。
