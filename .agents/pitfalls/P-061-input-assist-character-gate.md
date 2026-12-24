# P-061 输入辅助的字符门控须同步新规则字符

- 场景：Q-199 给 `inline_rules` 增加闭字符跳过（`)` `]` `"` `'`），核心回归测试红：
  光标紧贴 `)` 时键入 `)` 仍多插一个（变成 `))`）。
- 根因：`RichEditor::type_text_assisted` 先用 `matches!(ch, ...)` 单字符门控决定是否调用
  `apply_input_assist`；门控只列了 M1 原 11 个触发字符，新闭字符 `)` `]` 未列入，规则根本未执行。
- 做法：新增任何输入规则字符时同步门控列表，并与 `inline_rules::is_closer` / `closing_for` /
  `find_delimiter` 的字符集合逐项核对。
