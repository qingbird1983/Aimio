# P-066 文本扫描按字节索引时禁止直接切片字符串（UTF-8 字符边界 panic）

## 现象（2026-12-26，审计 36 Must 1；Phase-22 源码扫描）

`typeset/source_scan.rs` 对每段原文扫描 `<img`：`b'<' if raw[i..].len() >= 4 && raw[i..i + 4].eq_ignore_ascii_case("<img")`。段落写 `x < 中` 或 `<😀` 时 `<` 后接多字节 UTF-8 字符，`i + 4` 落在字符中间，`raw[i..i+4]` 直接 panic（`byte index is not a char boundary`），打开/输入该段落即崩溃（阅读与编辑都走 `layout_paragraph` → `markdown_image_sources`）。

## 根因

`raw[i..].len()` 是剩余**字节**长度，只保证 `i + 4 <= len`，不保证 `i + 4` 是 UTF-8 字符边界；字符串按字节区间切片要求两端都是字符边界。

## 修复 / 预防

- 扫描器一律走字节域：`bytes.get(i..i + 4).is_some_and(|b| b.eq_ignore_ascii_case(b"<img"))`，后续 `bytes.get(i + 4)`；`<` / `!` / `` ` `` 等 ASCII 判定只读 `bytes[i]`，真正切片只在已确认的 ASCII 分隔符边界做（`start..end` 两端均为 ASCII 字节位置）或 `char_indices`。
- 任何按字节推进的解析器加回归：多字节字符紧邻 ASCII 触发符（`< 中`、`<😀`、`!中文`、`&amp;` 实体边界）；**同时检查同函数的 O(n²)**：未闭合定界符要在一次括号/引号索引内收口，不能每个起点扫到段尾。
- 与语义层同口径跳过注释/行内公式/代码段，避免源码卡错位（审计 36 Should 13）。
- 守卫测试：`crates/aimio-markdown/tests/audit36_markdown.rs`（含 `"x < 中"` / `"<😀"` 阅读/编辑排版不 panic）与 `source_scan` 单测。
