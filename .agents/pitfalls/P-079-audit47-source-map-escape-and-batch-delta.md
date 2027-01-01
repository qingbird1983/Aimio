# P-079-【SourceMap 映射顺序陷阱与批量编辑 delta 坐标】

## 现象

- 审计 47·7/·8：Markdown `a\\b`（显示 `a\b`）的 `to_source`/`from_source` 错位一字节；代码块 ```` ```rust\nrust\n``` ```` 的内容与语言名同名时映射到围栏首行。
- 审计 47·11：批量替换（replace all）或多行 Tab 缩进后，固定标记 pin 残留在被删内容位置或错位。

## 根因

- `record_text` 先做直接字符匹配：显示字符是 `\` 时抢先匹配 `\\` 的第一个反斜杠只消耗 1 字节；直接匹配的连续合并 `while` 也会把 `\` 吞进前一段普通文本。
- `record_embedded` 在整个块原文（含围栏首行）里 `find(value)`，与语言名撞名时命中围栏。
- `editor_replace_batch` 逐个拿**原始旧坐标**调用 `SourceDisplay::shift_edits`：前面编辑的 delta 已把后面的 pin 移走，后面的比较范围却仍停在旧位置。

## 修复

- 转义分支放到直接匹配之前；合并循环不把 `\` 跨段并入普通文本；代码块 `record_embedded` 从首行换行之后开始找 value。
- 批量 pin 平移按原始范围升序、用累计 delta 把范围换算到「前几次编辑后」的坐标再调用 `shift_edits`。

## 预防

- 改 `SourceMap` 映射生成必须跑 `tests/source_map.rs`（转义/围栏同名往返）与 `tests/phase29_reparse.rs` 随机对拍。
- 任何「一组原始坐标 + 顺序应用」的位移逻辑先算累计 delta；多命中场景写进回归测试（`editor::commands::tests::batch_replace_and_multiline_indent_shift_pins_with_cumulative_offsets`）。
